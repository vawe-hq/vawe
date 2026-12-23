// harness/media/pitch.mjs with a stub `claude` on PATH: the probe writes defaults.md, the picker writes pick.md, and a failed session stops the run loudly.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const SCRIPT = path.resolve('harness/media/pitch.mjs');
// The stub is an sh script named claude. Windows starts only claude.exe, so there these tests would run the person's real CLI.
const NEEDS_STUB = { skip: process.platform === 'win32' && 'needs an sh script as claude on PATH' };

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

test('--probe writes defaults.md from the blind runs', NEEDS_STUB, () => {
  const s = sandbox('concept: a card melts fees\ndevice: metaphor\nfirst frame: a glowing card\nhook: Zero fees');
  const r = run(s, '--probe', '3');
  assert.equal(r.status, 0, r.stderr);
  const md = fs.readFileSync(path.join(s.film, 'defaults.md'), 'utf8');
  assert.match(md, /device "metaphor".*3 of 3 blind runs/);
});

test('--probe stops and writes nothing when a session gives no concept', NEEDS_STUB, () => {
  const s = sandbox('Failed to authenticate');
  const r = run(s, '--probe', '2');
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /gave no "concept:" line/);
  assert.equal(fs.existsSync(path.join(s.film, 'defaults.md')), false);
});

test('--pick writes pick.md with the number and the reason', NEEDS_STUB, () => {
  const s = sandbox('PICK: 3\nbecause it is not a card');
  const r = run(s, '--pick');
  assert.equal(r.status, 0, r.stderr);
  assert.match(fs.readFileSync(path.join(s.film, 'pick.md'), 'utf8'), /PICK: 3\nbecause it is not a card/);
});

test('--pick refuses a number outside the concepts', NEEDS_STUB, () => {
  const s = sandbox('PICK: 9\nbecause x');
  const r = run(s, '--pick');
  assert.notEqual(r.status, 0);
  assert.equal(fs.existsSync(path.join(s.film, 'pick.md')), false);
});

// A stub claude that answers call N with replies/N.txt, so a multi-step run can be tested.
function sequenceSandbox(replies) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'pitch-seq-'));
  const bin = path.join(root, 'bin');
  fs.mkdirSync(bin);
  fs.mkdirSync(path.join(root, 'replies'));
  replies.forEach((r, i) => fs.writeFileSync(path.join(root, 'replies', `${i + 1}.txt`), r));
  fs.writeFileSync(path.join(root, 'count'), '0');
  fs.writeFileSync(path.join(bin, 'claude'), `#!/bin/sh
if [ "$1" = "--version" ]; then echo 1.0; exit 0; fi
cat >/dev/null
n=$(( $(cat "${root}/count") + 1 ))
echo $n > "${root}/count"
node -e 'const fs=require("fs");const t=fs.readFileSync(process.argv[1],"utf8");process.stdout.write(JSON.stringify({result:t,total_cost_usd:0}))' "${root}/replies/$n.txt"
`, { mode: 0o755 });
  return { root, env: { ...process.env, PATH: `${bin}:${process.env.PATH}` } };
}

test('--probe works before the film exists: --request and --out, no page', NEEDS_STUB, () => {
  const s = sandbox('concept: a card melts fees\ndevice: metaphor\nfirst frame: a glowing card\nhook: Zero fees');
  const out = path.join(s.root, 'films', 'fresh');
  const r = spawnSync(process.execPath, [SCRIPT, '--request', 'zero fees', '--out', out, '--probe', '2'], { encoding: 'utf8', env: s.env, cwd: s.root });
  assert.equal(r.status, 0, r.stderr);
  assert.match(fs.readFileSync(path.join(out, 'defaults.md'), 'utf8'), /2 of 2 blind runs/);
});

test('--auto runs probe, stand-in, offer, pick and card, then prints the new call with the card as details', NEEDS_STUB, () => {
  const probe = 'concept: a card melts fees\ndevice: metaphor\nfirst frame: a glowing card\nhook: Zero fees';
  const s = sequenceSandbox([
    probe, probe,
    'never: a glowing card\nmoment: the bill came back empty\nwrong: they think free means cheap\nmine: the receipt\nfilm: a short about a clock\nfeeling: relief',
    '1. metaphor: the receipt shrinks\n2. reversal: the bill pays you\n3. scale shift: one coin fills the frame\n4. collision: a till and a tide\n5. literalise: fees fall off the shelf',
    'PICK: 2\nbecause it is the opposite of the glowing card',
    'message: The bill pays you\nhook: why is the bill empty?\nturn: everyone expects a fee, until the bill pays you\npeak: the till rings backwards at 14 s',
  ]);
  const out = path.join(s.root, 'films', 'autofilm');
  const r = spawnSync(process.execPath, [SCRIPT, '--request', 'zero fees', '--out', out, '--auto', '--runs', '2'], { encoding: 'utf8', env: s.env, cwd: s.root });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /next: bin\/vawe new autofilm --request "zero fees" --defaults --detail message="The bill pays you" --detail hook="why is the bill empty\?"/);
  const file = fs.readFileSync(path.join(out, 'pitch-auto.md'), 'utf8');
  assert.match(file, /stand-in/);
  assert.match(file, /2: because it is the opposite/);
});

test('--auto stops with a clear line when the card has no message', NEEDS_STUB, () => {
  const probe = 'concept: c\ndevice: metaphor\nfirst frame: f\nhook: h';
  const s = sequenceSandbox([probe, probe, 'never: x\nmoment: y', '1. metaphor: a\n2. reversal: b\n3. collision: c', 'PICK: 1\nbecause z', 'hook: only a hook']);
  const r = spawnSync(process.execPath, [SCRIPT, '--request', 'zero fees', '--out', path.join(s.root, 'films', 'x'), '--auto', '--runs', '2'], { encoding: 'utf8', env: s.env, cwd: s.root });
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /no "message:" line/);
});

test('--auto asks the card session again when the message is over six words', NEEDS_STUB, () => {
  const probe = 'concept: c\ndevice: metaphor\nfirst frame: f\nhook: h';
  const s = sequenceSandbox([probe, probe, 'never: x\nmoment: y', '1. metaphor: a\n2. reversal: b\n3. collision: c', 'PICK: 1\nbecause z',
    'message: Only beans that are still alive bloom\nhook: h\nturn: t\npeak: p', 'message: Live beans bloom\nhook: h\nturn: t\npeak: p']);
  const r = spawnSync(process.execPath, [SCRIPT, '--request', 'zero fees', '--out', path.join(s.root, 'films', 'x'), '--auto', '--runs', '2'], { encoding: 'utf8', env: s.env, cwd: s.root });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /--detail message="Live beans bloom"/);
});
