import test from 'node:test';
import assert from 'node:assert/strict';
import { sessionContext } from '../../harness/live/session-init.mjs';

test('sessionContext includes install ok, lifecycle rules, pacing guidance, and active film prompt', () => {
  const text = sessionContext({
    install: { ok: true, summary: 'vawe install ok (vawe-agent plugin active)', fixes: [] },
    step: {
      name: 'launch',
      stage: 'motion',
      why: 'a draft exists',
      next: 'bin/vawe frame films/launch/page.html --cuts',
      prompt: { stage: 'motion', label: 'Motion', forUser: 'Inspect every cut of launch at pacing-matched 30/60fps.' },
    },
  });
  assert.match(text, /vawe install ok/);
  assert.match(text, /vawe director rules/);
  assert.match(text, /30fps\/60fps/);
  assert.match(text, /active film launch \[motion\]/);
  assert.match(text, /recommended prompt: "Inspect every cut of launch/);
});

test('sessionContext surfaces install fixes prominently when setup is incomplete', () => {
  const text = sessionContext({
    install: { ok: false, summary: 'vawe setup incomplete (1 item to fix)', fixes: ['chrome: npx puppeteer browsers install chrome'] },
    step: null,
  });
  assert.match(text, /vawe install check: vawe setup incomplete/);
  assert.match(text, /npx puppeteer browsers install chrome/);
  assert.match(text, /help them fix installation before rendering/);
});
