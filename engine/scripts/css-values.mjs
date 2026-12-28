#!/usr/bin/env node
// Writes tests/css/values.json: valid values of every CSS property, made from the formal grammar, each with the computed text
// Chrome gives it. crates/ve-style/tests/css_values.rs asks the engine for the same.
// Writes crates/ve-style/src/typed/initial.tsv too: per property, its computed text undeclared (`currentcolor` for the text
// color) and the values that compute to the same.
// usage: node engine/scripts/css-values.mjs <node_modules with css-tree and mdn-data>
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const repo = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const [modules] = process.argv.slice(2);
if (!modules) {
  console.error('usage: node engine/scripts/css-values.mjs <node_modules with css-tree and mdn-data>');
  process.exit(2);
}
const need = createRequire(path.join(path.resolve(modules), 'x.js'));
const { definitionSyntax } = need('css-tree');
const properties = need('mdn-data/css/properties.json');
const syntaxes = need('mdn-data/css/syntaxes.json');

const MAX_DEPTH = 12;
const MAX_VALUES = 80;
const BASE = {
  length: ['10px', '2em', '0'], 'length-percentage': ['10px', '25%', 'calc(10% + 5px)'], percentage: ['25%'], number: ['1.5', '0'], integer: ['2'],
  color: ['red', '#11223344', 'rgb(10 20 30 / 0.5)', 'hsl(120 50% 50%)', 'oklch(0.6 0.1 200)', 'currentcolor', 'transparent'],
  angle: ['30deg', '0.25turn'], time: ['1s', '250ms'], string: ['"a"'], 'custom-ident': ['foo'], 'dashed-ident': ['--foo'], url: ['url("a.png")'],
  image: ['url("a.png")', 'linear-gradient(red, blue)', 'conic-gradient(from 10deg, red 0, blue 50%)'], resolution: ['2dppx'], flex: ['1fr'], ident: ['foo'],
  'alpha-value': ['0.5', '50%'], zero: ['0'], 'declaration-value': ['a'], frequency: ['1Hz'], ratio: ['16 / 9'],
};
const uniq = (list) => [...new Set(list)].slice(0, MAX_VALUES);
const cache = new Map();

/** The first sample of every part, then each other sample of one part at a time. */
function joined(parts, separator) {
  if (parts.some((p) => !p.length)) return [];
  const text = (words) => words.filter(Boolean).join(separator).replace(/ ?, ?/g, ', ').replace(/\( /g, '(').replace(/ \)/g, ')');
  const first = parts.map((p) => p[0]);
  return uniq([text(first), ...parts.flatMap((p, i) => p.slice(1).map((v) => text(first.with(i, v))))]);
}

function repeated(node, depth) {
  const values = samples(node.term, depth);
  const sep = node.comma ? ', ' : ' ';
  const least = Math.max(node.min, 1);
  const one = values.map((v) => Array(least).fill(v).join(sep));
  const more = values.length && (node.max === 0 || node.max > least) ? [[...Array(least).fill(values[0]), values.at(-1)].join(sep)] : [];
  return uniq([...(node.min === 0 ? [''] : []), ...one, ...more]);
}

function group(node, depth) {
  if (node.combinator === '|') return uniq(node.terms.flatMap((t) => samples(t, depth)));
  const parts = node.terms.map((t) => samples(t, depth));
  if (node.combinator !== '||') return joined(parts, ' ');
  return uniq([...parts.flat(), ...joined(parts, ' ')]);
}

function samples(node, depth) {
  if (depth > MAX_DEPTH) return [];
  switch (node.type) {
    case 'Group': return group(node, depth);
    case 'Multiplier': return repeated(node, depth);
    case 'Keyword': return [node.name];
    case 'Token': case 'String': return [node.value];
    case 'Comma': return [','];
    case 'Function': return [`${node.name}(`];
    case 'Property': return ofSyntax(`'${node.name}'`, properties[node.name]?.syntax, depth);
    case 'Type': return BASE[node.name] ?? ofSyntax(node.name, syntaxes[node.name.replace('()', '')]?.syntax ?? syntaxes[node.name]?.syntax, depth);
    default: return [];
  }
}

function ofSyntax(name, syntax, depth) {
  if (!syntax) return [];
  const key = `${name}@${depth}`;
  if (!cache.has(key)) {
    cache.set(key, []);
    cache.set(key, samples(definitionSyntax.parse(syntax), depth + 1));
  }
  return cache.get(key);
}

const wanted = Object.fromEntries(Object.entries(properties)
  .filter(([name, p]) => name !== '--*' && name !== 'all' && p.status !== 'obsolete')
  .map(([name, p]) => [name, ofSyntax(name, p.syntax, 0).filter((v) => v.trim())]));

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'css-values-'));
const [page, dump, out] = ['page.html', 'dump.js', 'out.json'].map((f) => path.join(tmp, f));
fs.writeFileSync(page, '<!doctype html><html><head><meta name="duration" content="1"></head><body><div style="display:none"><div id="t"></div></div><div id="shown"></div></body></html>');
fs.writeFileSync(dump, `() => {
  const wanted = ${JSON.stringify(wanted)};
  // Chrome answers "none" for the transform of an element that has no box.
  const target = (name) => document.getElementById(/^(transform|rotate|scale|translate|perspective)$/.test(name) ? 'shown' : 't');
  const out = {}, initial = {}, text = {};
  const colored = (name) => {
    const t = target(name);
    t.setAttribute('style', 'color:rgb(1, 2, 3)');
    const got = getComputedStyle(t).getPropertyValue(name);
    t.removeAttribute('style');
    return name === 'color' ? 'rgb(0, 0, 0)' : got.replaceAll('rgb(1, 2, 3)', 'currentcolor');
  };
  for (const [name, values] of Object.entries(wanted)) {
    const t = target(name);
    const undeclared = getComputedStyle(t).getPropertyValue(name);
    if (values.some((v) => CSS.supports(name, v))) text[name] = colored(name);
    for (const v of values) {
      if (!CSS.supports(name, v)) continue;
      t.setAttribute('style', name + ':' + v);
      (out[name] ??= {})[v] = getComputedStyle(t).getPropertyValue(name).replaceAll(location.href.replace(/[^/]*$/, ''), '');
      if (getComputedStyle(t).getPropertyValue(name) === undeclared) (initial[name] ??= []).push(v);
    }
    t.removeAttribute('style');
  }
  return { out, initial, text };
}`);
execFileSync('node', [path.join(path.dirname(fileURLToPath(import.meta.url)), 'chrome-boxes.mjs'), repo, page, '0', '1920x1080', out, dump], { stdio: 'inherit' });
const { out: answers, initial, text } = JSON.parse(fs.readFileSync(out, 'utf8'));
const rows = Object.keys(answers).sort().map((name) => `${JSON.stringify(name)}: ${JSON.stringify(answers[name])}`);
const file = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'tests', 'css', 'values.json');
fs.writeFileSync(file, `{\n${rows.join(',\n')}\n}\n`);
const table = path.join(path.dirname(file), '..', '..', 'crates/ve-style/src/typed/initial.tsv');
fs.writeFileSync(table, Object.keys(text).sort().map((name) => [name, text[name], ...(initial[name] ?? []).map((v) => v.toLowerCase())].join('\t') + '\n').join(''));
console.log(`${rows.length} properties, ${Object.values(answers).reduce((n, v) => n + Object.keys(v).length, 0)} values of ${Object.values(wanted).flat().length} made are valid in Chrome`);
