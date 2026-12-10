// studio/ui/page-monitor.js: Live Render RAM-Preview feed, stage/critique summary,
// timeline markers, and Rust MP4 / ProRes 4444 / After Effects export popover.
import { h } from './dom.js';

const $ = (id) => document.getElementById(id);

const EXPORT_ACTIONS = [
  { kind: 'final', slug: 'mp4', label: 'MP4 Rust 60fps', hint: 'Full-size H.264 + web copy' },
  { kind: 'prores', slug: 'prores', label: 'ProRes 4444', hint: 'Broadcast master with alpha' },
  { kind: 'aeLight', slug: 'ae', label: 'After Effects (.jsx)', hint: 'PNG layers + AE .jsx + wav stems' },
  { kind: 'draft', slug: 'draft', label: 'Draft MP4 (30fps)', hint: 'Fast half-size draft with audio' },
  { kind: 'storyboard', slug: 'storyboard', label: 'Storyboard (HTML)', hint: 'Self-contained frame cards' },
];

const fmtBytes = (b) => (b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : b >= 1e3 ? `${Math.round(b / 1e3)} KB` : `${b} B`);

function renderStageTab(mon, { onSeek, onSendPrompt }) {
  const body = $('tab-stage');
  if (!body || !mon) return;
  const idx = mon.stages.indexOf(mon.stage);
  const pills = h('div', { class: 'stage-pills' }, mon.stages.map((st, i) =>
    h('span', { class: `stage-pill${i < idx ? ' done' : i === idx ? ' now' : ''}` }, st)));

  const promptCard = mon.recommendedPrompt ? h('div', { class: 'prompt-card' },
    h('div', { class: 'prompt-head' }, h('b', {}, 'Next prompt'), h('span', {}, mon.recommendedPrompt.label)),
    h('p', { class: 'prompt-text' }, mon.recommendedPrompt.forUser),
    h('div', { class: 'chatactions' },
      h('button', { type: 'button', class: 'btn-noir btn-xs', onclick: () => navigator.clipboard?.writeText(mon.recommendedPrompt.forUser) }, 'Copy'),
      h('button', { type: 'button', class: 'btn-white btn-xs', onclick: () => onSendPrompt?.(mon.recommendedPrompt.forUser) }, 'Ask AI'))) : null;

  const links = Object.entries(mon.artifacts || {}).filter(([, url]) => Boolean(url));
  const artBox = links.length ? h('div', { class: 'art-links' }, links.map(([k, url]) =>
    h('a', { href: url, target: '_blank', rel: 'noreferrer' }, k))) : null;

  const crit = mon.critique;
  const critBox = crit ? h('div', { class: 'crit-box' },
    h('div', { class: 'kv' }, h('span', {}, `Critique (${crit.file})`), h('b', {}, crit.verdict || 'open')),
    ...(crit.findings.length
      ? crit.findings.map((f) => h('button', { type: 'button', class: 'crit-item', onclick: () => onSeek?.(f.t) },
        h('b', {}, `${f.t.toFixed(2)}s${f.frame != null ? ` · f${f.frame}` : ''}`),
        h('span', {}, f.text)))
      : [h('p', { class: 'note' }, 'No timestamped findings.')])) : h('p', { class: 'note' }, 'No critique report yet.');

  body.replaceChildren(...[
    h('div', { class: 'kv' }, h('span', {}, 'Film'), h('b', {}, mon.film)),
    h('div', { class: 'kv' }, h('span', {}, 'Stage'), h('b', {}, mon.stage)),
    pills,
    h('p', { class: 'note' }, mon.why),
    promptCard,
    artBox,
    critBox,
  ].filter(Boolean));
}

function renderExportTab(mon, { onStartJob }) {
  const body = $('export-popover-body') || $('tab-export');
  if (!body || !mon) return;
  const actions = h('div', { class: 'exp-group' },
    h('span', { class: 'exp-title' }, 'Render & Package'),
    ...EXPORT_ACTIONS.map((a) => h('button', { type: 'button', class: 'exp-btn', onclick: () => onStartJob?.(a.kind, a.slug) },
      h('span', {}, h('b', {}, a.label), h('small', { style: 'display:block' }, a.hint)),
      h('small', {}, 'Run'))));

  const ready = mon.exports ?? [];
  const downloads = h('div', { class: 'exp-group' },
    h('span', { class: 'exp-title' }, `Downloads (${ready.length})`),
    ...(ready.length
      ? ready.map((f) => h('div', { class: 'dl-row' },
        h('div', {}, h('b', {}, f.label), h('small', {}, `${f.rel} · ${fmtBytes(f.bytes)}`)),
        h('a', { class: 'dl-btn', href: f.downloadUrl, download: '' }, 'Get')))
      : [h('p', { class: 'note' }, 'No exports rendered yet.')]));

  body.replaceChildren(actions, downloads);
}

function renderTimelineExtras(state, ruler, soundLane, { px, duration, onSeek }) {
  if (!state || !ruler) return;
  const scale = px(1) - px(0);
  const spans = state.worldSpans?.length ? state.worldSpans : [];
  for (const w of spans) {
    ruler.append(h('span', {
      class: 'world-mark',
      style: `left:${px(w.start)}px;width:${Math.max(12, (w.end - w.start) * scale - 2)}px`,
      title: `World "${w.id}" (${w.start.toFixed(2)}s - ${w.end.toFixed(2)}s)`,
    }));
  }
  for (const f of state.critique?.findings ?? []) {
    if (f.t > duration + 0.5) continue;
    ruler.append(h('button', {
      type: 'button',
      class: 'crit-pin',
      style: `left:${px(f.t)}px`,
      title: `${f.t}s: ${f.text}`,
      onclick: (e) => { e.stopPropagation(); onSeek?.(f.t); },
    }));
  }
  if (soundLane && state.audioCues?.length && !soundLane.querySelector('.sound-cue')) {
    for (const c of state.audioCues) {
      soundLane.append(h('button', {
        type: 'button',
        class: 'sound-cue',
        style: `left:${px(c.at)}px`,
        title: `${c.at}s · ${c.label}${c.gain != null ? ` (${c.gain} dB)` : ''}`,
        onclick: () => onSeek?.(c.at),
      }, c.label));
    }
  }
}

function liveBannerLabel(live, pct) {
  if (live.engine === 'native') {
    const mode = live.state === 'encoding' ? 'encoding' : 'rendering';
    return `RUST NATIVE · ${mode}${live.fps ? ` @ ${live.fps}fps` : ''}`;
  }
  if (live.state === 'encoding') return `ENCODING · ${live.totalFrames ?? '?'} frames @ ${live.fps ?? '?'}fps`;
  return `CAPTURING · frame ${(live.frameIndex ?? 0) + 1}/${live.totalFrames ?? '?'} · ${pct}% @ ${live.fps ?? '?'}fps`;
}

export function createMonitor({ onSeek, onSendPrompt, onPageUpdate, onTimelineChange, onStartJob }) {
  let state = null;
  let lastLiveState = null;
  let lastStaticSig = '';

  function renderBanner(live) {
    const box = $('live-banner');
    const img = $('live-img');
    if (!box) return;
    const active = live && (live.state === 'capturing' || live.state === 'encoding');
    box.hidden = !active;
    if (!active) {
      if (lastLiveState === 'capturing' || lastLiveState === 'encoding') onPageUpdate?.();
      lastLiveState = live?.state ?? null;
      return;
    }
    lastLiveState = live.state;
    const pct = live.pct ?? 0;
    const fill = $('live-bar-fill');
    const indet = live.engine === 'native' && live.state === 'capturing' && !live.pct;
    fill.classList.toggle('indeterminate', indet);
    fill.style.width = indet ? '' : `${pct}%`;
    $('live-label').textContent = liveBannerLabel(live, pct);
    if (live.state === 'capturing' && live.latestFrame && img) {
      img.onload = () => { img.hidden = false; };
      img.onerror = () => { img.hidden = true; };
      img.src = `/api/live-frame?ts=${live.updatedAt || Date.now()}`;
    } else if (img) {
      img.hidden = true;
    }
  }

  async function refresh() {
    try {
      const r = await fetch('/api/monitor');
      if (!r.ok) return;
      state = await r.json();
      renderBanner(state.live);
      const { live: _live, ...rest } = state;
      const sig = JSON.stringify(rest);
      if (sig !== lastStaticSig) {
        lastStaticSig = sig;
        renderStageTab(state, { onSeek, onSendPrompt });
        renderExportTab(state, { onStartJob });
        onTimelineChange?.();
      }
    } catch { /* server restarting */ }
  }

  let es = null;

  function connect() {
    refresh();
    if (typeof EventSource !== 'undefined') {
      es = new EventSource('/api/events');
      es.addEventListener('live', () => refresh());
      es.addEventListener('page', () => { refresh(); onPageUpdate?.(); });
      es.onerror = () => { /* EventSource reconnects automatically */ };
    }
    setInterval(() => { if (!es || es.readyState !== 1) refresh(); }, 2000);
  }

  return {
    connect,
    refresh,
    getState: () => state,
    renderTimelineExtras: (ruler, soundLane, px, duration, width) => renderTimelineExtras(state, ruler, soundLane, { px, duration, width, onSeek }),
  };
}
