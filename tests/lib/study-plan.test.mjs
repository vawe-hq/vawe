import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import assert from 'node:assert/strict';
import { adaptiveRates, checkStudyLedger, nearestAudioHit, overviewChunks, paginateSeams, pickScenePeaks, seamWindows, shotMidpoints, studyManifestMd } from '../../harness/lib/study-plan.mjs';
import { checkStudyGate } from '../../harness/live/study-gate.mjs';
import { modeOf, STEPS } from '../../harness/cli/frame.mjs';
import { compareProblem, SHOTS } from '../../harness/media/compare-frames.mjs';

test('overviewChunks splits a 27.4 s film at 5 fps into three 6x8 sheets with exact spans', () => {
  const chunks = overviewChunks(27.41, { fps: 5, cols: 6, rows: 8 });
  assert.equal(chunks.length, 3);
  assert.deepEqual(chunks[0], { index: 1, start: 0, span: 9.6, cols: 6, rows: 8 });
  assert.deepEqual(chunks[1], { index: 2, start: 9.6, span: 9.6, cols: 6, rows: 8 });
  assert.equal(chunks[2].start, 19.2);
  assert.ok(chunks[2].span > 8.1 && chunks[2].span <= 8.3);
  assert.equal(chunks[2].rows, 7);
});

test('seamWindows merges clustered cuts, clamps to duration, and caps at maxSeams', () => {
  const wins = seamWindows([0.1, 0.2, 4.4, 4.5, 4.6, 12.8, 27.3], 27.4, { padS: 0.35, mergeGapS: 0.75, maxSeams: 3 });
  assert.equal(wins.length, 3);
  assert.equal(wins[0].start, 0);
  assert.ok(wins[2].end <= 27.4);
});

test('studyManifestMd includes Track A, Track B, overview sheets, seams sheet, and Transition Ledger', () => {
  const md = studyManifestMd({
    video: 'quality/refs/demo/source.mp4',
    duration: 12.0,
    overviewSheets: [{ file: 'overview-1.png', start: 0, span: 9.6 }],
    seamSheet: 'seams-10fps.png',
    seams: [{ center: 4.5, start: 4.15, end: 4.85 }],
  });
  assert.match(md, /Track A: Video-capable model/);
  assert.match(md, /Track B: Image-only model/);
  assert.match(md, /overview-1\.png/);
  assert.match(md, /seams-10fps\.png/);
  assert.match(md, /Transition Ledger/);
  assert.match(md, /4\.15-4\.85/);
});

test('frame CLI recognises --study mode and builds ref-study step', () => {
  assert.equal(modeOf({ study: true }), 'study');
  const steps = STEPS.study({ study: true, fps: 5 }, 'quality/refs/demo/source.mp4');
  assert.equal(steps.length, 1);
  assert.equal(steps[0].script, 'harness/media/ref-study.mjs');
  assert.deepEqual(steps[0].args, ['quality/refs/demo/source.mp4', '--fps', '5']);
});

test('pickScenePeaks keeps highest-score peak per transition cluster', () => {
  const peaks = pickScenePeaks([
    { t: 16.6, score: 0.15 },
    { t: 16.7, score: 0.30 },
    { t: 16.8, score: 0.27 },
    { t: 18.4, score: 0.19 },
    { t: 21.1, score: 0.34 },
  ]);
  assert.deepEqual(peaks, [16.7, 18.4, 21.1]);
});

test('adaptiveRates scales overview & seam fps for 1x, 2x, and 4x pacing', () => {
  const c1 = Array.from({ length: 12 }, (_, i) => i * 2.2);
  const c2 = Array.from({ length: 12 }, (_, i) => i * 1.1);
  const c4 = Array.from({ length: 12 }, (_, i) => i * 0.55);
  const r1 = adaptiveRates(c1, 27.4, { sourceFps: 30 });
  const r2 = adaptiveRates(c2, 13.7, { sourceFps: 60 });
  const r4 = adaptiveRates(c4, 6.9, { sourceFps: 60 });
  assert.equal(r1.overviewFps, 5);
  assert.equal(r1.seamFps, 10);
  assert.ok(r2.overviewFps >= 8 && r2.seamFps >= 16);
  assert.equal(r4.overviewFps, 15);
  assert.equal(r4.seamFps, 30);
});

test('paginateSeams splits long/hyper-cut films across multiple sheets without dropping cuts', () => {
  const many = Array.from({ length: 28 }, (_, i) => ({ center: i, start: i, end: i + 0.5 }));
  const pages = paginateSeams(many, { perSheet: 12 });
  assert.equal(pages.length, 3);
  assert.deepEqual(pages.map((p) => p.seams.length), [12, 12, 4]);
});

test('nearestAudioHit formats close audio transients and ignores distant ones', () => {
  assert.equal(nearestAudioHit(4.5, [1.0, 4.52, 8.0]), '4.52s (+0.02s)');
  assert.equal(nearestAudioHit(4.5, [1.0, 8.0]), null);
});

test('checkStudyLedger and checkStudyGate block unfilled [fill] rows and pass once filled', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-study-gate-'));
  const page = path.join(tmp, 'page.html');
  fs.writeFileSync(page, '<meta name="duration" content="5">');
  // No study folder -> passes
  assert.equal(checkStudyGate(page, tmp).ok, true);
  const studyDir = path.join(tmp, 'study');
  fs.mkdirSync(studyDir, { recursive: true });
  const md = studyManifestMd({
    video: 'ref.mp4',
    duration: 10,
    overviewSheets: [{ file: 'overview-1.png', start: 0, span: 10 }],
    seamSheets: ['seams-10fps.png'],
    seams: [{ center: 4.5, start: 4.15, end: 4.85 }],
    audioHits: [4.52],
  });
  assert.equal(checkStudyLedger(md).ok, false);
  assert.equal(checkStudyLedger(md).transitions.unfilled, 1);
  assert.equal(checkStudyLedger(md).shots.unfilled, 2);
  assert.equal(checkStudyLedger(md).unfilled, 3);
  fs.writeFileSync(path.join(studyDir, 'study.md'), md);
  const blocked = checkStudyGate(page, tmp);
  assert.equal(blocked.ok, false);
  assert.match(blocked.message, /Transition Ledger 1\/1, Per-Shot Craft 2\/2/);
  fs.writeFileSync(path.join(studyDir, 'study.md'), md.replace(/\[fill\]/g, 'star wipe'));
  assert.equal(checkStudyGate(page, tmp).ok, true);
  fs.rmSync(tmp, { recursive: true, force: true });
});

test('shotMidpoints derives contiguous shot spans from seam centers', () => {
  const shots = shotMidpoints([{ center: 4.5 }, { center: 10.0 }], 15.0);
  assert.equal(shots.length, 3);
  assert.deepEqual(shots.map((s) => s.mid), [2.25, 7.25, 12.5]);
});

test('compareProblem accepts --at shots for mid-shot hero verification', () => {
  assert.equal(compareProblem({ ours: 'out/demo.mp4', ref: 'ref.mp4', at: SHOTS }), null);
});
