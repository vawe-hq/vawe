// Builds the ablation checkouts. usage: node build-conditions.mjs <repo root> <out dir>
// One base commit holds the working tree. Each condition is a worktree of it with only text files removed.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const [root, outDir] = process.argv.slice(2).map((p) => path.resolve(p));
const run = (cwd, env, ...a) => execFileSync('git', a, { cwd, env: { ...process.env, ...env }, encoding: 'utf8' }).trim();
const rootText = fs.readFileSync(path.join(root, 'quality/ablation/minimal-root.md'), 'utf8');

const KEEP_B = ['skills/vawe-page', 'guides/ROUTING.md'];
const KEEP_C = ['guides/ROUTING.md'];
const CUT_C = ['skills', 'guides', 'agents', 'harness/README.md', 'taste/craft', 'taste/rules', 'taste/README.md', 'core/motion/README.md'];
const CUT_B = CUT_C.filter((p) => !['taste/craft', 'taste/rules', 'taste/README.md', 'core/motion/README.md'].includes(p));

function baseCommit() {
  const tmp = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'ablation-index-')), 'index');
  const env = { GIT_INDEX_FILE: tmp };
  run(root, env, 'read-tree', 'HEAD');
  run(root, env, 'add', '-A', '--', '.', ':!films', ':!quality/ablation');
  return run(root, env, 'commit-tree', run(root, env, 'write-tree'), '-p', 'HEAD', '-m', 'ablation base');
}

function remove(dir, paths, keep = []) {
  for (const p of paths) {
    const target = path.join(dir, p);
    if (!fs.existsSync(target)) continue;
    if (!fs.statSync(target).isDirectory()) { fs.rmSync(target); continue; }
    for (const e of fs.readdirSync(target)) if (!keep.includes(`${p}/${e}`)) fs.rmSync(path.join(target, e), { recursive: true });
  }
}

function build(id, sha) {
  const dir = path.join(outDir, id);
  fs.rmSync(dir, { recursive: true, force: true });
  run(root, {}, 'worktree', 'add', '--detach', dir, sha);
  if (id !== 'A') {
    fs.writeFileSync(path.join(dir, 'AGENTS.md'), rootText);
    if (id === 'B') remove(dir, CUT_B, KEEP_B);
    else remove(dir, CUT_C, KEEP_C);
  }
  fs.rmSync(path.join(dir, 'node_modules'), { recursive: true, force: true });
  fs.symlinkSync(path.join(root, 'node_modules'), path.join(dir, 'node_modules'));
  run(dir, { GIT_AUTHOR_NAME: 'ablation', GIT_AUTHOR_EMAIL: 'a@b.c', GIT_COMMITTER_NAME: 'ablation', GIT_COMMITTER_EMAIL: 'a@b.c' }, 'add', '-A', '--', '.');
  run(dir, { GIT_AUTHOR_NAME: 'ablation', GIT_AUTHOR_EMAIL: 'a@b.c', GIT_COMMITTER_NAME: 'ablation', GIT_COMMITTER_EMAIL: 'a@b.c' }, 'commit', '--allow-empty', '-qm', 'condition');
  return { id, dir, commit: run(dir, {}, 'rev-parse', 'HEAD') };
}

fs.mkdirSync(outDir, { recursive: true });
const sha = baseCommit();
const made = ['A', 'B', 'C'].map((id) => build(id, sha));
for (const m of made) {
  const diff = run(m.dir, {}, 'diff', '--name-status', sha, m.commit).split('\n').filter(Boolean);
  const nonText = diff.filter((l) => !/\.(md|mdc)$|\/SKILL\.md$/.test(l.split('\t')[1] ?? ''));
  console.log(m.id, m.dir, `changed ${diff.length}`, nonText.length ? `NON-TEXT: ${nonText.join(' | ')}` : 'text only');
}
fs.writeFileSync(path.join(outDir, 'conditions.json'), JSON.stringify(made, null, 1));
