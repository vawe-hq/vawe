import test from 'node:test';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { checkSum, engineArchive, installEngine } from '../../harness/lib/engine-install.mjs';

const VERSION = '9.8.7';
const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-engine-'));

function engineTgz(says) {
  const dir = tmp();
  fs.mkdirSync(path.join(dir, 'package', 'bin'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'package', 'bin', 'vawe-engine'), `#!/bin/sh\necho ${says}\n`);
  assert.equal(spawnSync('tar', ['-czf', 'e.tgz', 'package'], { cwd: dir }).status, 0);
  return fs.readFileSync(path.join(dir, 'e.tgz'));
}

/** Runs `fn({ releases, asked })` against a release host that answers `files` (path to bytes) and 404 for the rest. */
async function withReleases(files, fn) {
  const asked = [];
  const server = http.createServer((req, res) => {
    asked.push(req.url);
    const body = files[req.url];
    res.writeHead(body ? 200 : 404);
    res.end(body);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  try { return await fn({ releases: `http://127.0.0.1:${server.address().port}`, asked }); } finally { server.closeAllConnections(); server.close(); }
}

const url = `/v${VERSION}/${engineArchive(VERSION, { musl: false })}`;
const sumOf = (bytes) => `${crypto.createHash('sha256').update(bytes).digest('hex')}  engine.tgz\n`;

test('engineArchive names the file of each supported computer, and the fix for the others', () => {
  assert.equal(engineArchive('2.1.0', { platform: 'darwin', arch: 'arm64', musl: false }), 'vawe-engine-darwin-arm64-2.1.0.tgz');
  assert.equal(engineArchive('2.1.0', { platform: 'linux', arch: 'x64', musl: false }), 'vawe-engine-linux-x64-2.1.0.tgz');
  assert.throws(() => engineArchive('2.1.0', { platform: 'win32', arch: 'x64', musl: false }), /win32-x64\nfix: run vawe in WSL 2 or in Docker/);
  assert.throws(() => engineArchive('2.1.0', { platform: 'linux', arch: 'x64', musl: true }), /linux-x64 with musl\nfix: build it in a checkout/);
});

test('installEngine downloads once, and the engine it leaves runs', async () => {
  const archive = engineTgz('hello');
  await withReleases({ [url]: archive, [`${url}.sha256`]: sumOf(archive) }, async ({ releases, asked }) => {
    const bin = path.join(tmp(), VERSION, 'bin', 'vawe-engine');
    assert.equal(await installEngine({ version: VERSION, bin, releases }), bin);
    assert.equal(spawnSync(bin, { encoding: 'utf8' }).stdout, 'hello\n');
    await installEngine({ version: VERSION, bin, releases });
    assert.equal(asked.length, 2);
    assert.deepEqual(fs.readdirSync(path.dirname(path.dirname(path.dirname(bin)))), [VERSION]);
  });
});

test('two installs at the same time both succeed and leave one engine', async () => {
  const archive = engineTgz('hello');
  await withReleases({ [url]: archive, [`${url}.sha256`]: sumOf(archive) }, async ({ releases }) => {
    const cache = tmp();
    const bin = path.join(cache, VERSION, 'bin', 'vawe-engine');
    await Promise.all([1, 2].map(() => installEngine({ version: VERSION, bin, releases })));
    assert.deepEqual(fs.readdirSync(cache), [VERSION]);
  });
});

test('a damaged download or a missing release leaves nothing behind and names the fix', async () => {
  const archive = engineTgz('hello');
  await withReleases({ [url]: archive, [`${url}.sha256`]: sumOf(Buffer.from('other')) }, async ({ releases }) => {
    const cache = tmp();
    const bin = path.join(cache, VERSION, 'bin', 'vawe-engine');
    await assert.rejects(installEngine({ version: VERSION, bin, releases }), /is damaged: its SHA-256 is [\s\S]*\nfix: /);
    await assert.rejects(installEngine({ version: '0.0.0', bin, releases }), /answered 404[\s\S]*\nfix: /);
    assert.deepEqual(fs.readdirSync(cache), []);
  });
});

test('checkSum reads the text that shasum prints', () => {
  const bytes = Buffer.from('abc');
  checkSum(bytes, sumOf(bytes), 'x.tgz');
  assert.throws(() => checkSum(bytes, sumOf(Buffer.from('abd')), 'x.tgz'), /x\.tgz is damaged/);
});
