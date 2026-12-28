import test from 'node:test';
import assert from 'node:assert/strict';
import { sfxFilter, lengthAfter, pitchRate, tempoChain, beatStretchRate, spectralCentroidHz } from '../../harness/lib/sfx-chain.mjs';
import { playableOf } from '../../harness/lib/audio-view.mjs';
import { spectacleWeak } from '../../harness/lib/bar-lint.mjs';
import { cueSpreadWarnings } from '../../harness/media/page-audio.mjs';
import { compareSheetHtml } from '../../harness/lib/contact-sheet.mjs';

test('a pitch of 12 semitones doubles the rate and halves the length', () => {
  assert.equal(pitchRate(12), 2);
  assert.equal(lengthAfter(1, { from: 0.1, to: 0.6, pitch: 12 }), 0.25);
});

test('the chain trims, pitches, fades out at the end of the shortened clip and levels', () => {
  const f = sfxFilter({ from: 0.1, to: 0.6, pitch: 12, fadeOut: 0.1, gain: -3 }, 1);
  assert.equal(f, 'atrim=start=0.1:end=0.6,asetpts=PTS-STARTPTS,asetrate=88200,aresample=44100,afade=t=out:st=0.15:d=0.1,volume=-3dB');
  assert.equal(sfxFilter({}, 1), 'anull');
});

test('a clip shorter than ffmpeg can recognise is padded, a longer one is not', () => {
  assert.match(sfxFilter({ from: 0.1, to: 0.13, gain: -3 }, 1), /,volume=-3dB,apad=whole_dur=0\.2$/);
  assert.match(sfxFilter({}, 0.05), /^apad=whole_dur=0\.2$/);
  assert.doesNotMatch(sfxFilter({ to: 0.2 }, 1), /apad/);
});

test('tempoChain preserves pitch across 0.25 to 4x and refuses out-of-range ratios', () => {
  assert.deepEqual(tempoChain(1), []);
  assert.deepEqual(tempoChain(1.5), ['atempo=1.5']);
  assert.deepEqual(tempoChain(0.35), ['atempo=0.5', 'atempo=0.7']);
  assert.deepEqual(tempoChain(3), ['atempo=2', 'atempo=1.5']);
  assert.throws(() => tempoChain(0.2), /0.25 to 4/);
  assert.throws(() => tempoChain(4.5), /0.25 to 4/);
});

test('beatStretchRate and sfxFilter fit a clip to target dur with optional hp/lp frequency tuning', () => {
  assert.equal(beatStretchRate(2.0, 0.8), 2.5);
  assert.equal(lengthAfter(2.0, { dur: 0.8 }), 0.8);
  const f = sfxFilter({ dur: 0.8, hp: 65, lp: 11000, fadeOut: 0.05, gain: -6 }, 2.0);
  assert.equal(f, 'atempo=2,atempo=1.25,asetpts=PTS-STARTPTS,highpass=f=65,lowpass=f=11000,afade=t=out:st=0.75:d=0.05,volume=-6dB');
});

test('spectralCentroidHz separates low and high frequency sine waves', () => {
  const rate = 16000;
  const sine = (hz) => Float32Array.from({ length: 2048 }, (_, i) => Math.sin((2 * Math.PI * hz * i) / rate));
  const lo = spectralCentroidHz(sine(300), rate);
  const hi = spectralCentroidHz(sine(3000), rate);
  assert.ok(lo > 200 && lo < 450, `expected ~300 Hz, got ${lo}`);
  assert.ok(hi > 2500 && hi < 3500, `expected ~3000 Hz, got ${hi}`);
});

test('playableOf respects beat-fitted dur on a spec', () => {
  assert.equal(playableOf({ trim: 0, trimEnd: null, dur: 0.75 }, 2.4), 0.75);
  assert.equal(playableOf({ trim: 0.1, trimEnd: 1.1 }, 2.4), 1.0);
});

test('a bad trim, bad dur or fades longer than the clip name the option', () => {
  assert.throws(() => sfxFilter({ from: 0.9, to: 0.5 }, 1), /--trim ends at 0.5 s/);
  assert.throws(() => sfxFilter({ from: 2 }, 1), /starts at 2 s/);
  assert.throws(() => sfxFilter({ fadeIn: 0.6, fadeOut: 0.6 }, 1), /fades/);
  assert.throws(() => sfxFilter({ dur: 0 }, 1), /--dur/);
});

test('spectacleWeak skips DOM-only checks on canvas-driven pages', () => {
  const peaks = [{ label: 'h1', at: 3.0, speed: 2.0 }];
  assert.equal(spectacleWeak(peaks, 17.2, [0, 28], []).length, 1);
  assert.equal(spectacleWeak(peaks, 17.2, [0, 28], [], { canvasDriven: true }).length, 0);
});

test('cueSpreadWarnings advises fitting long raw SFX with no data-dur', () => {
  const warns = cueSpreadWarnings([{ spec: { role: 'sfx', src: '/tmp/long-whoosh.mp3', at: 4.0, trim: 0, gain: -6 }, seconds: 3.4, peakDb: -6, lead: 0.1 }]);
  assert.ok(warns.some((w) => /long-whoosh\.mp3.*data-dur/.test(w)));
  const fitted = cueSpreadWarnings([{ spec: { role: 'sfx', src: '/tmp/long-whoosh.mp3', at: 4.0, trim: 0, dur: 0.8, gain: -6 }, seconds: 3.4, peakDb: -6, lead: 0.1 }]);
  assert.ok(!fitted.some((w) => /data-dur/.test(w)));
});

test('compareSheetHtml builds a clean multi-column contact sheet HTML', () => {
  const html = compareSheetHtml({ title: 'Options', items: [{ src: 'ref.png', label: 'Ref', kind: 'ref' }, { src: 'a.png', label: 'A', kind: 'pick' }], cols: 2 });
  assert.ok(html.includes('<h1>Options</h1>'));
  assert.ok(html.includes('class="ref"') && html.includes('class="pick"'));
});
