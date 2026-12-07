// For each doc: opened in a transcript, named by code (delivered by a tool), named by an entry doc (pointer), or none.
import fs from 'node:fs';
import { execFileSync } from 'node:child_process';

const [root, readsFile] = process.argv.slice(2);
const git = (...a) => execFileSync('git', a, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }).trim().split('\n').filter(Boolean);
const all = git('ls-files');
const docs = all.filter((f) => /\.(md|mdc)$/.test(f) && !/^(site|films|templates)\//.test(f));
const code = all.filter((f) => /\.(mjs|js|sh|json|html)$/.test(f) && !/^(site|films|templates)\//.test(f) && !/\.test\./.test(f) && !f.startsWith('tests/'));
const tests = all.filter((f) => f.startsWith('tests/') && /\.(mjs|js)$/.test(f));
const read = (f) => { try { return fs.readFileSync(`${root}/${f}`, 'utf8'); } catch { return ''; } };
const codeText = code.map(read).join('\n');
const testText = tests.map(read).join('\n');
const entry = ['AGENTS.md', 'agents/vawe.md', ...all.filter((f) => /^skills\/.*\.md$/.test(f))];
const entryText = entry.map(read).join('\n');
const reads = JSON.parse(fs.readFileSync(readsFile, 'utf8')).docs;
const opened = new Map(reads.map((r) => [r.doc, r.read + r.shell]));
const rows = docs.map((d) => {
  const base = d.split('/').pop();
  const dir = d.replace(/\/[^/]+$/, '/');
  return {
    doc: d, bytes: fs.statSync(`${root}/${d}`).size, opened: opened.get(d) ?? 0,
    byCode: codeText.includes(d) || (/^(prompts|taste|guides|skills|resources)\//.test(d) && codeText.includes(base) && base !== 'README.md' && base !== 'SKILL.md'),
    byTests: testText.includes(d) || testText.includes(base) && base !== 'README.md' && base !== 'SKILL.md',
    byEntry: entryText.includes(d) || (entryText.includes(base) && base !== 'README.md' && base !== 'SKILL.md'),
    dirByCode: codeText.includes(dir),
  };
});
console.log(JSON.stringify(rows));
