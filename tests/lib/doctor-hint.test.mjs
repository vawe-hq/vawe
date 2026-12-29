import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { doctorHint, doctorHintFromFile } from '../../harness/lib/doctor-hint.mjs';

test('a failed doctor check that the error mentions names its fix', () => {
  assert.equal(doctorHint('ffmpeg exited 1', [{ tool: 'ffmpeg', ok: false, fix: 'brew install ffmpeg' }]), 'doctor found ffmpeg missing: brew install ffmpeg');
  assert.equal(doctorHint('ffmpeg exited 1', [{ tool: 'ffmpeg', ok: true, fix: null }]), null);
});

test('doctorHintFromFile reads .vawe/doctor.json, and says nothing when there is none', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'doctor-hint-'));
  assert.equal(doctorHintFromFile(root, 'ffmpeg exited 1'), null);
  fs.mkdirSync(path.join(root, '.vawe'));
  fs.writeFileSync(path.join(root, '.vawe/doctor.json'), JSON.stringify([{ tool: 'ffmpeg', ok: false, fix: 'brew install ffmpeg' }]));
  assert.equal(doctorHintFromFile(root, 'ffmpeg exited 1'), 'doctor found ffmpeg missing: brew install ffmpeg');
  assert.equal(doctorHintFromFile(root, 'TypeError: x is not a function'), null);
});
