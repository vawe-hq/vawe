import test from 'node:test';
import assert from 'node:assert/strict';
import { parseStaticAudioHtml, analyzeMonoPcm } from '../../harness/lib/static-audio.mjs';

test('parseStaticAudioHtml extracts static audio cues, duration and loudness without opening the page', () => {
  const html = `
    <meta name="duration" content="28">
    <meta name="loudness" content="-20">
    <audio src="assets/sfx/whoosh.mp3" data-at="6.85" data-dur="0.75" data-hp="65" data-lp="11000" data-gain="-11"></audio>
    <audio src="assets/sfx/riser.mp3" data-at="16.2" data-to="17.2" data-gain="-11"></audio>
  `;
  const res = parseStaticAudioHtml(html);
  assert.equal(res.duration, 28);
  assert.equal(res.loudness, -20);
  assert.equal(res.tracks.length, 2);
  assert.equal(res.tracks[0].src, 'assets/sfx/whoosh.mp3');
  assert.equal(res.tracks[0].dur, 0.75);
  assert.equal(res.tracks[0].hp, 65);
  assert.equal(res.tracks[1].to, 17.2);
});

test('parseStaticAudioHtml returns null when the page must be opened (data-on, unmuted video, dynamic audio)', () => {
  assert.equal(parseStaticAudioHtml('<meta name="duration" content="5"><audio src="a.mp3" data-on="world:s1"></audio>'), null);
  assert.equal(parseStaticAudioHtml('<meta name="duration" content="5"><video src="a.mp4"></video>'), null);
  assert.equal(parseStaticAudioHtml('<meta name="duration" content="auto"><audio src="a.mp3"></audio>'), null);
  assert.ok(parseStaticAudioHtml('<meta name="duration" content="5"><video src="a.mp4" muted></video>'));
});

test('analyzeMonoPcm computes duration, peakDb and leading silence in one pass', () => {
  const rate = 1000;
  const pcm = new Float32Array(1000);
  pcm.fill(0.5, 200, 1000);
  const stats = analyzeMonoPcm(pcm, rate);
  assert.equal(stats.seconds, 1);
  assert.ok(Math.abs(stats.peakDb - (-6.02)) < 0.05);
  assert.equal(stats.lead, 0.198);
});
