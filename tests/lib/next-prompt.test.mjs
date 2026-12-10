import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { recommendedPrompt, formatPromptLine } from '../../harness/lib/next-prompt.mjs';
import { nextStep, afterToolSay } from '../../harness/live/stage-say.mjs';

const STAGES = ['brief', 'study', 'moves', 'technique', 'design', 'skills', 'states', 'cut', 'ideas', 'board', 'plan', 'draft', 'motion', 'critique', 'approve', 'ship', 'judge', 'clip', 'test'];

test('recommendedPrompt returns a label and plain prompt for every stage', () => {
  for (const stage of STAGES) {
    const rec = recommendedPrompt({ stage, name: 'launch' });
    assert.ok(rec, stage);
    assert.equal(rec.stage, stage);
    assert.ok(rec.label.length > 0, stage);
    assert.ok(rec.forUser.includes('launch'), `${stage}: ${rec.forUser}`);
    assert.doesNotMatch(rec.forUser, /\u2014/);
  }
  assert.equal(recommendedPrompt({ stage: 'unknown', name: 'x' }), null);
});

test('approve prompt uses the right slash command for cli vs mcp', () => {
  assert.match(recommendedPrompt({ stage: 'approve', name: 'x', mode: 'cli' }).forUser, /\/vawe-approve/);
  assert.match(recommendedPrompt({ stage: 'approve', name: 'x', mode: 'mcp' }).forUser, /\/vawe-agent:approve/);
});

test('formatPromptLine formats one indented line and returns null for empty input', () => {
  const rec = recommendedPrompt({ stage: 'draft', name: 'demo' });
  assert.equal(formatPromptLine(rec), `  recommended prompt: "${rec.forUser}"`);
  assert.equal(formatPromptLine(null), null);
});

test('stage-say attaches prompt to nextStep and prints recommended prompt after a tool', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-np-'));
  fs.mkdirSync(path.join(root, 'films', 'demo'), { recursive: true });
  fs.mkdirSync(path.join(root, 'out'), { recursive: true });
  const page = path.join(root, 'films', 'demo', 'page.html');
  fs.writeFileSync(page, '<section data-world="s1"></section>');
  fs.writeFileSync(path.join(root, 'films', 'demo', 'brief.md'), '## Look\n');
  const s = nextStep(page, root);
  assert.equal(s.prompt.stage, s.stage);
  assert.ok(s.prompt.forUser.includes('demo'));
  const said = afterToolSay({ session_id: 's1', agent_id: 'a1', tool_input: { command: 'bin/vawe refs list' } }, page, root);
  assert.match(said, /  recommended prompt: "/);
});
