import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { checkInstall, installBanner, pluginInstalled } from '../../harness/lib/install-check.mjs';

function mkEnv({ doctor = null, pluginInSettings = false, engineFiles = true } = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-inst-'));
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-home-'));
  if (engineFiles) {
    fs.writeFileSync(path.join(root, 'AGENTS.md'), '# agents\n');
    fs.mkdirSync(path.join(root, 'taste', 'build'), { recursive: true });
    fs.writeFileSync(path.join(root, 'taste', 'build', 'steps.json'), '{}');
    fs.mkdirSync(path.join(root, 'bin'), { recursive: true });
    fs.writeFileSync(path.join(root, 'bin', 'vawe'), '');
  }
  if (doctor) {
    fs.mkdirSync(path.join(root, '.vawe'), { recursive: true });
    fs.writeFileSync(path.join(root, '.vawe', 'doctor.json'), JSON.stringify(doctor));
  }
  if (pluginInSettings) {
    fs.mkdirSync(path.join(home, '.claude'), { recursive: true });
    fs.writeFileSync(path.join(home, '.claude', 'settings.json'), JSON.stringify({ enabledPlugins: { 'vawe-agent@vawe-skills': true } }));
  }
  return { root, home };
}

const OK_DOCTOR = [
  { tool: 'node', required: true, ok: true, version: 'v22.0.0', fix: null },
  { tool: 'ffmpeg', required: true, ok: true, version: '7.0', fix: null },
  { tool: 'chrome', required: true, ok: true, version: '130', fix: null },
];

test('checkInstall passes when doctor is fresh, engine files exist, and vawe-agent plugin is active', () => {
  const { root, home } = mkEnv({ doctor: OK_DOCTOR, pluginInSettings: true });
  const st = checkInstall({ root, engine: root, home, env: {} });
  assert.equal(st.ok, true, st.fixes.join('; '));
  assert.equal(st.pluginActive, true);
  assert.equal(st.hooksOk, true);
  assert.equal(installBanner(st), null);
});

test('checkInstall detects missing required tools, stale doctor, and missing plugin/hooks', () => {
  const { root, home } = mkEnv({ doctor: [...OK_DOCTOR.slice(0, 2), { tool: 'chrome', required: true, ok: false, fix: 'npx puppeteer browsers install chrome' }] });
  const st = checkInstall({ root, engine: root, home, env: {} });
  assert.equal(st.ok, false);
  assert.equal(st.toolsOk, false);
  assert.equal(st.hooksOk, false);
  assert.equal(st.missingTools[0].tool, 'chrome');
  const banner = installBanner(st);
  assert.match(banner, /npx puppeteer browsers install chrome/);
  assert.match(banner, /claude plugin install vawe-agent@vawe-skills/);
});

test('pluginInstalled rejects non-vawe CLAUDE_PLUGIN_ROOT and explicit disabled setting', () => {
  const { root, home } = mkEnv();
  assert.equal(pluginInstalled({ root, home, env: {} }), false);
  assert.equal(pluginInstalled({ root, home, env: { CLAUDE_PLUGIN_ROOT: '/tmp/other-plugin' } }), false);
  assert.equal(pluginInstalled({ root, home, env: { CLAUDE_PLUGIN_ROOT: '/tmp/vawe-agent' } }), true);
  fs.mkdirSync(path.join(home, '.claude', 'plugins'), { recursive: true });
  fs.writeFileSync(path.join(home, '.claude', 'plugins', 'installed_plugins.json'), JSON.stringify({ plugins: { 'vawe-agent@vawe-skills': [{ version: '2.0.0' }] } }));
  assert.equal(pluginInstalled({ root, home, env: {} }), true);
  fs.mkdirSync(path.join(home, '.claude'), { recursive: true });
  fs.writeFileSync(path.join(home, '.claude', 'settings.json'), JSON.stringify({ enabledPlugins: { 'vawe-agent@vawe-skills': false } }));
  assert.equal(pluginInstalled({ root, home, env: {} }), false);
});
