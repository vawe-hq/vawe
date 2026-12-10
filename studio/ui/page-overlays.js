// studio/ui/page-overlays.js: AE-style viewport overlays + Camera/World Overscan UX.
// Draws on #overlay covering #stage so off-screen staged elements, camera aperture,
// world bounds, bounding boxes, motion paths, safe zones, and active world HUD render cleanly.
import { seekTo } from '/core/engine/page-seek.js';

const PATH_SAMPLES = 16;

function labelOf(el) {
  if (!el) return '';
  if (el.id) return `#${el.id}`;
  const cls = [...(el.classList || [])][0];
  return (el.localName || 'el') + (cls ? `.${cls}` : '');
}

function parseMatrix(cs) {
  try {
    const m = new DOMMatrixReadOnly(cs.transform === 'none' ? undefined : cs.transform);
    const scaleStr = cs.scale && cs.scale !== 'none' ? cs.scale.split(/\s+/).map(Number) : [];
    const sx = +(Math.hypot(m.a, m.b) * (scaleStr[0] || 1)).toFixed(2);
    const sy = +(Math.hypot(m.c, m.d) * (scaleStr[1] ?? scaleStr[0] ?? 1)).toFixed(2);
    const trStr = cs.translate && cs.translate !== 'none' ? cs.translate.split(/\s+/).map((v) => parseFloat(v) || 0) : [0, 0];
    const tx = Math.round(m.e + (trStr[0] || 0));
    const ty = Math.round(m.f + (trStr[1] || 0));
    const rotExtra = cs.rotate && cs.rotate !== 'none' ? parseFloat(cs.rotate) || 0 : 0;
    const rot = Math.round((Math.atan2(m.b, m.a) * 180) / Math.PI + rotExtra);
    return { tx, ty, sx, sy, rot };
  } catch { return { tx: 0, ty: 0, sx: 1, sy: 1, rot: 0 }; }
}

function activeWorld(win) {
  if (!win?.document) return null;
  const worlds = [...win.document.querySelectorAll('[data-world]')];
  let pick = null;
  for (const el of worlds) {
    const cs = win.getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) < 0.02) continue;
    if (cs.clipPath && /inset\(100%|polygon\(0\s+0,\s*0\s+0/.test(cs.clipPath)) continue;
    const rect = el.getBoundingClientRect();
    if (rect.width > 1 && rect.height > 1) pick = { id: el.dataset.world, el, rect, matrix: parseMatrix(cs) };
  }
  return pick;
}

function activeTargets(win) {
  if (!win?.document) return [];
  const seen = new Set();
  const items = [];
  for (const a of win.document.getAnimations()) {
    const el = a.effect?.target;
    if (!el || seen.has(el)) continue;
    seen.add(el);
    const cs = win.getComputedStyle(el);
    if (cs.display === 'none') continue;
    const rect = el.getBoundingClientRect();
    const t = a.effect.getComputedTiming?.() ?? {};
    items.push({ el, label: labelOf(el), rect, opacity: Number(cs.opacity), progress: t.progress, anim: a });
  }
  return items;
}

function drawBrackets(ctx, x, y, w, h, len = 18) {
  ctx.beginPath();
  ctx.moveTo(x, y + len); ctx.lineTo(x, y); ctx.lineTo(x + len, y);
  ctx.moveTo(x + w - len, y); ctx.lineTo(x + w, y); ctx.lineTo(x + w, y + len);
  ctx.moveTo(x + w, y + h - len); ctx.lineTo(x + w, y + h); ctx.lineTo(x + w - len, y + h);
  ctx.moveTo(x + len, y + h); ctx.lineTo(x, y + h); ctx.lineTo(x, y + h - len);
  ctx.stroke();
}

function drawCameraLayer(ctx, geo, world, targets, aspect) {
  const { sw, sh, fx, fy, fw, fh, scale, w, h } = geo;
  ctx.save();
  ctx.fillStyle = 'rgba(7, 7, 12, 0.54)';
  ctx.beginPath();
  ctx.rect(0, 0, sw, sh);
  ctx.rect(fx, fy, fw, fh);
  ctx.fill('evenodd');

  ctx.strokeStyle = 'rgba(79, 172, 254, 0.85)';
  ctx.lineWidth = 1.5;
  ctx.strokeRect(fx + 0.5, fy + 0.5, fw - 1, fh - 1);
  ctx.strokeStyle = '#ff5a5f';
  ctx.lineWidth = 2.5;
  drawBrackets(ctx, fx, fy, fw, fh, 18);

  const badge = `REC ${w}x${h} (${aspect})`;
  ctx.font = '600 11px ui-monospace, SFMono-Regular, monospace';
  const tw = ctx.measureText(badge).width + 24;
  const by = Math.max(4, fy - 24);
  ctx.fillStyle = 'rgba(18, 18, 26, 0.9)';
  ctx.fillRect(fx, by, tw, 20);
  ctx.fillStyle = '#ff5a5f';
  ctx.beginPath();
  ctx.arc(fx + 10, by + 10, 3.5, 0, Math.PI * 2);
  ctx.fill();
  ctx.fillStyle = '#f3f4f8';
  ctx.fillText(badge, fx + 19, by + 14);

  if (w > h) {
    const pw = fh * (9 / 16);
    const px = fx + (fw - pw) / 2;
    ctx.setLineDash([5, 5]);
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.22)';
    ctx.lineWidth = 1;
    ctx.strokeRect(px, fy, pw, fh);
    ctx.setLineDash([]);
    ctx.fillStyle = 'rgba(255, 255, 255, 0.42)';
    ctx.fillText('9:16', px + 6, fy + 14);
  }

  if (world) {
    const wx = fx + world.rect.left * scale;
    const wy = fy + world.rect.top * scale;
    const ww = world.rect.width * scale;
    const wh = world.rect.height * scale;
    const cam = world.matrix;
    ctx.setLineDash([6, 4]);
    ctx.strokeStyle = 'rgba(166, 125, 255, 0.75)';
    ctx.lineWidth = 1.5;
    ctx.strokeRect(wx, wy, ww, wh);
    ctx.setLineDash([]);
    const camTxt = `WORLD ${world.id}  scale ${cam.sx}x  pan ${cam.tx},${cam.ty}  rot ${cam.rot}deg`;
    ctx.fillStyle = 'rgba(166, 125, 255, 0.92)';
    ctx.fillText(camTxt, Math.max(8, fx + 8), Math.min(sh - 8, fy + fh + 16));
  }

  for (const item of targets) {
    if (item.el.hasAttribute?.('data-world')) continue;
    const r = item.rect;
    const fullyOutside = r.right <= 0 || r.left >= w || r.bottom <= 0 || r.top >= h;
    const partlyOutside = r.left < -2 || r.top < -2 || r.right > w + 2 || r.bottom > h + 2;
    if ((!fullyOutside && !partlyOutside) || r.width < 1 || r.height < 1) continue;
    const sx = fx + r.left * scale;
    const sy = fy + r.top * scale;
    ctx.setLineDash([4, 3]);
    ctx.strokeStyle = 'rgba(255, 184, 77, 0.85)';
    ctx.lineWidth = 1.25;
    ctx.strokeRect(sx, sy, r.width * scale, r.height * scale);
    ctx.setLineDash([]);
    ctx.fillStyle = 'rgba(255, 184, 77, 0.95)';
    const lx = Math.max(4, Math.min(sw - 96, sx + 4));
    const ly = Math.max(14, Math.min(sh - 6, sy - 4));
    ctx.fillText(`${item.label} (${fullyOutside ? 'off-cam' : 'clip'})`, lx, ly);
  }
  ctx.restore();
}

function drawSafeZones(ctx, { fx, fy, fw, fh }) {
  ctx.save();
  ctx.setLineDash([4, 4]);
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.25)';
  ctx.lineWidth = 1;
  for (const pct of [0.8, 0.9]) {
    const mw = fw * pct, mh = fh * pct;
    ctx.strokeRect(fx + (fw - mw) / 2, fy + (fh - mh) / 2, mw, mh);
  }
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.14)';
  for (const k of [1 / 3, 2 / 3]) {
    ctx.beginPath(); ctx.moveTo(fx + fw * k, fy); ctx.lineTo(fx + fw * k, fy + fh); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(fx, fy + fh * k); ctx.lineTo(fx + fw, fy + fh * k); ctx.stroke();
  }
  ctx.setLineDash([]);
  ctx.restore();
}

function drawBoxes(ctx, geo, targets, selectedEl) {
  const { fx, fy, scale, sw, sh } = geo;
  ctx.save();
  ctx.font = '11px ui-monospace, SFMono-Regular, monospace';
  const placed = [{ x: fx, y: Math.max(4, fy - 24), w: 220, h: 22 }];
  const hits = (a, b) => a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
  for (const item of targets) {
    if (item.el.hasAttribute?.('data-world')) continue;
    const { rect: r, label, opacity, el } = item;
    if (r.width < 1 || r.height < 1) continue;
    const sel = el === selectedEl;
    const sx = fx + r.left * scale;
    const sy = fy + r.top * scale;
    ctx.strokeStyle = sel ? '#4facfe' : 'rgba(79, 172, 254, 0.55)';
    ctx.lineWidth = sel ? 2 : 1;
    ctx.strokeRect(sx, sy, r.width * scale, r.height * scale);
    const tag = `${label} · op ${opacity.toFixed(2)} · ${Math.round(r.width)}x${Math.round(r.height)}`;
    const tw = ctx.measureText(tag).width + 8;
    const lx = Math.max(4, Math.min(sw - tw - 4, sx));
    let ly = Math.max(2, sy - 16);
    while (ly + 16 < sh && placed.some((p) => hits({ x: lx, y: ly, w: tw, h: 16 }, p))) ly += 16;
    placed.push({ x: lx, y: ly, w: tw, h: 16 });
    ctx.fillStyle = sel ? 'rgba(79, 172, 254, 0.92)' : 'rgba(15, 16, 24, 0.8)';
    ctx.fillRect(lx, ly, tw, 15);
    ctx.fillStyle = sel ? '#091018' : '#cfe7ff';
    ctx.fillText(tag, lx + 4, ly + 11);
  }
  ctx.restore();
}

function drawPath(ctx, geo, points) {
  if (!points || points.length < 2) return;
  const { fx, fy, scale } = geo;
  ctx.save();
  ctx.strokeStyle = 'rgba(255, 200, 87, 0.85)';
  ctx.lineWidth = 1.75;
  ctx.beginPath();
  points.forEach((p, i) => {
    const x = fx + p.x * scale;
    const y = fy + p.y * scale;
    if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
  });
  ctx.stroke();
  for (const [i, p] of points.entries()) {
    ctx.fillStyle = i === 0 || i === points.length - 1 ? '#ff5a5f' : '#ffc857';
    ctx.beginPath();
    ctx.arc(fx + p.x * scale, fy + p.y * scale, i === 0 || i === points.length - 1 ? 4 : 2.4, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}

function drawHud(ctx, { world, t, fps, activeCount, stageName }) {
  const f = Math.round(t * fps);
  const parts = [
    world ? `WORLD ${world.id}` : 'NO WORLD',
    `${t.toFixed(2)}s · f${f} @ ${fps}fps`,
    `${activeCount} anim`,
    ...(stageName ? [`stage: ${stageName}`] : []),
  ];
  const text = parts.join('   |   ');
  ctx.save();
  ctx.font = '500 11px ui-monospace, SFMono-Regular, monospace';
  const tw = ctx.measureText(text).width + 18;
  ctx.fillStyle = 'rgba(14, 15, 22, 0.84)';
  ctx.fillRect(10, 10, tw, 22);
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.14)';
  ctx.strokeRect(10.5, 10.5, tw - 1, 21);
  ctx.fillStyle = '#e8ecf5';
  ctx.fillText(text, 19, 25);
  ctx.restore();
}

function overlayGeometry(stage, frame, dims) {
  const sw = stage.clientWidth;
  const sh = stage.clientHeight;
  const { w, h } = dims;
  const fx = parseFloat(frame.style.left) || 0;
  const fy = parseFloat(frame.style.top) || 0;
  const m = /scale\(([^)]+)\)/.exec(frame.style.transform || '');
  const scale = m ? Number(m[1]) : 1;
  return { sw, sh, fx, fy, fw: w * scale, fh: h * scale, scale, w, h };
}

function isOverlayActive(flags, st) {
  return flags.camera || flags.safe || flags.boxes || Boolean(flags.paths && st.selectedRow);
}

function clearOverlayCanvas(canvas) {
  const ctx = canvas.getContext('2d');
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, canvas.width, canvas.height);
}

function readOverlayScene(win, flags, selectedRow) {
  const needScene = flags.camera || flags.boxes || flags.safe;
  return {
    world: needScene ? activeWorld(win) : null,
    targets: needScene ? activeTargets(win) : [],
    selEl: selectedRow?.animation?.effect?.target ?? null,
  };
}

function paintOverlays(ctx, { geo, dpr, flags, world, targets, selEl, pts, st }) {
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, geo.sw, geo.sh);
  if (flags.camera) drawCameraLayer(ctx, geo, world, targets, st.aspect);
  if (flags.safe) drawSafeZones(ctx, geo);
  if (flags.boxes) drawBoxes(ctx, geo, targets, selEl);
  if (pts) drawPath(ctx, geo, pts);
  if (flags.boxes || flags.safe) {
    drawHud(ctx, { world, t: st.t, fps: st.fps, activeCount: targets.length, stageName: st.stageName });
  }
}

export function createOverlays({ stage, frame, canvas, getState }) {
  const flags = { camera: true, boxes: false, paths: false, safe: false };
  const pathCache = new Map();
  let sampling = false;
  let renderToken = 0;
  let cachedGeo = null;
  let hadDrawn = false;
  let lastW = 0, lastH = 0, lastDpr = 0;

  if (typeof ResizeObserver === 'function' && stage) {
    new ResizeObserver(() => { cachedGeo = null; }).observe(stage);
  }

  async function sampleMotionPath(win, row, rev, aspect) {
    const el = row?.animation?.effect?.target;
    if (!win || !el || !row.span) return null;
    const key = `${rev}:${aspect}:${row.id}`;
    if (pathCache.has(key)) return pathCache.get(key);
    if (sampling) return null;
    sampling = true;
    const [t0, t1] = row.span;
    const pts = [];
    try {
      for (let i = 0; i < PATH_SAMPLES; i++) {
        const at = t0 + ((t1 - t0) * i) / (PATH_SAMPLES - 1);
        await seekTo(at, win, true);
        const r = el.getBoundingClientRect();
        pts.push({ x: r.left + r.width / 2, y: r.top + r.height / 2 });
      }
      pathCache.set(key, pts);
      return pts;
    } catch { return null; } finally {
      sampling = false;
      try { await seekTo(getState().t, win); } catch { /* ignore restore error */ }
    }
  }

  async function render() {
    const token = ++renderToken;
    const st = getState();
    if (!isOverlayActive(flags, st)) {
      if (hadDrawn) { hadDrawn = false; clearOverlayCanvas(canvas); }
      return;
    }
    if (!st.win) return;
    const pts = (flags.paths && st.selectedRow)
      ? await sampleMotionPath(st.win, st.selectedRow, st.rev, st.aspect)
      : null;
    if (token !== renderToken || !st.win) return;
    // Batch all DOM / layout reads before any canvas writes or draws.
    const dpr = window.devicePixelRatio || 1;
    const geo = cachedGeo || (cachedGeo = overlayGeometry(stage, frame, st.dims()));
    const { world, targets, selEl } = readOverlayScene(st.win, flags, st.selectedRow);

    const cw = Math.max(1, Math.round(geo.sw * dpr));
    const ch = Math.max(1, Math.round(geo.sh * dpr));
    if (cw !== lastW || ch !== lastH || dpr !== lastDpr) {
      canvas.width = cw;
      canvas.height = ch;
      lastW = cw; lastH = ch; lastDpr = dpr;
    }
    paintOverlays(canvas.getContext('2d'), { geo, dpr, flags, world, targets, selEl, pts, st });
    hadDrawn = true;
  }

  return {
    flags,
    toggle(key) { flags[key] = !flags[key]; cachedGeo = null; stage.classList.toggle('overscan', flags.camera); return flags[key]; },
    invalidateGeo() { cachedGeo = null; },
    clearCache() { pathCache.clear(); },
    render,
  };
}
