// studio/ui/page-model.js: the timeline rows, read from the page itself. Animation rows come from the
// live document.getAnimations() (one per animated element) and are linked back to the source literal that
// made them when one matches; table, sound and spectacle rows come straight from the source model.
//
// A key is {t (seconds), label, move(t) -> edits|null, value?}. A row's `timing` holds duration, delay and
// easing, each {value, set(v) -> edits|null}. A null `move` or `set` means the page computes that number.
import { easeNameOf, easeSource } from './page-eases.js';
import { moveTableKey, moveCssStop, moveCue, moveSpectacle, setCssTiming, setAnimateOffset, setAnimateOption, setTableValue } from './page-edit.js';

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

// The easing of a row: its source text, the named ease that text stands for, and how to write another one.
const easingOf = (value, set, setNamed, easeLocal) => ({ value, name: easeNameOf(value, easeLocal ?? 'EASE'), set, setNamed });

function labelOf(el) {
  if (el.id) return `#${el.id}`;
  const cls = [...el.classList][0];
  return el.localName + (cls ? `.${cls}` : '');
}

const ownText = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent).join(' ').replace(/\s+/g, ' ').trim();

// A layer's name, the way an author would call it: aria-label, id, data-name, the world it is, its own text, then tag.class.
export function layerNameOf(el) {
  const aria = el.getAttribute('aria-label') || el.dataset?.name;
  if (aria) return aria.slice(0, 28);
  if (el.id) return `#${el.id}`;
  if (el.dataset?.world) return `world ${el.dataset.world}`;
  const text = ownText(el);
  if (text) return `"${text.slice(0, 22)}${text.length > 22 ? '...' : ''}"`;
  return labelOf(el);
}

function targetIndex(doc) {
  const index = new Map();
  let n = 0;
  for (const el of doc.getElementsByTagName('*')) index.set(el, n++);
  return index;
}

function describeTarget(el, index) {
  const order = index.get(el) ?? 0;
  return { key: `e${order}`, label: layerNameOf(el), world: el.closest?.('[data-world]')?.dataset.world ?? null, order, text: ownText(el) !== '' };
}

// The end of an animation's active time: the iterations count, and a looping one runs to the end of the film.
function activeSpan(timing, duration) {
  const dur = timing.duration / 1000, delay = timing.delay / 1000;
  const iterations = timing.iterations;
  const end = iterations === Infinity ? Math.max(duration, delay + dur) : delay + dur * iterations + (timing.endDelay || 0) / 1000;
  return [delay, end];
}

function cssAnimationRow(a, el, timing, data, duration) {
  const rule = data.animRules.find((r) => r.name === a.animationName && safeMatches(el, r.selector));
  const kf = data.keyframes.find((k) => k.name === a.animationName);
  if (!kf) return null;
  const dur = timing.duration / 1000, delay = timing.delay / 1000;
  const keys = kf.stops.flatMap((s) => s.tokens.map((tok) => ({
    t: delay + tok.offset * dur,
    label: `${tok.text}: ${s.decls.map((d) => `${d.name} ${d.text}`).join('; ')}`.slice(0, 80),
    props: s.decls.map((d) => d.name),
    move: (t) => moveCssStop(tok, clamp((t - delay) / dur, 0, 1)),
    decls: s.decls,
  })));
  const timingSet = (field) => (rule ? (v) => setCssTiming(rule, field, v) : null);
  return {
    kind: 'anim', source: `@keyframes ${kf.name}`, keys,
    span: activeSpan(timing, duration),
    timing: {
      duration: { value: dur, set: timingSet('duration') },
      delay: { value: delay, set: timingSet('delay') },
      easing: easingOf(rule?.easing?.text ?? timing.easing, timingSet('easing'),
        rule ? (name) => setCssTiming(rule, 'easing', easeSource(name, 'css')) : null),
    },
  };
}

/** The element.animate call in the source that made a live animation, or null when more than one could have (a computed option). */
export function animateCallOf(calls, keyCount, timing) {
  const fits = calls.filter((c) => c.keyframes.length === keyCount
    && (c.options.duration?.num == null || c.options.duration.num === timing.duration)
    && (c.options.delay?.num == null || c.options.delay.num === timing.delay));
  const exact = fits.find((c) => c.options.duration?.num === timing.duration && c.options.delay?.num === timing.delay);
  if (exact) return exact;
  return fits.length === 1 ? fits[0] : null;
}

function waapiRow(eff, timing, data, duration) {
  const live = eff.getKeyframes();
  const call = animateCallOf(data.animates, live.length, timing);
  const dur = timing.duration / 1000, delay = timing.delay / 1000;
  const keys = live.map((k, i) => {
    const src = call?.keyframes[i];
    return {
      t: delay + k.computedOffset * dur,
      label: `${(k.computedOffset * 100).toFixed(1)}%`,
      props: Object.keys(k).filter((p) => !['offset', 'computedOffset', 'easing', 'composite'].includes(p)),
      move: src ? (t) => setAnimateOffset(src, +clamp((t - delay) / dur, 0, 1).toFixed(4)) : null,
    };
  });
  const literal = (field) => call && (field === 'easing' || !call.options[field] || call.options[field].num != null);
  const setOpt = (field, ms) => (literal(field) ? (v) => setAnimateOption(call, field, ms ? v * 1000 : v) : null);
  return {
    kind: 'anim', source: call ? `element.animate at line ${call.line}` : 'computed, no literal found', keys,
    span: activeSpan(timing, duration),
    timing: {
      duration: { value: dur, set: setOpt('duration', true) },
      delay: { value: delay, set: setOpt('delay', true) },
      easing: easingOf(call?.options.easing?.text ?? timing.easing, setOpt('easing', false),
        call ? (name) => setAnimateOption(call, 'easing', easeSource(name, 'animate', { easeLocal: data.easeImport }), true) : null, data.easeImport),
    },
  };
}

function animationRows(win, data, duration) {
  const rows = [];
  const index = targetIndex(win.document);
  for (const a of win.document.getAnimations()) {
    const eff = a.effect;
    if (!eff || !eff.target || typeof eff.getKeyframes !== 'function') continue;
    const timing = eff.getTiming();
    if (typeof timing.duration !== 'number' || !isFinite(timing.duration)) continue;
    const row = a.animationName ? cssAnimationRow(a, eff.target, timing, data, duration) : waapiRow(eff, timing, data, duration);
    if (row) rows.push({ ...row, animation: a, target: describeTarget(eff.target, index), label: labelOf(eff.target) + (a.animationName ? ` · ${a.animationName}` : '') });
  }
  return rows;
}

function safeMatches(el, selector) {
  try { return el.matches(selector); } catch { return false; }
}

// Frames or seconds: the author's name for the table wins, then whether its keys run past the page's length.
export function guessUnit(table, duration) {
  if (/frame|(^|_)f$|fr$/i.test(table.name || '')) return 'frames';
  const max = table.entries[table.entries.length - 1].key.num;
  return max > duration + 1 ? 'frames' : 'seconds';
}

function tableRows(data, fps, duration, units) {
  return data.tables.map((tb, i) => {
    const id = `table:${i}`;
    const unit = units[id] || guessUnit(tb, duration);
    const perSec = unit === 'frames' ? fps : 1;
    const num = (t) => (unit === 'frames' ? Math.round(t * fps) : Math.round(t * 1000) / 1000);
    const keys = tb.entries.map((e, k) => {
      const prev = tb.entries[k - 1], next = tb.entries[k + 1];
      const gap = unit === 'frames' ? 1 / fps : 0.001;
      return {
        t: e.key.num / perSec,
        label: `${e.key.text}: ${e.value.text}`,
        value: e.value,
        setValue: (text) => setTableValue(e, text),
        move: (t) => {
          const lo = prev ? prev.key.num / perSec + gap : -Infinity;
          const hi = next ? next.key.num / perSec - gap : Infinity;
          return moveTableKey(e, num(clamp(t, lo, hi)));
        },
      };
    });
    return { id, kind: 'table', label: tb.name || `table@${tb.line}`, source: `${unit} table, line ${tb.line}`, unit, keys, span: null };
  });
}

function soundRow(data) {
  const keys = data.audio.filter((c) => c.at).map((c) => ({
    t: c.at.num, label: `${c.label}${c.gain ? ` (${c.gain} dB)` : ''}`, move: (t) => moveCue(c, Math.max(0, t)),
  }));
  return { id: 'sound', kind: 'sound', label: 'sound', source: '<audio data-at>', keys, span: null };
}

function spectacleRow(data) {
  const s = data.meta.spectacle;
  if (!s) return null;
  return { id: 'spectacle', kind: 'spectacle', label: 'spectacle', source: '<meta name="spectacle">', span: null,
    keys: [{ t: s.num, label: 'the one big moment', move: (t) => moveSpectacle(s, Math.max(0, t)) }] };
}

export function buildRows(win, data, { fps, duration, units }) {
  const anims = animationRows(win, data, duration).map((r, i) => ({ ...r, id: `anim:${i}` }));
  anims.sort((a, b) => a.span[0] - b.span[0]);
  return [...anims, ...tableRows(data, fps, duration, units), soundRow(data), spectacleRow(data)].filter(Boolean);
}

/** The scenes of a page as deriveScenes wants them: each data-world with its data-key and the first moment anything inside it animates. */
export function worldInputs(win, rows) {
  const first = new Map();
  for (const r of rows) {
    const w = r.target?.world;
    if (w != null) first.set(w, Math.min(first.get(w) ?? Infinity, r.span[0]));
  }
  return [...win.document.querySelectorAll('[data-world]')].map((el) => ({
    id: el.dataset.world,
    key: el.dataset.key != null && el.dataset.key !== '' ? Number(el.dataset.key) : null,
    inPoint: first.has(el.dataset.world) ? first.get(el.dataset.world) : null,
  }));
}

/** The script that draws the film, when one does: a window.seek or a per-frame hook. Its diamonds are the worlds' data-key moments. */
export function scriptInfo(win, worlds, duration, extraKeys = []) {
  const driven = typeof win.seek === 'function' || (win.__vaweFrameHooks?.length ?? 0) > 0;
  if (!driven) return null;
  const keys = worlds.filter((w) => w.key != null).map((w) => ({ t: w.key, label: `${w.id} at ${w.key}s` }));
  return { start: 0, end: duration, keys: [...keys, ...extraKeys] };
}
