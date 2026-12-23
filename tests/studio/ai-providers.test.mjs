import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { detectProviders, saveSnapshot, restoreLatestSnapshot } from '../../studio/ai-providers.mjs';

function makeFakeBin(dir, name) {
  const file = path.join(dir, process.platform === 'win32' ? `${name}.CMD` : name);
  fs.writeFileSync(file, '#!/bin/sh\necho ok\n', { mode: 0o755 });
  return file;
}

test('detectProviders returns expected ordering, shape, and fallback active=claude when none installed', () => {
  const res = detectProviders({ PATH: '' });
  assert.equal(res.active, 'claude');
  assert.deepEqual(res.providers.map((p) => p.id), ['claude', 'codex', 'gemini', 'ollama']);
  for (const p of res.providers) {
    assert.equal(typeof p.id, 'string');
    assert.equal(typeof p.name, 'string');
    assert.equal(typeof p.subtitle, 'string');
    assert.equal(p.available, false);
    assert.equal(p.bin, null);
  }
});

test('detectProviders selects first available CLI in order claude -> codex -> gemini -> ollama', () => {
  const binDir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-bins-'));
  try {
    makeFakeBin(binDir, 'gemini');
    const onlyGemini = detectProviders({ PATH: binDir });
    assert.equal(onlyGemini.active, 'gemini');
    assert.equal(onlyGemini.providers.find((p) => p.id === 'gemini').available, true);
    assert.equal(onlyGemini.providers.find((p) => p.id === 'codex').available, false);

    makeFakeBin(binDir, 'codex');
    const codexAndGemini = detectProviders({ PATH: binDir });
    assert.equal(codexAndGemini.active, 'codex');
    assert.equal(codexAndGemini.providers.find((p) => p.id === 'codex').available, true);

    makeFakeBin(binDir, 'claude');
    const withClaude = detectProviders({ PATH: binDir });
    assert.equal(withClaude.active, 'claude');
    assert.ok(withClaude.providers.find((p) => p.id === 'claude').bin.includes('claude'));
  } finally {
    fs.rmSync(binDir, { recursive: true, force: true });
  }
});

test('saveSnapshot and restoreLatestSnapshot round-trip and cap stored snapshots at 10', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-snap-'));
  const page = path.join(dir, 'page.html');
  try {
    for (let i = 1; i <= 12; i++) {
      fs.writeFileSync(page, `<h1>version ${i}</h1>`);
      const snap = saveSnapshot(page);
      assert.ok(snap && snap.id.endsWith('.html'));
    }

    const snapDir = path.join(dir, '.vawe', 'snapshots');
    const stored = fs.readdirSync(snapDir).filter((f) => f.endsWith('.html'));
    assert.equal(stored.length, 10);

    fs.writeFileSync(page, '<h1>modified after snapshot</h1>');
    const r1 = restoreLatestSnapshot(page);
    assert.equal(r1.ok, true);
    assert.ok(r1.restored);
    assert.equal(fs.readFileSync(page, 'utf8'), '<h1>version 12</h1>');

    const r2 = restoreLatestSnapshot(page);
    assert.equal(r2.ok, true);
    assert.equal(fs.readFileSync(page, 'utf8'), '<h1>version 11</h1>');
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('restoreLatestSnapshot returns ok=false when no snapshots exist', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-snap-empty-'));
  const page = path.join(dir, 'page.html');
  fs.writeFileSync(page, '<h1>hello</h1>');
  try {
    const res = restoreLatestSnapshot(page);
    assert.equal(res.ok, false);
    assert.equal(res.restored, null);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
