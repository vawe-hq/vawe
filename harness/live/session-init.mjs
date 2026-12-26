#!/usr/bin/env node
// SessionStart hook of the vawe plugin: sets zsh nonomatch, checks vawe installation health,
// and injects vawe's lifecycle, craft rules, pacing frame reading, and active film stage into Claude.
import { isMain } from '../lib/is-main.mjs';
import fs from 'node:fs';
import path from 'node:path';
import { addNoMatch } from './shell-env.mjs';
import { recentPage, nextStep } from './stage-say.mjs';
import { checkInstall, installBanner } from '../lib/install-check.mjs';
import { formatPromptLine } from '../lib/next-prompt.mjs';
import { ENGINE } from '../lib/workspace.mjs';

const LIFECYCLE_BRIEF = [
  'vawe director rules (follow vawe lifecycle, craft, and tools):',
  '  1. Follow the vawe lifecycle in order: new -> reference study (4+ frames, 3+ moves) -> DESIGN.md + kit -> static states (frame --world all) -> Ideas + Board (frame --board) -> draft (dev) -> pacing-matched 30/60fps motion pass (frame --cuts) -> fresh critique (critique --fresh) -> human approval -> ship.',
  '  2. Always use vawe MCP tools or bin/vawe verbs; never hand-write film files around the guards or call raw ffmpeg/Chrome.',
  '  3. Read frames at 30fps/60fps or pacing-adaptive auto (`frame --cuts` / `frame --moment`); inspect every returned image at full size.',
  '  4. Follow every `taste` rule returned by vawe tools; declare purposeful breaks with a measured waiver.',
  '  5. Keep the person seeing what is happening in the video: open/share Studio (`vawe_studio` or `vawe dev --studio`) and end hand-backs with the `recommended_prompt`. Never self-judge or self-approve.',
];

/** Builds the SessionStart additionalContext text from install status and optional active film step. Pure. */
export function sessionContext({ install, step = null } = {}) {
  const lines = [];
  const banner = installBanner(install);
  if (banner) {
    lines.push(banner);
    lines.push('  action: tell the person what is missing and help them fix installation before rendering.');
  } else {
    lines.push(install?.summary ?? 'vawe install ok');
  }
  lines.push(...LIFECYCLE_BRIEF);
  if (step) {
    lines.push(`active film ${step.name} [${step.stage}]: ${step.why}.`);
    lines.push(`  next: ${step.next}`);
    const promptLine = formatPromptLine(step.prompt);
    if (promptLine) lines.push(promptLine);
  }
  return lines.join('\n');
}

function readStdin() {
  try { return process.stdin.isTTY ? '' : fs.readFileSync(0, 'utf8'); } catch { return ''; }
}

function rootFromInput(raw) {
  try {
    const cwd = JSON.parse(raw).cwd;
    if (cwd && fs.existsSync(path.join(cwd, 'films'))) return cwd;
  } catch { /* non-JSON stdin */ }
  return process.cwd();
}

function main() {
  try { addNoMatch(process.env.CLAUDE_ENV_FILE); } catch { /* env file optional */ }
  const root = rootFromInput(readStdin());
  const install = checkInstall({ root, engine: ENGINE });
  const page = fs.existsSync(path.join(root, 'films')) ? recentPage(root) : null;
  const step = page ? nextStep(page, root) : null;
  const text = sessionContext({ install, step });
  process.stdout.write(JSON.stringify({ hookSpecificOutput: { hookEventName: 'SessionStart', additionalContext: text } }));
}

if (isMain(import.meta.url)) main();
