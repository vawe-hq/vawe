// studio/ui/page-monitor.js: Live Render RAM-Preview feed, lifecycle stepper, recommended next prompt,
// clickable critique markers, timeline world bands, and After Effects / MP4 / ProRes export & download panel.
import { h } from './dom.js';

const $ = (id) => document.getElementById(id);

const EXPORT_ACTIONS = [
  { kind: 'aeLight', label: 'After Effects / Premiere (.zip)', hint: 'PNG alpha layers + AE .jsx + FCP XML + wav stems' },
  { kind: 'aeFull', label: 'AE / Premiere ProRes 4444 (.zip)', hint: 'Full ProRes 4444 alpha + 32x motion blur + .jsx' },
  { kind: 'draft', label: 'Draft MP4 (30fps)', hint: 'Fast half-size draft with audio' },
  { kind: 'final', label: 'Final MP4 (60fps)', hint: 'Full-size H.264 + AV1 web copy (needs approval)' },
  { kind: 'prores', label: 'ProRes 422 HQ Master (.mov)', hint: 'Broadcast master + MP4 (needs approval)' },
  { kind: 'storyboard', label: 'Storyboard (HTML)', hint: 'Self-contained frame cards, handoffs & rhythm' },
];

const fmtBytes = (b) => (b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : b >= 1e3 ? `${Math.round(b / 1e3)} KB` : `${b} B`);

function renderStageTab(mon, { onSeek, onSendPrompt }) {
  const body = $('tab-stage');
  if (!body || !mon) return;
  const idx = mon.stages.indexOf(mon.stage);
  const pills = h('div', { class: 'stage-pills' }, mon.stages.map((st, i) =>
    h('span', { class: `stage-pill${i < idx ? ' done' : i === idx ? ' now' : ''}` }, st)));

  const promptCard = mon.recommendedPrompt ? h('div', { class: 'prompt-card' },
    h('div', { class: 'prompt-head' }, h('b', {}, 'Recommended next prompt'), h('span', {}, mon.recommendedPrompt.label)),
    h('p', { class: 'prompt-text' }, mon.recommendedPrompt.forUser),
    h('div', { class: 'chatactions' },
      h('button', { onclick: () => navigator.clipboard?.writeText(mon.recommendedPrompt.forUser) }, 'Copy'),
      h('button', { class: 'primary', onclick: () => onSendPrompt?.(mon.recommendedPrompt.forUser) }, 'Send to Chat'))) : null;

  const links = Object.entries(mon.artifacts || {}).filter(([, url]) => Boolean(url));
  const artBox = links.length ? h('div', { class: 'art-links' }, links.map(([k, url]) =>
    h('a', { href: url, target: '_blank', rel: 'noreferrer' }, k))) : null;

  const crit = mon.critique;
  const critBox = crit ? h('div', { class: 'crit-box' },
    h('div', { class: 'kv' }, h('span', {}, `Critique (${crit.file})`), h('b', {}, crit.verdict || 'open')),
    ...(crit.findings.length
      ? crit.findings.map((f) => h('button', { class: 'crit-item', onclick: () => onSeek?.(f.t) },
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
  const body = $('tab-export');
  if (!body || !mon) return;
  const actions = h('div', { class: 'exp-group' },
    h('span', { class: 'exp-title' }, 'Render & Export'),
    ...EXPORT_ACTIONS.map((a) => h('button', { class: 'exp-btn', onclick: () => onStartJob?.(a.kind) },
      h('span', {}, h('b', {}, a.label), h('small', { style: 'display:block' }, a.hint)),
      h('small', {}, 'Run'))));

  const ready = mon.exports ?? [];
  const downloads = h('div', { class: 'exp-group' },
    h('span', { class: 'exp-title' }, `Ready to Download (${ready.length})`),
    ...(ready.length
      ? ready.map((f) => h('div', { class: 'dl-row' },
        h('div', {}, h('b', {}, f.label), h('small', {}, `${f.rel} · ${fmtBytes(f.bytes)}`)),
        h('a', { class: 'dl-btn', href: f.downloadUrl, download: '' }, 'Download')))
      : [h('p', { class: 'note' }, 'No exports rendered yet. Pick a format above to build and download it.')]));

  body.replaceChildren(actions, downloads);
}

function renderTimelineExtras(state, ruler, rows, { px, duration, width, onSeek }) {
  if (!state) return;
  for (const f of state.critique?.findings ?? []) {
    if (f.t > duration + 0.5) continue;
    ruler.append(h('button', {
      class: 'crit-pin',
      style: `left:${px(f.t)}px`,
      title: `${f.t}s: ${f.text}`,
      onclick: (e) => { e.stopPropagation(); onSeek?.(f.t); },
    }));
  }
  const spans = state.worldSpans?.length
    ? state.worldSpans
    : (state.worlds ?? []).map((id, i) => ({ id, start: (i * duration) / state.worlds.length, end: ((i + 1) * duration) / state.worlds.length }));
  if (spans.length) {
    const scale = px(1) - px(0);
    const band = h('div', { class: 'row', 'data-kind': 'worlds', style: `width:${width}px` },
      h('span', { class: 'name' }, `worlds (${spans.length})`),
      ...spans.map((w, i) => h('button', {
        class: 'world-seg',
        style: `left:${px(w.start)}px;width:${Math.max(18, (w.end - w.start) * scale - 2)}px;--whue:${(i * 67 + 205) % 360}`,
        title: `Jump to world "${w.id}" (${w.start.toFixed(2)}s - ${w.end.toFixed(2)}s)`,
        onclick: () => onSeek?.(w.start),
      }, w.id)));
    rows.prepend(band);
  }
  if (state.audioCues?.length && !rows.querySelector('.row[data-kind="sound"]')) {
    rows.append(h('div', { class: 'row', 'data-kind': 'sound', style: `width:${width}px` },
      h('span', { class: 'name' }, `audio (${state.audioCues.length})`),
      ...state.audioCues.map((c) => h('b', {
        class: 'key locked',
        style: `left:${px(c.at)}px`,
        title: `${c.at}s · ${c.label}${c.gain != null ? ` (${c.gain} dB)` : ''}`,
        onclick: () => onSeek?.(c.at),
      }))));
  }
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
    const label = live.state === 'encoding'
      ? `ENCODING · ${live.totalFrames} frames @ ${live.fps}fps`
      : `CAPTURING · frame ${(live.frameIndex ?? 0) + 1}/${live.totalFrames ?? '?'} · ${pct}% @ ${live.fps}fps`;
    $('live-label').textContent = label;
    $('live-bar-fill').style.width = `${pct}%`;
    if (live.state === 'capturing' && live.latestFrame && img) {
      img.onload = () => { img.hidden = false; };
      img.onerror = () => { img.hidden = true; };
      img.src = `/api/live-frame?ts=${live.updatedAt || Date.now()}`;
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
    renderTimelineExtras: (ruler, rows, px, duration, width) => renderTimelineExtras(state, ruler, rows, { px, duration, width, onSeek }),
  };
}
