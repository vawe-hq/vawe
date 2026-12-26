#!/usr/bin/env node
// Unified PreToolUse hook for the vawe plugin: runs blanket-git/self-approval guard and film-guard in ONE Node process.
import { isMain } from '../lib/is-main.mjs';
import { blanketBlock } from './no-blanket-git.mjs';
import { denial } from './film-guard.mjs';

function main() {
  let raw = '';
  process.stdin.on('data', (d) => { raw += d; });
  process.stdin.on('end', () => {
    let call;
    try {
      call = JSON.parse(raw);
    } catch (e) {
      process.stderr.write(`BLOCKED: pre-tool-guard could not parse PreToolUse payload (${e.message}).\n`);
      process.exit(2);
    }
    const input = call.tool_input || {};
    const hit = blanketBlock(input);
    if (hit) {
      process.stderr.write(`BLOCKED: ${hit.name}\n\n${hit.why}\n\nRefused by harness/live/pre-tool-guard.mjs.\n`);
      process.exit(2);
    }
    const reason = denial(call.tool_name, input);
    if (reason) {
      process.stdout.write(JSON.stringify({
        hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'deny', permissionDecisionReason: reason },
      }));
    }
    process.exit(0);
  });
}

if (isMain(import.meta.url)) main();
