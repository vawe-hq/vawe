#!/usr/bin/env node
// Writes tests/css/pages/<prop>--<kind>-<nn>-<slug>.html (one 320x180 vawe page per property and value)
// and tests/css/pages/index.json, from tests/css/props.json. Same input gives the same bytes.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', 'tests', 'css');
const pagesDir = path.join(root, 'pages');

const checkSvg = "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='40'><rect width='20' height='20' fill='#2b6cb0'/><rect x='20' y='20' width='20' height='20' fill='#d6336c'/></svg>";
const imgSvg = "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='50'><rect width='100' height='50' fill='#f59f00'/><circle cx='50' cy='25' r='20' fill='#d6336c'/></svg>";
const dataUri = (svg) => `data:image/svg+xml,${encodeURIComponent(svg)}`;
const tokens = { $CHECK: `url("${dataUri(checkSvg)}")`, $SVGIMG: `url("${dataUri(imgSvg)}")` };

const hostBox = '#host{position:absolute;left:20px;top:20px;width:280px;height:140px;background:#dde6ee;font-size:10px}';
const hostAbs = '#host{position:absolute;left:20px;top:20px;width:240px;height:120px;background:#dde6ee;font-size:10px}';
const flexKids = '#host i{display:block}#a{width:40px;height:30px;background:#d6336c}#b{width:60px;height:50px;background:#2b6cb0}#c{width:30px;height:20px;background:#2f9e44}';
const flexBody = '<div id="host"><div id="t"><i id="a"></i><i id="b"></i><i id="c"></i></div></div>';
const flexCss = `#host{position:absolute;left:20px;top:20px;font-size:10px}#t{display:flex;width:240px;height:120px;background:#dde6ee}${flexKids}`;
const gridCss = `#host{position:absolute;left:20px;top:20px;font-size:10px}#t{display:grid;grid-template-columns:70px 70px 70px;grid-template-rows:50px 50px;width:240px;height:120px;background:#dde6ee}${flexKids}`;
const textCss = "#host{position:absolute;left:20px;top:20px;width:280px;height:140px;background:#dde6ee;font-family:'Archivo',sans-serif;font-size:20px;font-weight:400;line-height:1.2;color:#222}#t{width:240px;margin-left:10px}";
const svgPath = '<path id="t" pathLength="1" d="M30 100 L120 20 L210 100"/>';
const svgCss = '#host{position:absolute;left:40px;top:20px;width:240px;height:120px;color:#2b6cb0;fill:none;stroke:#d6336c;stroke-width:14px}';

// kind: css (the base rules), body (the html), target (the selector the test rule hits)
const kinds = {
  box: { css: `${hostBox}#t{width:120px;height:70px;background:#d6336c}#n{width:40px;height:20px;background:#2b6cb0}#m{display:inline-block;width:30px;height:20px;background:#2f9e44}`, body: '<div id="host"><div id="t"></div><div id="n"></div><div id="m"></div></div>' },
  boxsmall: { css: `${hostBox}#t{width:60px;height:20px;background:#d6336c}#n{width:40px;height:20px;background:#2b6cb0}`, body: '<div id="host"><div id="t"></div><div id="n"></div></div>' },
  inlinebox: { css: `${hostBox}#t{display:inline-block;width:80px;height:50px;background:#d6336c}#n{display:inline-block;width:40px;height:20px;background:#2b6cb0}`, body: '<div id="host"><div id="t"></div><div id="n"></div></div>' },
  padbox: { css: `${hostBox}#t{width:120px;height:70px;padding:10px;border:5px solid #444;background:#d6336c}#n{width:40px;height:20px;background:#2b6cb0}`, body: '<div id="host"><div id="t"></div><div id="n"></div></div>' },
  abs: { css: `${hostAbs}#t{position:absolute;left:20px;top:20px;width:80px;height:50px;background:#d6336c}`, body: '<div id="host"><div id="t"></div></div>' },
  stack: { target: '#b', css: `${hostAbs}#host div{position:absolute;width:90px;height:70px}#a{left:20px;top:10px;background:#d6336c;z-index:1}#b{left:60px;top:30px;background:#2b6cb0}#c{left:100px;top:50px;background:#2f9e44;z-index:3}`, body: '<div id="host"><div id="a"></div><div id="b"></div><div id="c"></div></div>' },
  overflow: { css: `#host{position:absolute;left:30px;top:30px;width:100px;height:60px}#t{width:100px;height:60px;background:#cbd5e1;border:2px solid #444}#k{position:relative;left:30px;top:20px;width:160px;height:100px;background:#d6336c}`, body: '<div id="host"><div id="t"><div id="k"></div></div></div>' },
  isolation: { target: '#host', css: '#wrap{position:absolute;left:20px;top:20px;width:280px;height:140px;background:linear-gradient(90deg,#f59f00,#1971c2)}#host{position:absolute;left:40px;top:20px;width:160px;height:100px}#t{position:absolute;left:-20px;top:30px;width:200px;height:50px;background:#d6336c;mix-blend-mode:multiply}', body: '<div id="wrap"><div id="host"><div id="t"></div></div></div>' },
  blend: { css: '#host{position:absolute;left:20px;top:20px;width:280px;height:140px;background:linear-gradient(90deg,#f59f00,#1971c2)}#t{position:absolute;left:60px;top:20px;width:160px;height:100px;background:#d6336c}', body: '<div id="host"><div id="t"></div></div>' },
  bgimg: { css: `${hostBox}#t{width:200px;height:100px;margin:10px;background-color:#fff;background-image:$CHECK}`, body: '<div id="host"><div id="t"></div></div>' },
  maskbox: { css: `${hostBox}#t{width:200px;height:100px;margin:10px;background:#d6336c}`, body: '<div id="host"><div id="t"></div></div>' },
  img: { css: `${hostBox}#t{width:160px;height:90px;margin:10px;background:#cbd5e1}`, body: '<div id="host"><img id="t" src="$SVGIMG"></div>' },
  text: { css: textCss, body: '<div id="host"><div id="t">Hamburg  wave 0123 type and motion 1111</div></div>' },
  inline: { css: "#host{position:absolute;left:20px;top:30px;width:280px;height:100px;background:#dde6ee;font-family:'Archivo',sans-serif;font-size:22px;line-height:1.2;color:#222}#t{display:inline-block;width:24px;height:24px;background:#d6336c}", body: '<div id="host"><span>Wave</span><span id="t"></span><span>type</span></div>' },
  pseudo: { css: `${hostBox}#host{font-family:'Archivo',sans-serif;font-size:20px;color:#222}#t{width:120px;height:70px;background:#cbd5e1}#t::before{display:block;width:40px;height:30px;background:#2b6cb0;color:#fff}`, target: '#t::before', body: '<div id="host"><div id="t" data-x="Hi"></div></div>' },
  list: { target: '#host', css: "#host{position:absolute;left:40px;top:20px;margin:0;font-family:'Archivo',sans-serif;font-size:20px;color:#222}", body: '<ul id="host"><li>one</li><li>two</li><li>three</li></ul>' },
  flex: { css: flexCss, body: flexBody },
  flexitem: { target: '#b', css: flexCss, body: flexBody },
  grid: { css: gridCss, body: flexBody },
  griditem: { target: '#b', css: '#host{position:absolute;left:20px;top:20px;font-size:10px}#t{display:grid;grid-template-columns:100px 100px;grid-template-rows:50px 50px;width:200px;height:100px;background:#dde6ee}#host i{display:block}#a{background:#d6336c}#b{background:#2b6cb0}#c{background:#2f9e44}', body: flexBody },
  origin: { css: `${hostBox}#t{width:120px;height:70px;margin:30px;background:#d6336c;transform:rotate(25deg)}`, body: '<div id="host"><div id="t"></div></div>' },
  svg: { css: svgCss, body: `<svg id="host" viewBox="0 0 240 120">${svgPath}</svg>` },
  svgorigin: { css: `${svgCss}#t{transform:rotate(25deg)}`, body: `<svg id="host" viewBox="0 0 240 120">${svgPath}</svg>` },
};

const slug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 36).replace(/-+$/, '') || 'v';
const sub = (s) => Object.entries(tokens).reduce((a, [k, v]) => a.split(k).join(v), s);

function describe(v) {
  if (typeof v === 'string') return { label: v, test: (t, prop) => `${t}{${prop}:${v}}`, host: '' };
  const parts = [];
  if (v.host) parts.push(`(host) ${v.host}`);
  if (v.v !== undefined) parts.push(v.v);
  if (v.css) parts.push(v.css);
  const test = (t, prop) => (v.v !== undefined ? `${t}{${prop}:${v.v}}` : '') + (v.css ? `${t}{${v.css}}` : '');
  return { label: parts.join(' '), test, host: v.host ? `#host{${v.host}}` : '' };
}

function page(entry, kind, d) {
  const k = kinds[kind];
  if (!k) throw new Error(`unknown kind ${kind} for ${entry.prop}`);
  const target = k.target || '#t';
  const style = [
    '@font-face{font-family:"Archivo";src:url("../assets/Archivo.woff2") format("woff2");font-weight:100 900}',
    ':root{--vw:3.2px;--vh:1.8px;--u:1.8px;--c:#d6336c;--shadow:0 8px 16px rgba(0,0,0,0.3)}',
    'html,body{margin:0;width:320px;height:180px;background:#f4f1ea}',
    'section{position:absolute;left:0;top:0;width:320px;height:180px}',
    k.css,
    entry.base || '',
    d.host,
    d.test(target, entry.prop),
  ].filter(Boolean).join('\n');
  return `<!doctype html>
<html data-aspect="16:9">
<head>
<meta charset="utf-8">
<meta name="duration" content="1">
<meta name="aspect" content="16:9">
<style>
${sub(style)}
</style>
</head>
<body>
<section data-world="a">${sub(k.body)}</section>
</body>
</html>
`;
}

const spec = JSON.parse(fs.readFileSync(path.join(root, 'props.json'), 'utf8'));
fs.mkdirSync(pagesDir, { recursive: true });
for (const f of fs.readdirSync(pagesDir)) if (f.endsWith('.html')) fs.rmSync(path.join(pagesDir, f));

const index = [];
for (const entry of spec.props) {
  entry.values.forEach((value, i) => {
    const d = describe(value);
    const name = `${entry.prop}--${entry.kind}-${String(i + 1).padStart(2, '0')}-${slug(d.label)}`;
    fs.writeFileSync(path.join(pagesDir, `${name}.html`), page(entry, entry.kind, d));
    index.push({ name, prop: entry.prop, kind: entry.kind, value: d.label });
  });
}
fs.writeFileSync(path.join(pagesDir, 'index.json'), `${JSON.stringify(index, null, 1)}\n`);
console.log(`wrote ${index.length} pages for ${new Set(index.map((e) => e.prop)).size} properties`);
