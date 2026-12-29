// Fast installation health check for vawe: runtime tools, engine files, and Claude Code plugin/hooks.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { freshChecks } from './tool-probe.mjs';
import { effectiveMissingHooks, pluginInstalled, PLUGIN_INSTALL } from './hook-check.mjs';

const ENGINE_FILES = ['AGENTS.md', 'taste/build/steps.json', 'bin/vawe'];
const MIN_NODE = 22;

function nodeStatus(version = process.versions.node) {
  const major = Number(String(version).split('.')[0]);
  return major >= MIN_NODE ? null : { tool: 'node', fix: `upgrade Node.js to 22 or newer (found v${version})` };
}

function missingEngineFiles(engine) {
  return ENGINE_FILES.filter((rel) => !fs.existsSync(path.join(engine, rel)));
}

/** Fast install check reading cached .vawe/doctor.json and Claude plugin/hook configuration. */
export function checkInstall({ root = process.cwd(), engine = root, home = os.homedir(), env = process.env, now = Date.now() } = {}) {
  const checks = freshChecks(engine, now);
  const doctorStale = checks === null;
  const badNode = nodeStatus();
  const missingTools = [
    ...(badNode ? [badNode] : []),
    ...(checks ? checks.filter((c) => c.required && !c.ok).map((c) => ({ tool: c.tool, fix: c.fix })) : []),
  ];
  const missingFiles = missingEngineFiles(engine);
  const pluginActive = pluginInstalled({ root, home, env });
  const unhooked = effectiveMissingHooks(root, { home, pluginActive });
  const toolsOk = missingTools.length === 0 && missingFiles.length === 0;
  const hooksOk = pluginActive || unhooked.length === 0;
  const fixes = [];
  for (const t of missingTools) fixes.push(`${t.tool}: ${t.fix}`);
  if (doctorStale) fixes.push('run `bin/vawe-dev doctor` (or `npm install`) to check ffmpeg, the engine and fonts');
  if (missingFiles.length) fixes.push(`missing engine files (${missingFiles.join(', ')}): run inside a vawe checkout or reinstall @vawe/cli`);
  if (!hooksOk) fixes.push(`install the vawe Claude plugin so lifecycle and craft hooks load automatically: ${PLUGIN_INSTALL}`);
  const ok = toolsOk && hooksOk && !doctorStale;
  const summary = ok
    ? `vawe install ok (${pluginActive ? 'vawe-agent plugin active' : 'live hooks registered'})`
    : `vawe setup incomplete (${fixes.length} item${fixes.length === 1 ? '' : 's'} to fix)`;
  return { ok, toolsOk, hooksOk, pluginActive, doctorStale, missingTools, missingFiles, missingHooks: unhooked.map((h) => h.file), fixes, summary };
}

/** Tight multi-line banner when setup is incomplete, or null when everything is ready. Pure. */
export function installBanner(status) {
  if (!status || status.ok) return null;
  const lines = [`vawe install check: ${status.summary}`];
  for (const fix of status.fixes.slice(0, 4)) lines.push(`  fix: ${fix}`);
  return lines.join('\n');
}

export { pluginInstalled, PLUGIN_INSTALL };
