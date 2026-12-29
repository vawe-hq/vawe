// The range the pre-push hook hands to push-guard, for a branch git knows and for a new branch or tag.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const HOOK = path.resolve('.githooks/pre-push');
const NEW = '0'.repeat(40);

function repo() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pre-push-'));
  const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', ...args], { cwd: dir, encoding: 'utf8' }).trim();
  fs.mkdirSync(path.join(dir, 'harness/dev'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'harness/dev/push-guard.mjs'), 'console.log(process.argv[2]);');
  for (const f of ['pre-push', 'ci-status']) fs.writeFileSync(path.join(dir, `harness/dev/${f}.mjs`), '');
  git('init', '-q');
  const commit = (text) => { git('commit', '-q', '--allow-empty', '-m', text); return git('rev-parse', 'HEAD'); };
  const shas = [commit('published'), commit('new')];
  const pushed = (remoteSha) => execFileSync('sh', [HOOK, 'origin', 'url'], { cwd: dir, encoding: 'utf8', input: `refs/x ${shas[1]} refs/x ${remoteSha}\n` }).trim();
  return { dir, git, shas, pushed };
}

test('the guard reads only the commits a push adds, and the whole history when main of the remote is unknown', () => {
  const { dir, git, shas: [published, added], pushed } = repo();
  try {
    assert.equal(pushed(published), `${published}..${added}`);
    assert.equal(pushed(NEW), added);
    git('update-ref', 'refs/remotes/origin/main', published);
    assert.equal(pushed(NEW), `${published}..${added}`);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});
