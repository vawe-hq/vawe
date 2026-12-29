import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { isBuiltin } from 'node:module';
import { parse } from 'acorn';
import { ENGINE } from '../../harness/lib/workspace.mjs';

const pkg = JSON.parse(fs.readFileSync(path.join(ENGINE, 'package.json'), 'utf8'));

test('the package can be published: not private, node 22, a bin that exists', () => {
  assert.notEqual(pkg.private, true);
  assert.equal(pkg.engines.node, '>=22');
  assert.ok(fs.existsSync(path.join(ENGINE, pkg.bin.vawe)));
});

test('no browser: neither the packages nor the code name a browser driver', () => {
  const lock = JSON.parse(fs.readFileSync(path.join(ENGINE, 'package-lock.json'), 'utf8'));
  const DRIVER = /(^|\/)(puppeteer(-core)?|playwright(-core)?|chrome-launcher|chromium-bidi|selenium-webdriver)$|^@puppeteer\//;
  assert.deepEqual(Object.keys(lock.packages).filter((name) => DRIVER.test(name.replace(/^.*node_modules\//, ''))), []);
  const code = spawnSync('git', ['grep', '-lE', "(from |import\\(|require\\()['\"](puppeteer|playwright|@puppeteer/|chrome-launcher)", '--', 'bin', 'core', 'harness', 'studio', 'scripts', 'generators', 'engine', 'tests'], { cwd: ENGINE, encoding: 'utf8' });
  assert.deepEqual(code.stdout.split('\n').filter(Boolean), []);
});

test('the files list ships the engine and keeps font binaries and captured brand assets out', () => {
  for (const dir of ['bin/vawe', 'core', 'harness', 'studio', 'prompts', 'taste', 'skills', 'guides']) assert.ok(pkg.files.includes(dir), `${dir} missing from files`);
  assert.ok(pkg.files.includes('!assets/fonts/**/*.woff2'));
  assert.ok(!pkg.files.some((f) => f === 'assets' || f.startsWith('assets/brands')));
  for (const entry of pkg.files.filter((f) => !f.startsWith('!') && !f.includes('*'))) assert.ok(fs.existsSync(path.join(ENGINE, entry)), `${entry} is in files but not in the repo`);
});

test('what the verbs and Studio import on load is a dependency an install gets', () => {
  const missing = [];
  for (const dir of ['core', 'harness', 'studio']) {
    for (const file of fs.readdirSync(path.join(ENGINE, dir), { recursive: true }).filter((f) => f.endsWith('.mjs'))) {
      const { body } = parse(fs.readFileSync(path.join(ENGINE, dir, file), 'utf8'), { ecmaVersion: 'latest', sourceType: 'module', allowHashBang: true });
      const packages = body.flatMap((n) => n.source?.value ?? []).filter((id) => !/^[./]/.test(id) && !isBuiltin(id));
      for (const id of packages) {
        const name = id.split('/').slice(0, id.startsWith('@') ? 2 : 1).join('/');
        if (!pkg.dependencies[name]) missing.push(`${dir}/${file}: ${name}`);
      }
    }
  }
  assert.deepEqual(missing, []);
});
