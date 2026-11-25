// harness/media/pitch.mjs with a stub `claude` on PATH: the probe writes defaults.md, the picker writes pick.md, and a failed session stops the run loudly.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const SCRIPT = path.resolve('harness/media/pitch.mjs');

function sandbox(reply) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'pitch-script-'));
  const bin = path.join(root, 'bin');
  fs.mkdirSync(bin);
  fs.writeFileSync(path.join(bin, 'claude'), `#!/bin/sh\nif [ "$1" = "--version" ]; then echo 1.0; exit 0; fi\ncat >/dev/null\nprintf '%s' '${JSON.stringify({ result: reply, total_cost_usd: 0 })}'\n`, { mode: 0o755 });
  const film = path.join(root, 'films', 'demo');
  fs.mkdirSync(film, { recursive: true });
  const ideas = (n) => Array.from({ length: n }, (_, i) => `metaphor: idea ${i + 1}, 0.${i + 1}`);
  fs.writeFileSync(path.join(film, 'brief.md'), `# demo: brief\n\n## Inputs\n\n- request: zero fees\n\n## Ideas\n\n| at | meaning | idea 1 | idea 2 | idea 3 | idea 4 | chosen | why |\n|---|---|---|---|---|---|---|---|\n| film | zero fees | ${ideas(4).join(' | ')} | 1 | because |\n`);
  fs.writeFileSync(path.join(film, 'page.html'), '<html></html>');
  return { root, film, page: path.join(film, 'page.html'), env: { ...process.env, PATH: `${bin}:${process.env.PATH}` } };
}
const run = (s, ...args) => spawnSync(process.execPath, [SCRIPT, s.page, ...args], { encoding: 'utf8', env: s.env, cwd: s.root });

test('--probe writes defaults.md from the blind runs', () => {
  const s = sandbox('concept: a card melts fees\ndevice: metaphor\nfirst frame: a glowing card\nhook: Zero fees');
  const r = run(s, '--probe', '3');
  assert.equal(r.status, 0, r.stderr);
  const md = fs.readFileSync(path.join(s.film, 'defaults.md'), 'utf8');
  assert.match(md, /device "metaphor".*3 of 3 blind runs/);
});

test('--probe stops and writes nothing when a session gives no concept', () => {
  const s = sandbox('Failed to authenticate');
  const r = run(s, '--probe', '2');
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /gave no "concept:" line/);
  assert.equal(fs.existsSync(path.join(s.film, 'defaults.md')), false);
});

test('--pick writes pick.md with the number and the reason', () => {
  const s = sandbox('PICK: 3\nbecause it is not a card');
  const r = run(s, '--pick');
  assert.equal(r.status, 0, r.stderr);
  assert.match(fs.readFileSync(path.join(s.film, 'pick.md'), 'utf8'), /PICK: 3\nbecause it is not a card/);
});

test('--pick refuses a number outside the concepts', () => {
  const s = sandbox('PICK: 9\nbecause x');
  const r = run(s, '--pick');
  assert.notEqual(r.status, 0);
  assert.equal(fs.existsSync(path.join(s.film, 'pick.md')), false);
});
