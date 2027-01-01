import * as THREE from 'three';
window.THREE = THREE;
import '../../../core/engine/page-api.js';
import { buildDesk } from './desk.js';
import { RoundedBoxGeometry } from './RoundedBoxGeometry.js';

const W = window.WORDS, B = 60 / W.bpm, $ = (id) => document.getElementById(id), TAU = Math.PI * 2;
const cl = (x) => Math.min(1, Math.max(0, x)), mix = (a, b, k) => a + (b - a) * k, pr = (x, a, b) => cl((x - a) / (b - a));
const oE = (k) => k >= 1 ? 1 : 1 - Math.pow(2, -10 * k), iE = (k) => k <= 0 ? 0 : Math.pow(2, 10 * k - 10), io = (k) => k < .5 ? 16 * k ** 5 : 1 - Math.pow(-2 * k + 2, 5) / 2, oQ = (k) => 1 - (1 - k) ** 3, bk = (k) => 1 + 2.4 * (k - 1) ** 3 + 1.4 * (k - 1) ** 2;
const hash = (a, b = 0) => { const s = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return s - Math.floor(s); };
const pulse = (b, k = 6) => Math.exp(-(b - Math.floor(b)) * k);           // 1 on every beat, then decays
const steps = (b) => Math.floor(b) + oE(cl((b - Math.floor(b)) * 1.5));     // jumps on the beat
const T = (el, s, o) => { el.style.transform = s; if (o !== undefined) el.style.opacity = o; };
const vis = (el, on) => { el.style.visibility = on ? 'inherit' : 'hidden'; return on; };
const at = (el, x, y, tx) => { el.style.left = x + 'px'; el.style.top = y + 'px'; if (tx !== undefined && el.textContent !== tx) el.textContent = tx; };
const co = (x, y) => `x:${Math.round(x)} y:${Math.round(y)}`;
const type = (s, k) => s.slice(0, Math.round(s.length * cl(k)));
const txt = (el, s) => { if (el.textContent !== s) el.textContent = s; };
const st = $('st');
const say = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');
document.querySelectorAll('[data-w]').forEach((e) => { e.textContent = e.dataset.w === 'tempo' ? W.bpm + ' bpm' : W[e.dataset.w]; });
// text width at a size, and the largest size up to `max` that fits `room`
const ruler = document.createElement('canvas').getContext('2d');
const wide = (font, s, track = 0) => { ruler.font = font; return ruler.measureText(s).width + track * s.length; };
const fit = (words, max, room, track) => Math.min(max, max * room / Math.max(...words.map((w) => wide(`900 ${max}px Unb`, w, track * max))));
let fitted = false;
function fitTitles() {
  if (fitted || !document.fonts.check('900 100px Unb')) return; fitted = true;
  const big = fit([W.title1, W.title2], 330, 1500, -.055); $('big').style.fontSize = big + 'px';
  $('ename').style.fontSize = fit([W.name], 128, 940, -.055) + 'px'; $('cvt').style.fontSize = fit([W.title1, W.title2], 116, 610, -.05) + 'px';
}

// ---- one-time DOM ----
const ringImgs = ['eye', 'hands2-neg', 'garden', 'dove-neg', 'y2k', 'lily'];
$('rings').innerHTML = ringImgs.map((n) => `<div class="a rg" style="left:830px;top:410px;width:260px;height:260px;border-radius:50%;overflow:hidden;background:#fff4ec"><img src="assets/${n}.jpg" style="width:100%;height:100%;object-fit:cover"></div>`).join('') + `<div class="se" id="rt" style="left:0;width:1920px;text-align:center;top:498px;font-size:70px">${say(W.loading)}</div>`;
const rgs = [...document.querySelectorAll('.rg')];
$('tq').innerHTML = Array.from({ length: 8 }, () => '<div class="sq"></div>').join(''); const sqs = [...$('tq').children];
const petal = 'M0 -10 C-34 -30 -44 -78 0 -96 C10 -78 8 -66 22 -62 C40 -56 34 -24 0 -10 Z';
$('flw').innerHTML = [0, 1, 2, 3, 4].map((i) => `<path d="${petal}" transform="rotate(${i * 72})" fill="#170b13"/>`).join('') + '<circle r="15" fill="#ff3f8e"/><circle r="6" fill="#fff4ec"/>';
const stripN = [['garden', 'dove-neg', 'y2k', 'eye', 'field', 'hands-hot', 'book', 'lily2', 'garden', 'dove-neg', 'y2k', 'eye'], ['hands2', 'desk2', 'garden-hot', 'y2k2', 'dove', 'eye-neg', 'garden2', 'desk', 'hands2', 'desk2', 'garden-hot', 'y2k2']];
$('strips').innerHTML = stripN.map((r, i) => `<div class="strip" style="top:${i ? 862 : 12}px">${r.map((n) => `<div><img class="cov" src="assets/${n}.jpg"></div>`).join('')}</div>`).join(''); const strips = [...document.querySelectorAll('.strip')];
const MT = [['dove-neg', 48, 49, 1], ['hands2', 49, 49.5, 0], ['garden-hot', 49.5, 50, 1], ['eye-neg', 50, 50.5, 0], ['y2k', 50.5, 51, 0], ['garden2', 51, 51.5, 1], ['eye', 51.5, 52.05, 0]];
$('mont').innerHTML = MT.map(([n, , , k]) => `<div class="s">${k ? `<div class="f" style="right:calc(50% - 1px)"><img src="assets/${n}.jpg" style="height:1300px;left:-420px;top:-110px"></div><div class="f" style="left:50%;transform:scaleX(-1)"><img src="assets/${n}.jpg" style="height:1300px;left:-420px;top:-110px"></div>` : `<img class="cov" src="assets/${n}.jpg">`}</div>`).join(''); const mts = [...$('mont').children];
// notebook leaves: front and back face each
const flower = (c, r) => `<svg class="a" width="${r}" height="${r}" viewBox="-100 -100 200 200">${[0, 1, 2, 3, 4].map((i) => `<path d="${petal}" transform="rotate(${i * 72})" fill="${c}"/>`).join('')}<circle r="15" fill="#fff4ec"/></svg>`;
const dots = 'radial-gradient(circle,#d9cbc6 2px,transparent 2.4px) 12px 12px/38px 38px', face = 'position:absolute;inset:0;backface-visibility:hidden;overflow:hidden;';
const curve = (d, l, y) => `<g transform="translate(150 ${y})"><path d="M0 0V190H330" stroke="#1a0d14" stroke-width="5"/><path d="${d}" stroke="#ff3f8e" stroke-width="8"/></g><text x="500" y="${y + 140}" font-family="Hand" font-size="62" font-weight="700" fill="#1a0d14">${l}</text>`;
$('flips').innerHTML = [
  [`background:linear-gradient(90deg,#f3b4cb,#ffc9dc 8%);border-radius:0 22px 22px 0`, `<div class="a" style="left:172px;top:210px">${flower('#ff3f8e', 350)}</div><div class="a" style="left:0;width:694px;text-align:center;top:588px;font:900 116px/108px Unb;letter-spacing:-.05em;color:#1a0d14" id="cvt">${say(W.title1)}<br>${say(W.title2)}</div><div class="se" style="left:0;width:694px;text-align:center;top:826px;font-size:52px;color:#1a0d14">${say(W.cover)}</div>`, `background:repeating-linear-gradient(0deg,rgba(255,63,142,.16) 0 40px,transparent 40px 110px),repeating-linear-gradient(90deg,rgba(255,63,142,.16) 0 40px,transparent 40px 110px),#ffe3ec`, `<div class="a" style="left:107px;top:360px;width:480px;height:260px;background:#fffaf4;border-radius:18px;transform:rotate(-4deg);box-shadow:0 10px 24px rgba(120,20,60,.2)"><div class="hand" style="left:44px;top:46px;font-size:56px;color:#7b5568">this belongs to</div><div class="hand" style="left:44px;top:122px;font-size:92px;color:#ff3f8e">the internet</div></div>`],
  [`background:${dots},#fffaf4`, `<svg class="a" width="694" height="1006" fill="none">${curve('M0 190C10 60 90 6 320 4', 'ease out', 110)}${curve('M0 188C230 186 306 130 320 4', 'ease in', 400)}${curve('M0 188C190 186 130 6 320 4', 'both!', 690)}</svg>`, `background:${dots},linear-gradient(270deg,#e6dad2,#fffaf4 9%)`, `<div class="hand hw" style="left:66px;top:120px;font-size:88px;color:#1a0d14">${say(W.note1)}</div><div class="hand hw" style="left:66px;top:216px;font-size:88px;color:#1a0d14">${say(W.note2)}</div><div class="a" id="skf" style="left:150px;top:400px;width:400px;height:400px">${flower('#1a0d14', 400)}</div><div class="hand hw" style="left:300px;top:850px;font-size:66px;color:#2f49ff">${say(W.sign)}</div>`],
].reduce((o, l, i) => i ? [[...o[0].slice(0, 2), ...l.slice(2)]] : [l], []).map(([a, ai, b, bi]) => `<div class="a lf" style="inset:0;transform-style:preserve-3d;transform-origin:0 50%"><div style="${face}${a}">${ai}</div><div style="${face}transform:rotateY(180deg);border-radius:22px 0 0 22px;${b}">${bi}</div></div>`).join('');
const leaves = [...document.querySelectorAll('.lf')];
$('pgR').innerHTML = `<div class="hand hw" style="left:70px;top:110px;font-size:80px;color:#2f49ff">${say(W.ps)}</div><div class="hand hw" style="left:58px;top:270px;font-size:148px;color:#1a0d14">${say(W.hand1)}</div><div class="hand hw" style="left:58px;top:420px;font-size:148px;color:#1a0d14">${say(W.hand2)}</div><svg class="a" width="694" height="1006" fill="none" stroke="#ff3f8e" stroke-width="11" stroke-linecap="round"><path id="ul" d="M70 650 C260 622 470 622 620 636 C420 646 260 662 180 690 C330 678 440 680 540 690" pathLength="1" stroke-dasharray="1"/></svg><div id="stk"></div>`;
$('stk').innerHTML = [[90, 760, 170, '#ff3f8e'], [290, 800, 130, '#2f49ff'], [450, 750, 180, '#ff8a4d']].map(([x, y, r, c]) => `<div class="a" style="left:${x}px;top:${y}px;width:${r}px;height:${r}px">${flower(c, r)}</div>`).join(''); const stk = [...$('stk').children];
const hws = [...document.querySelectorAll('.hw')], HW = [[70.3, 71], [70.8, 72], [72, 73.4], [68.6, 69.5], [69.4, 70.4], [72.8, 73.8]];
const scs = [...$('scs').children];

// ---- 2D cell effects ----
const C = 40, NX = 48, NY = 27, fx = $('fx').getContext('2d');
const wipeAt = (i, j) => (i / NX) * .62 + hash(i, j) * .2 + hash(Math.floor(i / 3), Math.floor(j / 3) + 9) * .18;
const block = (i, j) => `M${i * C} ${j * C}h${C + 1}v${C + 1}h${-C - 1}z`;
function checker(i, j) {
  fx.fillStyle = hash(j, i) > .75 ? '#ff8fc0' : '#2f49ff';
  for (let u = 0; u < 4; u++) for (let v = 0; v < 4; v++) if ((u + v) % 2) fx.fillRect(i * C + u * 10, j * C + v * 10, 10, 10);
}
function edgeCell(i, j, q) {
  if (q <= 0 || q >= .3) return;
  if (q >= .2) return checker(i, j);
  fx.fillStyle = '#2f49ff'; fx.fillRect(i * C, j * C, C + 1, C + 1);
}
function wipeOut(el, k) { // cells of the old scene vanish left to right; blue cells ride the edge
  let d = '';
  for (let i = 0; i < NX; i++) for (let j = 0; j < NY; j++) {
    const q = k * 1.4 - wipeAt(i, j); if (q < .1) d += block(i, j);
    edgeCell(i, j, q);
  }
  el.style.clipPath = d ? `path("${d}")` : 'path("M0 0")';
}
const stars = Array.from({ length: 150 }, (_, i) => [hash(i, 1) * 1920, hash(i, 2) * 760, 1 + hash(i, 3) * 2.4, hash(i, 4) * 6]);
function planet(b) {
  const g = $('pcv').getContext('2d'), s = g.createLinearGradient(0, 0, 0, 1080); s.addColorStop(0, '#120a1c'); s.addColorStop(1, '#4a1238'); g.fillStyle = s; g.fillRect(0, 0, 1920, 1080);
  for (const [x, y, r, p] of stars) { g.globalAlpha = .35 + .65 * Math.abs(Math.sin(b * 1.2 + p)); g.fillStyle = '#ffe3ef'; g.fillRect(x, y, r, r); } g.globalAlpha = 1;
  const cy = 1980, R = 1290, h = g.createRadialGradient(960, cy, R - 30, 960, cy, R + 330); h.addColorStop(0, 'rgba(255,190,220,1)'); h.addColorStop(.12, 'rgba(255,63,142,.75)'); h.addColorStop(1, 'rgba(255,63,142,0)'); g.fillStyle = h; g.beginPath(); g.arc(960, cy, R + 330, 0, TAU); g.fill();
  g.save(); g.beginPath(); g.arc(960, cy, R, 0, TAU); g.clip(); const p = g.createRadialGradient(960, cy, R - 420, 960, cy, R); p.addColorStop(0, '#170b1c'); p.addColorStop(.86, '#341032'); p.addColorStop(1, '#ff6fae'); g.fillStyle = p; g.fillRect(0, 600, 1920, 480);
  g.fillStyle = '#ff5fa2'; for (let a = -42; a <= 42; a += 1.5) for (let r = 0; r < 14; r++) { const q = (a + (b * .6) % 1.5) * Math.PI / 180, rr = R - 26 - r * 36; g.globalAlpha = .65 - r * .04; g.beginPath(); g.arc(960 + Math.sin(q) * rr, cy - Math.cos(q) * rr, 5.5 - r * .24, 0, TAU); g.fill(); } g.restore(); g.globalAlpha = 1;
}
const wc = $('wcv').getContext('2d'), cols = ['#ff3f8e', '#ff5c9f', '#ff7db2', '#ff9ac0', '#ffb39f', '#ffc98d', '#ffd9a8', '#ffc2d8', '#c3b2ff', '#a9b5ff'];
function wave(b) { wc.fillStyle = cols[0]; wc.fillRect(0, 0, 960, 540); for (let i = 1; i < 10; i++) { wc.fillStyle = cols[i]; wc.beginPath(); for (let a = 0; a <= 72; a++) { const q = a / 72 * TAU, r = (1080 - i * 104) * (1 + .1 * Math.sin(q * 3 + b * .32 + i * .5) + .05 * Math.sin(q * 5 - b * .4 + i)); wc.lineTo(860 + Math.cos(q) * r * .95 - i * 34, 640 + Math.sin(q) * r * .7 - i * 22); } wc.fill(); } }

// ---- WebGL: field cards, desk, phone ----
let G = null; const loaded = () => [...document.images].every((i) => i.complete && i.naturalWidth);
const tex = (w, h, draw) => { const c = document.createElement('canvas'); c.width = w; c.height = h; draw(c.getContext('2d'), w, h); const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 8; return t; };
const cover = (g, img, w, h) => { const s = Math.max(w / img.naturalWidth, h / img.naturalHeight), a = img.naturalWidth * s, b = img.naturalHeight * s; g.drawImage(img, (w - a) / 2, (h - b) / 2, a, b); };
function build() {
  const r = new THREE.WebGLRenderer({ canvas: $('gl'), antialias: true, alpha: true, preserveDrawingBuffer: true }); r.setPixelRatio(1); r.setSize(Math.round(innerWidth * (devicePixelRatio || 1)), Math.round(innerHeight * (devicePixelRatio || 1)), false);
  r.setClearColor(0, 0); r.shadowMap.enabled = true; r.shadowMap.type = THREE.PCFShadowMap; r.toneMapping = THREE.ACESFilmicToneMapping; r.toneMappingExposure = 1.3;
  const desk = buildDesk(r), im = (n) => [...document.images].find((i) => i.src.endsWith('/' + n + '.jpg'));
  // cards
  const fs = new THREE.Scene(); fs.environment = desk.env; const fc = new THREE.PerspectiveCamera(32, 16 / 9, .1, 60); fs.add(new THREE.HemisphereLight('#fff', '#ffc0da', 1.4)); const dl = new THREE.DirectionalLight('#fff', 2); dl.position.set(-3, 5, 6); fs.add(dl);
  const names = ['garden', 'y2k', 'hands2', 'eye', 'dove-neg', 'desk2', 'garden-hot', 'lily2', 'eye-neg'], glass = new THREE.MeshPhysicalMaterial({ color: '#fff', transparent: true, opacity: .42, roughness: .08, metalness: .1, clearcoat: 1 }), box = new RoundedBoxGeometry(2.0, 1.3, .2, 5, .1);
  const cards = names.map((n, i) => {
    const g = new THREE.Group(), u = { value: 0 }, map = tex(900, 560, (c, w, h) => { c.beginPath(); c.roundRect(0, 0, w, h, 34); c.clip(); cover(c, im(n), w, h); c.fillStyle = 'rgba(20,10,18,.82)'; c.fillRect(0, 0, w, 52); ['#ff3f8e', '#ffd84d', '#a9b5ff'].forEach((k, q) => { c.fillStyle = k; c.beginPath(); c.arc(34 + q * 34, 26, 10, 0, 7); c.fill(); }); c.fillStyle = '#fff4ec'; c.font = '600 26px Mono'; c.fillText(n.replace(/-.*|(?<=[a-z])2$/g, '') + '.jpg', 150, 35); });
    const m = new THREE.MeshBasicMaterial({ map, transparent: true, toneMapped: false }); m.onBeforeCompile = (s) => { s.uniforms.uK = u; s.fragmentShader = 'uniform float uK;\n' + s.fragmentShader.replace('#include <map_fragment>', '#include <map_fragment>\nvec2 ce=floor(vMapUv*vec2(16.,10.));float hh=fract(sin(dot(ce,vec2(127.1,311.7)))*43758.5453);if(hh>uK*1.25)discard;if(hh>uK*1.25-.22)diffuseColor.rgb=mix(vec3(1.),vec3(1.,.25,.56),step(.5,fract(hh*7.)));'); };
    const p = new THREE.PlaneGeometry(1.84, 1.14); for (const s of [1, -1]) { const q = new THREE.Mesh(p, m); q.position.z = s * .106; q.rotation.y = s < 0 ? Math.PI : 0; q.renderOrder = 2; g.add(q); } const gl = new THREE.Mesh(box, glass); g.add(gl); fs.add(g); return { g, u, gl, i };
  });
  // phone in the night
  const ps = new THREE.Scene(); ps.environment = desk.env; const pc = new THREE.PerspectiveCamera(30, 16 / 9, .1, 60); pc.position.set(0, .3, 7.4); pc.lookAt(0, 0, 0); ps.add(new THREE.HemisphereLight('#ffe0ee', '#ff3f8e', 1.3)); const k1 = new THREE.DirectionalLight('#fff', 2.6); k1.position.set(-3, 4, 5); ps.add(k1); const k2 = new THREE.DirectionalLight('#ff5fa2', 4); k2.position.set(3, -3, -3); ps.add(k2);
  const ph = desk.phone.clone(true), piv = new THREE.Group(); ph.position.set(0, 0, 0); ph.rotation.set(0, 0, 0); ph.scale.setScalar(1.38); piv.add(ph); ps.add(piv); const lid = ph.getObjectByName('lid'), scr = ph.getObjectByName('screen');
  scr.material = new THREE.MeshBasicMaterial({ toneMapped: false, map: tex(450, 640, (c, w, h) => { const l = c.createLinearGradient(0, 0, 0, h); l.addColorStop(0, '#ffd3e5'); l.addColorStop(1, '#ff8fc0'); c.fillStyle = l; c.fillRect(0, 0, w, h); const bb = (x, y, a, s, f, z) => { c.fillStyle = f; c.beginPath(); c.roundRect(x, y, a, 100, 34); c.fill(); c.fillStyle = z; c.font = '600 44px San, monospace'; c.fillText(s, x + 28, y + 66); }; bb(26, 70, 330, W.chat1, '#fff', '#2a0b1c'); bb(110, 200, 314, W.chat2, '#2f49ff', '#fff'); bb(26, 330, 300, W.chat3, '#fff', '#2a0b1c'); bb(150, 460, 274, W.chat4, '#2f49ff', '#fff'); }) });
  return { r, desk, fs, fc, cards, ps, pc, piv, lid };
}
function draw3D(b) {
  if (vawe.layoutSeek || !loaded()) return; const on = (b >= 16 && b < 24.1) || (b >= 37.4 && b < 48) || (b >= 56.8 && b < 66.6); vis($('gl'), on && b < 65.1); if (!on) return; G ||= build();
  if (b < 25) {
    const q = b - 16, zoom = iE(pr(b, 22.6, 24)); G.fc.position.set(Math.sin(q * .16) * .7, .15 + q * .03, mix(12.5, 9.6, oE(pr(b, 16, 19))) - zoom * 9); G.fc.lookAt(0, 0, 0);
    const spin = -.35 + q * .16 + steps(b) * .22;
    G.cards.forEach(({ g, u, gl, i }) => { const k = pr(b, 15.5 + i * .1, 16.05 + i * .12), a = spin + i / 9 * TAU, R = mix(.7, 1.75, oE(pr(b, 15.6, 17.4))); u.value = k; const gk = Math.max(.001, bk(pr(b, 15.8 + i * .12, 16.4 + i * .12))); gl.scale.set(gk, gk, Math.min(1, gk)); g.position.set(Math.sin(a) * R * 1.02, Math.sin(i * 2.4) * 1.62 * Math.min(1, R / 1.75) + Math.sin(b * .5 + i) * .1, Math.cos(a) * R); g.rotation.set(Math.sin(b * .4 + i) * .1, a * 1 + Math.sin(i) * .3 - Math.round(a / Math.PI) * Math.PI, Math.sin(i * 5) * .07); g.scale.setScalar(1 + pulse(b) * .035); });
    G.r.toneMappingExposure = 1.1; G.r.render(G.fs, G.fc);
  } else if (b < 50) { G.r.toneMappingExposure = 1.3; G.desk.update(Math.max(0, (b - 38) * (60 / 157) * 1.52)); const k = pulse(b, 7) * .05; G.desk.camera.position.z -= k * 1.6; G.desk.camera.fov = 30 - iE(pr(b, 46.6, 48)) * 13; G.desk.camera.updateProjectionMatrix(); G.r.render(G.desk.scene, G.desk.camera); }
  else { if (b >= 64.1) { G.r.toneMappingExposure = 1.3; G.desk.update(mix(1.55, 4.1, pr(b, 64.1, 66.6))); G.desk.camera.fov = 17; G.desk.camera.updateProjectionMatrix(); G.r.render(G.desk.scene, G.desk.camera); $('plv').getContext('2d').drawImage($('gl'), 0, 0, 1920, 1080); if (b >= 65.1) return; } const up = oE(pr(b, 57.4, 60)), o = bk(pr(b, 59, 60.2)), z = oE(pr(b, 61, 62.6)); G.piv.position.set(0, mix(-4.6, -.55, up) - oQ(pr(b, 59, 60)) * .72 - z * 1.9, 0); G.piv.rotation.set(mix(.4, 1.18, up), mix(-5.2, -.22, up) + Math.sin(b * .6) * .08, .04); G.lid.rotation.x = -Math.max(0, o) * 2.72; G.r.toneMappingExposure = 1.15; G.r.render(G.ps, G.pc); }
}

function cursor(b) {
  const K = [[13.9, 1500, 1150, 1], [15, 1130, 560, 1], [15.45, 632, 470, 1], [15.6, 632, 470, 0], [25, 1500, 1200, 1], [26.4, 990, 560, 1], [27.7, 990, 560, 0], [28.5, 700, 1200, 1], [29.4, 600, 730, 1], [31.5, 600, 730, 0], [62.6, 1500, 1200, 1], [63.6, 1010, 640, 1], [64.6, 1010, 640, 0]], clicks = [15.5, 27, 29.6, 64];
  let i = -1; K.forEach((k, j) => { if (b >= k[0]) i = j; }); const on = i >= 0 && K[i][3] === 1 && i + 1 < K.length; if (!vis($('cur'), on)) return;
  const a = K[i], n = K[i + 1], k = io(pr(b, a[0], n[0])), c = clicks.reduce((m, t) => Math.max(m, 1 - Math.min(1, Math.abs(b - t) * 5)), 0); T($('cur'), `translate(${mix(a[1], n[1], k)}px,${mix(a[2], n[2], k)}px) rotate(${Math.sin(k * Math.PI) * -14}deg) scale(${1 - c * .24})`);
}

function eyeScene(b) {
  if (vis($('eye'), b < 4)) {
    const z = mix(4.2, 1.12, oE(pr(b, .1, 3.2))) * (1 + b * .015) + iE(pr(b, 3.1, 4)) * 12; $('ecam').style.transformOrigin = '948px 548px'; T($('ecam'), `scale(${z}) rotate(${mix(-14, 0, oE(pr(b, 0, 3)))}deg)`, 1);
    const k = oE(pr(b, .9, 2.2)) * (1 - pr(b, 3.2, 3.6)), g = $('ecv').getContext('2d'); g.clearRect(0, 0, 1920, 1080); for (let i = 0; i < NX; i++) for (let j = 0; j < NY; j++) { const d = Math.hypot((i - 23.5) / 24, (j - 13) / 13.5), h = hash(i, j + Math.floor(b * 4) * .0); if (d > 1.02 - k * .28 && h > .55 + (1.4 - d) * .42) { g.fillStyle = h > .95 ? '#ff3f8e' : h > .925 ? '#2f49ff' : 'rgba(255,244,236,.92)'; g.globalAlpha = k; g.fillRect(i * C, j * C, C, C); } }
    const S = mix(620, 215, oE(pr(b, .8, 2.4))), an = mix(1.3, .22, oE(pr(b, .8, 2.6))) + Math.sin(b * 2) * .03, P = [0, 1, 2, 3].map((i) => [948 + Math.cos(an + Math.PI / 4 + i * Math.PI / 2) * S * 1.4, 548 + Math.sin(an + Math.PI / 4 + i * Math.PI / 2) * S * 1.1]); let s = `<path d="M${P.map((p) => p.join(' ')).join('L')}Z"/>`; P.forEach((p, i) => { const n = P[(i + 1) % 4]; for (const q of [0, .5]) s += `<rect x="${mix(p[0], n[0], q) - 9}" y="${mix(p[1], n[1], q) - 9}" width="18" height="18" fill="#fff"/>`; });
    const pq = bk(pr(b, 2, 2.5)); s += `<rect x="${948 - 34 * pq}" y="${548 - 34 * pq}" width="${68 * Math.max(0, pq)}" height="${68 * Math.max(0, pq)}" fill="#ff3f8e" stroke="none"/><circle cx="948" cy="548" r="${11 * Math.max(0, pq)}" fill="#0f0b10" stroke="none"/>`; $('esvg').innerHTML = s; $('esvg').style.opacity = pr(b, .8, 1.1) * (1 - pr(b, 3.25, 3.5));
    at($('em1'), P[3][0] + 18, P[3][1] - 34, co(...P[3])); at($('em2'), P[1][0] - 150, P[1][1] + 24, co(...P[1])); $('em1').style.opacity = $('em2').style.opacity = $('esvg').style.opacity;
  }
}
function handsScene(b) {
  if (vis($('hands'), b >= 4 && b < 7.5)) {
    const k = oE(pr(b, 4, 6)); T($('hcam'), `scale(${1.03 + (b - 4) * .022})`, pr(b, 4, 4.25)); T($('hl'), `translate(${mix(-420, 30, k)}px,${mix(60, 0, k)}px)`); T($('hr'), `translate(${mix(420, -30, k)}px,${mix(-60, 0, k)}px)`); const a = pr(b, 4.7, 5.8); $('harc').style.strokeDashoffset = -b * 22; $('harc').style.opacity = a;
    let s = ''; [[700, 330], [1125, 520]].forEach(([x, y], i) => { const r = 16 + pulse(b, 4) * 12; s += `<circle cx="${x}" cy="${y}" r="${r * a}" stroke="#ff3f8e" stroke-width="4"/><circle cx="${x}" cy="${y}" r="${6 * a}" fill="#fff"/>`; }); $('hdots').innerHTML = s; T($('ht'), `translateY(${mix(26, 0, oE(pr(b, 4.6, 5.6)))}px)`, pr(b, 4.6, 5.1));
    vis($('hhot'), b >= 6 && b < 6.5); T($('hneg'), `scale(${1.25 - pr(b, 6.5, 7) * .15})`); vis($('hneg'), b >= 6.5 && b < 7); vis($('hdv'), b >= 7); T($('hdv'), `scale(${1.1 + pr(b, 7, 7.5) * .3})`);
  }
}
function sorryScene(b) {
  if (vis($('wht'), b >= 7.5 && b < 10.2)) {
    const s = W.sorry, k = io(pr(b, 7.7, 9.0)); txt($('wt'), s); const sw = wide('italic 128px Ser', s) + 8, x0 = 960 - sw / 2; $('wt').style.clipPath = `inset(-20% ${100 - (x0 + sw * k) / 19.2}% -20% 0)`; const g = iE(pr(b, 9.2, 10.15)); T($('wd'), `translate(${x0 + (sw + 12) * k - 6}px,${560 + Math.abs(Math.sin(k * Math.PI * 3)) * -110 * (1 - k * .5)}px) scale(${(1 + g * 100) * Math.min(1, pr(b, 7.5, 7.8) + .01)})`); const d = pr(b, 7.6, 9.6); T($('wdove'), `translate(${mix(-260, 2050, d)}px,${mix(210, -400, d)}px) rotate(${mix(14, -10, d)}deg) scale(${1 + Math.sin(b * 9) * .02},${1 - Math.abs(Math.sin(b * 5)) * .16})`);
  }
}
function loadingScene(b) {
  if (vis($('rings'), b >= 10 && b < 12.1)) { const col = iE(pr(b, 11.4, 12.05)); rgs.forEach((r, i) => { const a = i / 6 * TAU + b * .5 + oE(pr(b, 11, 12)) * 1.4, k = bk(pr(b, 10 + i * .13, 10.6 + i * .13)), R = 345 * (1 - col); T(r, `translate(${Math.cos(a) * R}px,${Math.sin(a) * R}px) scale(${Math.max(0, k) * (1 - col * .8)})`); r.firstChild.style.opacity = b > 10.5 + i * .16 ? 1 : 0; }); T($('rt'), `scale(${1 - col})`, pr(b, 10.3, 10.6)); }
}
function menuScene(b) {
  if (vis($('menu'), b >= 12 && b < 16)) {
    const k = oE(pr(b, 12, 13)), rows = [...$('mrows').children]; rows.forEach((r, i) => { const o = [1, 0, 0, 1][i], q = oE(pr(b, 12.1 + o * .15, 13.1 + o * .15)); T(r, `translateY(${(i < 2 ? 1 : -1) * mix(150, 0, q)}px)`, q * (1 - pr(b, 15.3, 15.6))); }); const c = io(pr(b, 15.45, 15.95)); $('mc').style.clipPath = `inset(${mix(0, 0, c)}px ${mix(mix(672, 0, k), 672, io(pr(b, 15.3, 15.6)))}px ${mix(mix(128, 0, k), 128, io(pr(b, 15.3, 15.6)))}px 0)`; const full = iE(pr(b, 15.5, 16)); $('mc').style.transformOrigin = '64px 64px'; T($('mc'), `translate(${mix(0, 336, io(pr(b, 15.4, 15.8)))}px,${mix(0, 64, io(pr(b, 15.4, 15.8)))}px) rotate(${full * 45}deg) scale(${1 + full * 26})`); $('mpl').style.opacity = 1 - pr(b, 15.6, 15.8); txt($('mt'), type(W.question1 + '\n' + W.question2, pr(b, 12.5, 14.2)) + (Math.floor(b * 2) % 2 && b < 15 ? '|' : ''));
  }
}
function fieldScene(b) {
  if (vis($('field'), b >= 16 && b < 24)) { const z = 1.06 + pr(b, 16, 24) * .1 + iE(pr(b, 22.8, 24)) * .8 + pulse(b) * .008; T($('fcam'), `scale(${z}) translateX(${-(b - 16) * 3}px)`); }
}
function fieldFront(b) {
  if (vis($('ftop'), b >= 16 && b < 24)) { T($('ffg'), `scale(${1.5 + iE(pr(b, 22.8, 24)) * 1.5}) translate(${-(b - 20) * 22}px,${mix(260, 70, oE(pr(b, 16, 18)))}px)`); [['w1', -1, 17], ['w2', 1, 18]].forEach(([n, s, a]) => { const k = oE(pr(b, a, a + 1)), o = iE(pr(b, 22.6, 23.8)); T($(n), `translateX(${s * (mix(160, 0, k) + o * 900)}px) scale(${1 + pulse(b) * .03})`, pr(b, a, a + .3)); }); }
}
// pink squares: they open over the field, then fly the camera through
function tunnelScene(b) {
  if (vis($('tun'), b >= 23.4 && b < 28)) {
    $('tun').style.background = b < 24.2 ? 'transparent' : '#c81e66'; const G2 = ['#d92a72', '#ff5c9f', '#c81e66', '#ff7db2', '#e8357f', '#ffa3c8', '#ff3f8e', '#fff4ec'], thru = iE(pr(b, 27, 28));
    sqs.forEach((q, i) => { const s = (2500 - i * 292) * mix(0, 1, oE(pr(b, 23.4 + i * .07, 24.5 + i * .07))) * (1 + pulse(b) * .03 * (8 - i) / 4) * (1 + thru * 7), r = steps(b) * 22.5 + i * mix(4, 13, Math.sin(b * .5) * .5 + .5) + b * 5; q.style.cssText = `width:100px;height:100px;margin:-50px;background:linear-gradient(${120 + i * 40}deg,${G2[i]},${G2[(i + 1) % 7]});`; T(q, `rotate(${r}deg) scale(${s / 100})`); });
    const k = bk(pr(b, 24.2, 25)), ck = 1 - Math.max(0, 1 - Math.abs(b - 27) * 4) * .16; T($('flw'), `rotate(${-steps(b) * 36 - b * 14}deg) scale(${Math.max(0, k) * ck * (1 + pulse(b) * .09) * (1 + thru * 9)})`);
  }
}
function statueScene(b) {
  if (vis($('stat'), b >= 28 && b < 32)) {
    const k = oE(pr(b, 28, 29.6)); T($('bust'), `translateY(${mix(980, 0, k) + Math.sin(b * Math.PI) * 7}px) scale(${1 + (b - 28) * .014})`); T($('halo'), `scale(${bk(pr(b, 29, 30)) * (1 + pulse(b) * .035)}) rotate(${b * 24}deg)`, b >= 29 ? 1 : 0); T($('halo2'), `scale(${oE(pr(b, 28.6, 30))}) rotate(${-b * 9}deg)`);
    const P = [[250, 180, -7], [1160, 130, 6], [-60, 440, 8], [1500, 330, -9]]; scs.forEach((c, i) => { const q = bk(pr(b, 28.5 + i * .25, 29.6 + i * .25)); T(c, `translate(${mix(720, P[i][0], q)}px,${mix(600, P[i][1], q) + Math.sin(b + i * 2) * 8}px) rotate(${P[i][2] * q + (b - 29) * (i % 2 ? 1.2 : -1.2)}deg) scale(${Math.max(0, q)})`); });
    const w = io(pr(b, 28.7, 29.6)); $('slb').style.clipPath = `inset(0 ${mix(754, 0, w)}px 0 0)`; const f = iE(pr(b, 31.1, 32)); T($('slb'), `scale(${oE(pr(b, 28.3, 28.9))})`); $('ckp').style.strokeDashoffset = 1 - oQ(pr(b, 29.6, 30)); $('sck').style.transform = `scale(${1 - Math.max(0, 1 - Math.abs(b - 29.6) * 5) * .1})`;
    const g = $('scv').getContext('2d'); g.clearRect(0, 0, 1920, 1080); const e = pr(b, 29.6, 31); if (e > 0 && e < 1) for (let i = 0; i < 90; i++) { const a = hash(i, 5) * TAU, R = 120 + oE(e) * (260 + hash(i, 6) * 420), z = 10 * Math.ceil(hash(i, 7) * 4) * (1 - e); g.fillStyle = ['#ff3f8e', '#ff8fc0', '#fff4ec', '#2f49ff'][i % 4]; g.fillRect(Math.round((583 + Math.cos(a) * R) / 10) * 10, Math.round((711 + Math.sin(a) * R) / 10) * 10, z, z); }
    if (f > 0) { g.fillStyle = '#ff3f8e'; const z = 166 + f * 3600; g.save(); g.translate(mix(583, 960, f), mix(711, 540, f)); g.rotate(f * .8); g.fillRect(-z / 2, -z / 2, z, z); g.restore(); }
  }
}
function titleScene(b) {
  if (vis($('title'), b >= 32 && b < 39.6)) {
    const d = pr(b, 33, 33.7); $('tblk').style.clipPath = `circle(${io(d) * 1150}px at 960px 540px)`; const g = oQ(pr(b, 31.7, 33.4)) * 150 - 25; const el = $('big'), m = Math.floor(b);
    const im = { 35: 'garden-hot', 36: 'field', 37: 'y2k' }[m]; el.style.backgroundImage = im ? (m === 35 ? 'linear-gradient(rgba(255,90,160,.5),rgba(255,90,160,.5)),' : '') + `url(assets/${im}.jpg)` : 'none'; el.style.backgroundSize = '1920px'; el.style.backgroundPosition = `50% ${40 + (b - m) * 12}%`; el.style.webkitBackgroundClip = im ? 'text' : ''; el.style.color = im ? 'transparent' : b < 33.35 ? '#1a0d14' : '#fff4ec'; el.style.webkitMask = b < 34 ? `linear-gradient(100deg,#000 ${g - 22}%,transparent ${g}%)` : 'none'; T(el, `scale(${mix(1.25, 1, oE(pr(b, 32, 34))) * (1 + (b >= 34 ? pulse(b) * .055 : 0))})`);
    strips.forEach((s, i) => { const k = oE(pr(b, 32.6, 33.8)); T(s, `translate(${i ? -1100 + (b - 32) * 95 : -(b - 32) * 95}px,${(i ? 1 : -1) * mix(260, 0, k)}px)`); }); $('tor').style.opacity = pr(b, 34, 34.5) * .8; $('tor').style.strokeDashoffset = -b * 14; const h = pr(b, 33.4, 34); $('title').querySelectorAll('.m:not([id])').forEach((e) => { e.style.opacity = h; });
    if (b >= 37.4) wipeOut($('title'), pr(b, 37.4, 39.6)); else $('title').style.clipPath = 'none';
  }
}
function montageScene(b) {
  if (vis($('mont'), b >= 48 && b < 52)) { mts.forEach((e, i) => { const [, a, z] = MT[i]; if (vis(e, b >= a && b < z)) { const k = pr(b, a, z); T(e, `scale(${mix(1.32, 1.06, oE(k)) + (i === 6 ? iE(k) * 9 : 0)}) rotate(${(i % 2 ? 1 : -1) * mix(3, 0, oE(k))}deg)`); } }); }
}
function typingScene(b) {
  if (vis($('type'), b >= 52 && b < 59.4)) {
    if (!vawe.layoutSeek) wave(b); const w = io(pr(b, 55.9, 56.7)), g = $('tcv').getContext('2d'); g.clearRect(0, 0, 1920, 1080); $('twin').style.borderRadius = w * 60 + 'px'; T($('twin'), `scale(${mix(1, .74, w)}) rotate(${w * -1.5}deg)`); $('tpk').style.clipPath = `circle(${oQ(pr(b, 56.3, 57.3)) * 1200}px at 960px 540px)`; $('tpk2').style.clipPath = `circle(${oQ(pr(b, 54.3, 55.4)) * 1200}px at 1470px 640px)`; T($('tbg'), `scale(${1.18 - pr(b, 55, 59) * .1})`);
    const k = bk(pr(b, 52.1, 53)); T($('tp'), `perspective(1600px) rotateX(${mix(50, 0, oE(pr(b, 52.1, 53.4)))}deg) rotateY(${Math.sin(b * .5) * 5}deg) translateY(${mix(500, 0, k)}px) scale(${1 + pulse(b) * .012})`); txt($('tt'), type(W.typed, pr(b, 52.7, 54.2)) + (Math.floor(b * 2) % 2 || b < 55 ? '|' : ''));
    [['t1', 130, 120, '#2f49ff', '#1b2cb4', -1], ['t2', 1580, 740, '#ff3f8e', '#a8134f', 1]].forEach(([n, x, y, c, dk, s], i) => { const q = bk(pr(b, 52.4 + i * .4, 53.4 + i * .4)); const e = $(n); e.style.background = c; e.style.boxShadow = Array.from({ length: 16 }, (_, j) => `${s * (j + 1)}px ${j + 1}px 0 ${dk}`).join(',') + ',0 50px 70px rgba(90,0,50,.35)'; at(e, x, y); T(e, `translateY(${Math.sin(b * .8 + i * 2) * 20}px) rotate(${s * (10 + Math.sin(b * .7) * 6)}deg) scale(${Math.max(0, q)})`); });
    if (b >= 57.2) { const e = pr(b, 57.2, 59.4); wipeOut($('type'), e); for (let i = 0; i < 130; i++) { const a = hash(i, 11) * .75, q = cl((e - a) * 3); if (q > 0 && q < 1) { fx.fillStyle = ['#ff3f8e', '#ffb39f', '#fff4ec', '#a9b5ff'][i % 4]; const z = 12 + hash(i, 13) * 26; fx.fillRect(a * 2100 + q * 260, hash(i, 12) * 1080 - q * q * 240, z * (1 - q), z * (1 - q)); } } } else $('type').style.clipPath = 'none';
  }
}
function planetScene(b) {
  if (vis($('planet'), b >= 56.8 && b < 65.1) && !vawe.layoutSeek) planet(b);
}
function messageScene(b) {
  if (vis($('msg'), b >= 61 && b < 65.1)) { const k = bk(pr(b, 61, 61.9)), c = Math.max(0, 1 - Math.abs(b - 64) * 5), z = 0; T($('mg'), `perspective(1500px) translateY(${mix(130, -20, k) + Math.sin(b) * 6}px) rotateY(${mix(26, -5, k) + z * 5}deg) rotateX(${mix(-20, 3, k)}deg) scale(${mix(.2, 1, k) + z * 5})`, pr(b, 61, 61.2)); $('mbtn').style.transform = `scale(${1 - c * .06})`; }
}
function playScene(b) {
  if (vis($('play'), b >= 64.1 && b < 66.6)) { const k = io(pr(b, 64.1, 64.9)), i = 1 - k; $('play').style.clipPath = `inset(${305 * i}px ${486 * i}px ${486 * i}px ${972 * i}px round ${24 * i}px)`; T($('plc'), `scale(${mix(1.0, 1.06, pr(b, 64.1, 66.6)) + pulse(b) * .02})`); $('plb').style.opacity = pr(b, 64.6, 64.9); $('plp').style.transform = `scaleX(${pr(b, 64.1, 68)})`; }
}
function notebookScene(b) {
  if (vis($('bk'), b >= 66.6)) {
    const sp = io(pr(b, 67.6, 69)), z = mix(1.75, 1, oE(pr(b, 66.6, 67.8))), z2 = mix(z, .93, sp) * (1 + pr(b, 69, 84) * .035); T($('bcam'), `translate(${mix(-23, 324, sp) * z2}px,${mix(0, -190, io(pr(b, 76.6, 78)))}px) scale(${z2 * (1 + (b < 76 ? pulse(b) * .006 : 0))}) rotate(${mix(-11, 0, oE(pr(b, 66.6, 68))) + sp * -1.2}deg)`);
    leaves.forEach((l, i) => { const k = io(pr(b, 67.6, 69)); T(l, `rotateY(${-180 * k + (i ? 0 : 0)}deg) skewY(${Math.sin(k * Math.PI) * -3}deg)`); l.style.zIndex = k > .5 ? i + 1 : 5 - i; });
    hws.forEach((h, i) => { const k = pr(b, HW[i][0], HW[i][1]); h.style.clipPath = `inset(-20% ${100 - k * 104}% -20% -5%)`; h.style.opacity = k > .01 ? 1 : 0; }); $('ul').style.strokeDashoffset = 1 - io(pr(b, 73.3, 74.2)); $('ul').style.opacity = b >= 73.4 ? 1 : 0; T($('skf'), `rotate(${(1 - oE(pr(b, 70, 71.4))) * -120}deg) scale(${Math.max(0, bk(pr(b, 70, 71)))})`); stk.forEach((s, i) => T(s, `rotate(${b * (i % 2 ? -12 : 12)}deg) scale(${Math.max(0, bk(pr(b, 73.8 + i * .3, 74.4 + i * .3))) * (1 + pulse(b) * .06)})`));
  }
}
function endScene(b) {
  if (vis($('end'), b >= 76.4)) { T($('ep'), `translateY(${mix(1130, 0, oE(pr(b, 76.6, 78.2)))}px)`); $('scr').style.strokeDashoffset = 1 - io(pr(b, 79.2, 81.2)); if (!vawe.layoutSeek) for (let i = 0; i < 46; i++) { const q = (b - 77.6 - hash(i, 21) * 4) / (3.4 + hash(i, 22) * 3); if (q <= 0 || q >= 1) continue; const px = hash(i, 23) * 1920 + Math.sin(q * 7 + i) * 70, py = -50 + q * 1200; const al = cl(Math.max(270 - px, px - 1650, 230 - py, py - 860) / 110); if (!al) continue; fx.save(); fx.globalAlpha = al; fx.translate(px, py); fx.rotate(q * 6 + i); fx.scale(1, .35 + .65 * Math.abs(Math.sin(q * 9 + i))); fx.fillStyle = ['#ff3f8e', '#ff8fc0', '#ffc2d8', '#ffffff'][i % 4]; fx.beginPath(); const z = 13 + hash(i, 24) * 17; fx.ellipse(0, 0, z, z * .56, 0, 0, TAU); fx.fill(); fx.restore(); }
    $('scr').style.transformOrigin = '960px 180px'; T($('scr'), `scale(${1 + (b > 81 ? pulse(b) * .035 : 0)})`); $('scr').style.opacity = b >= 79.6 ? 1 : 0; }
}
const SCENES = [eyeScene, handsScene, sorryScene, loadingScene, menuScene, fieldScene, fieldFront, tunnelScene, statueScene, titleScene, montageScene, typingScene, planetScene, messageScene, playScene, notebookScene, endScene];

function frame(t) {
  fitTitles();
  st.style.transform = `scale(${innerWidth / 1920})`; const b = t / B; if (!vawe.layoutSeek) fx.clearRect(0, 0, 1920, 1080);
  SCENES.forEach((scene) => scene(b));
  vis($('hud'), (b >= 12 && b < 15.6) || (b >= 28.4 && b < 31.4) || (b >= 60 && b < 64)); cursor(b); draw3D(b);
  $('flash').style.opacity = b >= 48 && b < 49 ? .85 * (1 - oE(pr(b, 48, 48.7))) : 0;
}
vawe.onFrame(frame);
