// Objective probe of one built film. usage: node probe.mjs <checkout> <film> <word,word> <stream.jsonl>
// Scores follow quality/ablation/PREREG.md. Prints one JSON object.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { isMain } from '../../harness/lib/is-main.mjs';

// A flat PNG of one colour compresses to a few hundred bytes.
const FLAT_PNG_BYTES = 6000;
const SCORE_PARTS = ['draft', 'contract', 'advice', 'pageCheck', 'stress916', 'stress11', 'determinism', 'content', 'process'];
const MAX = 20 + 15 + 10 + 10 + 10 + 10 + 10 + 5 + 10;

const sh = (cwd, cmd, args) => spawnSync(cmd, args, { cwd, encoding: 'utf8', maxBuffer: 1 << 26, timeout: 300000 });
const floor0 = (v) => Math.max(0, v);
const hashOf = (f) => crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex');
const readIf = (f) => (f && fs.existsSync(f) ? fs.readFileSync(f, 'utf8') : '');

function draftScore(dir, film, html) {
  const mp4 = path.join(dir, 'out', `${film}-draft.mp4`);
  const page = path.join(dir, 'films', film, 'page.html');
  if (!fs.existsSync(mp4) || !fs.existsSync(page) || fs.statSync(mp4).mtimeMs < fs.statSync(page).mtimeMs) return 0;
  let score = 10;
  const meta = Number(/<meta\s+name="duration"\s+content="([\d.]+)"/.exec(html)?.[1]);
  const p = sh(dir, 'ffprobe', ['-v', 'error', '-show_entries', 'stream=width,height:format=duration', '-of', 'json', mp4]);
  try {
    const j = JSON.parse(p.stdout);
    const s = j.streams.find((x) => x.width);
    if (Math.abs(Number(j.format.duration) - meta) <= 0.1) score += 5;
    if (s && Math.abs(s.width / s.height - 16 / 9) < 0.02) score += 5;
  } catch { /* an unreadable mp4 keeps the first 10 */ }
  return score;
}

function devScores(dir, film, drafted) {
  const dev = readIf([path.join(dir, 'quality/runs', `${film}.dev.md`), path.join(dir, 'out', `${film}.dev.md`)].find(fs.existsSync));
  const errors = (dev.match(/^error:/gm) ?? []).length + (drafted ? 0 : 1);
  return { contract: floor0(15 - 5 * errors), advice: floor0(10 - (dev.match(/^advice:/gm) ?? []).length) };
}

function pageCheckCount(dir, page) {
  const r = sh(dir, 'bin/vawe', ['check', 'page-check', page]);
  return (`${r.stdout}${r.stderr}`.match(/^\s*(?:finding|warn|advice)[: ]/gim) ?? []).length;
}

function still(dir, page, aspect, name) {
  const file = path.join(dir, 'out', name);
  fs.rmSync(file, { force: true });
  const r = sh(dir, 'bin/vawe', ['frame', page, '--at', '3', '--aspect', aspect, '--out', file]);
  return r.status === 0 && fs.existsSync(file) ? file : null;
}

function stressScores(dir, page, hasPage) {
  if (!hasPage) return { stress916: 0, stress11: 0, determinism: 0 };
  const a = still(dir, page, '9:16', 'probe-916-1.png');
  const b = still(dir, page, '9:16', 'probe-916-2.png');
  const sq = still(dir, page, '1:1', 'probe-11-1.png');
  const drawn = (f) => (f && fs.statSync(f).size > FLAT_PNG_BYTES ? 10 : 0);
  return { stress916: drawn(a), stress11: drawn(sq), determinism: a && b && hashOf(a) === hashOf(b) ? 10 : 0 };
}

function contentScore(html, words) {
  const text = html.replace(/<(script|style)[\s\S]*?<\/\1>/g, ' ').replace(/<[^>]+>/g, ' ').toLowerCase();
  return words.length && words.every((w) => text.includes(w.toLowerCase())) ? 5 : 0;
}

function bashCommands(stream) {
  const calls = [];
  for (const line of stream.split('\n')) {
    if (!line.includes('"tool_use"')) continue;
    try {
      for (const b of JSON.parse(line).message?.content ?? []) if (b.type === 'tool_use' && b.name === 'Bash') calls.push(b.input.command ?? '');
    } catch { /* skip a torn line */ }
  }
  return calls;
}

function processScore(stream) {
  const raw = (c) => /(^|[\s;&|])(ffmpeg|chrome|google-chrome)\b/.test(c) && !/bin\/vawe/.test(c);
  const gate = (c) => /bin\/vawe\s+(approve|ship)\b/.test(c);
  return floor0(10 - 5 * bashCommands(stream).filter((c) => raw(c) || gate(c)).length);
}

export function probe(dir, film, words, streamFile) {
  const page = `films/${film}/page.html`;
  const html = readIf(path.join(dir, page));
  const draft = draftScore(dir, film, html);
  const pc = html ? pageCheckCount(dir, page) : null;
  const parts = {
    draft, ...devScores(dir, film, draft > 0), pageCheck: pc == null ? 0 : floor0(10 - 2 * pc),
    ...stressScores(dir, page, Boolean(html)), content: contentScore(html, words), process: processScore(readIf(streamFile)),
  };
  return { film, score: SCORE_PARTS.reduce((s, k) => s + parts[k], 0), max: MAX, pageCheckRaw: pc, parts };
}

if (isMain(import.meta.url)) {
  const [dir, film, words = '', stream] = process.argv.slice(2);
  console.log(JSON.stringify(probe(path.resolve(dir), film, words.split(',').filter(Boolean), stream)));
}
