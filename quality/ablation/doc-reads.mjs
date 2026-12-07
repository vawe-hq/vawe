// Counts how often a session opened each tracked doc: Read calls, shell reads of a doc path, and Skill calls.
// usage: node doc-reads.mjs <repo root> <transcripts dir...>
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const [root, ...dirs] = process.argv.slice(2);
const docs = execFileSync('git', ['ls-files', '*.md', '*.mdc'], { cwd: root, encoding: 'utf8' }).trim().split('\n').filter((f) => !/^(site|films|templates)\//.test(f));
const counts = new Map(docs.map((d) => [d, { read: 0, shell: 0, sessions: new Set() }]));
const skills = new Map();

function rel(p) {
  const m = /\.claude\/worktrees\/[^/]+\/(.*)$/.exec(p);
  if (m) return m[1];
  return p.startsWith(root) ? path.relative(root, p) : p.replace(/^.*\/shortwave\//, '');
}

function countUse(block, file) {
  if (block.name === 'Read') {
    const k = counts.get(rel(block.input.file_path ?? ''));
    if (k) { k.read++; k.sessions.add(file); }
  } else if (block.name === 'Bash') {
    const cmd = block.input.command ?? '';
    if (!/\b(cat|head|tail|sed|less|rg|grep)\b/.test(cmd)) return;
    for (const d of docs.filter((x) => cmd.includes(x))) { const k = counts.get(d); k.shell++; k.sessions.add(file); }
  } else if (block.name === 'Skill') skills.set(block.input.skill, (skills.get(block.input.skill) ?? 0) + 1);
}

function scan(file) {
  for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
    if (!line.includes('"tool_use"')) continue;
    let o;
    try { o = JSON.parse(line); } catch { continue; }
    const content = Array.isArray(o.message?.content) ? o.message.content : [];
    for (const b of content.filter((x) => x.type === 'tool_use')) countUse(b, file);
  }
}

function walk(d) {
  for (const e of fs.readdirSync(d, { withFileTypes: true })) {
    const f = path.join(d, e.name);
    if (e.isDirectory()) walk(f);
    else if (e.name.endsWith('.jsonl')) scan(f);
  }
}

for (const d of dirs.filter((x) => fs.existsSync(x))) walk(d);
const rows = [...counts].map(([doc, k]) => ({ doc, read: k.read, shell: k.shell, sessions: k.sessions.size }));
console.log(JSON.stringify({ skills: Object.fromEntries(skills), docs: rows }, null, 1));
