import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createLiveTracker, readLiveState, writeLiveState } from '../../harness/lib/live-preview.mjs';
import { parseCritiqueFindings, parseAudioCues, parseWorldIds, buildMonitorState, listExports } from '../../studio/monitor-data.mjs';

test('parseCritiqueFindings extracts timestamps with or without space, frame numbers, and text', () => {
  const md = [
    'REJECT: 3 findings, top five first.',
    '1. [3.2s, frame 96] the stat lands on the same frame as the label.',
    '2. [8.0 s] exit of the card is slower than entrance.',
    '- [1.25s] flash clips white.',
    'REJECT: 3 findings.',
  ].join('\n');
  const rows = parseCritiqueFindings(md);
  assert.deepEqual(rows, [
    { t: 3.2, frame: 96, text: 'the stat lands on the same frame as the label.' },
    { t: 8, frame: null, text: 'exit of the card is slower than entrance.' },
    { t: 1.25, frame: null, text: 'flash clips white.' },
  ]);
});

test('parseAudioCues resolves data-on="world:<id>" against worldSpans', () => {
  const html = `
    <section data-world="intro"></section>
    <section data-world="hero"></section>
    <audio data-synth="whoosh" data-on="world:hero" data-at="0.4" data-gain="-8"></audio>
    <audio src="assets/sfx/click.mp3" data-at="0.5"></audio>
  `;
  assert.deepEqual(parseWorldIds(html), ['intro', 'hero']);
  assert.deepEqual(parseAudioCues(html, [{ id: 'intro', start: 0, end: 2 }, { id: 'hero', start: 2.1, end: 4 }]), [
    { at: 0.5, label: 'click.mp3', src: 'assets/sfx/click.mp3', synth: false, gain: null, loop: false },
    { at: 2.5, label: 'whoosh', src: null, synth: true, gain: -8, loop: false },
  ]);
});

test('createLiveTracker writes throttled live render telemetry, tracks resumed frames, and marks done', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-live-'));
  const tmpDir = path.join(root, 'out', 'demo.frames-abc');
  fs.mkdirSync(tmpDir, { recursive: true });
  const tracker = createLiveTracker({
    film: 'demo',
    page: 'films/demo/page.html',
    root,
    fps: 30,
    from: 0,
    dur: 3,
    totalFrames: 90,
    totalSub: 90,
    tmpDir,
    ext: 'jpg',
    subframeStart: Array.from({ length: 91 }, (_, i) => i),
    minIntervalMs: 0,
  });
  tracker.start();
  assert.equal(readLiveState('demo', root).state, 'capturing');
  assert.equal(readLiveState('demo', root).pid, process.pid);
  tracker.onResumed(30);
  tracker.onSubframe(30);
  const mid = readLiveState('demo', root);
  assert.equal(mid.frameIndex, 30);
  assert.equal(mid.pct, Math.round((31 * 100) / 90));
  assert.match(mid.latestFrame, /f000030\.jpg$/);
  tracker.encoding();
  assert.equal(readLiveState('demo', root).state, 'encoding');
  tracker.done(path.join(root, 'out', 'demo-draft.mp4'));
  assert.equal(readLiveState('demo', root).state, 'done');
  fs.rmSync(root, { recursive: true, force: true });
});

test('buildMonitorState combines stage, exports, real world spans, stale live check, and critique', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-mon-'));
  const dir = path.join(root, 'films', 'spot');
  fs.mkdirSync(dir, { recursive: true });
  fs.mkdirSync(path.join(root, 'out', 'spot-template'), { recursive: true });
  const page = path.join(dir, 'page.html');
  fs.writeFileSync(page, '<meta name="duration" content="4"><section data-world="s1"></section><audio data-synth="hit" data-on="world:s1" data-at="0.4"></audio>');
  fs.writeFileSync(path.join(dir, 'brief.md'), '## Look\n');
  fs.writeFileSync(path.join(root, 'out', 'spot.critique-1.md'), '1. [1.5s, frame 45] card enters linear.\nREJECT: 1 findings.\n');
  fs.writeFileSync(path.join(root, 'out', 'spot-draft.mp4'), 'mp4');
  fs.writeFileSync(path.join(root, 'out', 'spot-template', 'spot-template.zip'), 'zip');
  fs.writeFileSync(path.join(root, 'out', 'spot-draft.meta.json'), JSON.stringify({ worlds: [{ id: 's1', start: 0.5, end: 4 }] }));
  writeLiveState('spot', root, { pid: 99999999, state: 'capturing', pct: 50 });

  const mon = buildMonitorState({ pageFile: page, root });
  assert.equal(mon.film, 'spot');
  assert.equal(mon.page, 'films/spot/page.html');
  assert.ok(mon.recommendedPrompt.forUser.includes('spot'));
  assert.deepEqual(mon.worlds, ['s1']);
  assert.deepEqual(mon.worldSpans, [{ id: 's1', start: 0.5, end: 4 }]);
  assert.equal(mon.audioCues[0].at, 0.9);
  assert.equal(mon.live.state, 'stale');
  assert.equal(mon.critique.findings[0].t, 1.5);
  assert.equal(listExports(root, 'spot').length, 2);
  assert.ok(mon.exports.some((e) => e.kind === 'ae' && e.downloadUrl.includes('spot-template.zip')));
  fs.rmSync(root, { recursive: true, force: true });
});
