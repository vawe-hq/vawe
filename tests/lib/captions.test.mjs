import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { decodeSubtitles, parseSubtitles, toSrt, toVtt } from '../../harness/media/subtitles.mjs';
import { balanceLines, clipsOf, groupCaptions, onClip, removeOverlaps, writeCaptions } from '../../harness/media/captions.mjs';
import { captionAt, captionLayout } from '../../core/text/captions.js';

const words = (text, start = 0, each = 0.3) => text.split(' ').map((t, i) => ({ text: t, start: start + i * each, end: start + (i + 1) * each }));
const segment = (list) => ({ words: list, limit: Infinity });
const linesOf = (g) => g.lines.map((l) => l.map((w) => w.text).join(' '));
const textOf = (cue) => cue.words.map((w) => w.text).join(' ');

test('srt with a BOM, CRLF, comma or dot milliseconds, settings, tags and no hours', () => {
  const cues = parseSubtitles('\uFEFF1\r\n00:00:01,500 --> 00:00:02.000 X1:40 X2:600\r\n<i>Hi</i> {\\an8}<font color="red">there</font>\r\n\r\n2\r\n00:03.000 --> 00:04,5\r\nfish &amp; chips &#33; a < b\r\n');
  assert.deepEqual(cues.map((c) => [c.start, c.end, textOf(c)]), [[1.5, 2, 'Hi there'], [3, 4.5, 'fish & chips ! a < b']]);
});

test('vtt header, NOTE and STYLE blocks, cue ids, empty cues and cues with no blank line between', () => {
  const cues = parseSubtitles('WEBVTT - demo\n\nNOTE a --> b is not a cue\nmore\n\nSTYLE\n::cue { color: red }\n\nintro\n00:01.000 --> 00:02.000 align:start position:0%\n<v Ann>one</v>\n\n00:02.000 --> 00:03.000\n\n3\n00:03.000 --> 00:04.000\ntwo\n4\n00:04.000 --> 00:05.000\nthree\n');
  assert.deepEqual(cues.map(textOf), ['one', 'two', 'three']);
});

test('vtt inline timestamps time the words; a cue without them shares its time by word length', () => {
  const [timed, plain] = parseSubtitles('WEBVTT\n\n00:00.000 --> 00:04.000\nab <00:03.000>cd\n\n00:05.000 --> 00:09.000\na abc\n');
  assert.deepEqual(timed.words.map((w) => [w.start, w.end]), [[0, 3], [3, 4]]);
  assert.deepEqual(plain.words.map((w) => [w.start, w.end]), [[5, 6], [6, 9]]);
});

test('bad subtitle input is refused with the line and a fix', () => {
  for (const [source, message] of [
    ['1\n00:00:01 --> 00:00:02\nx', /line 2: bad timing/],
    ['00:00:02,000 --> 00:00:01,000\nx', /line 1: the cue ends at or before/],
    ['00:00:70,000 --> 00:01:11,000\nx', /above 59/],
    ['just words\n', /no cue with text/],
    ['00:00:01,000 --> 00:00:02,000\n<i></i>\n', /no cue with text/],
  ]) assert.throws(() => parseSubtitles(source), (e) => message.test(e.message) && Boolean(e.fix) && e.exitCode === 2, source);
  assert.throws(() => decodeSubtitles(Buffer.from([0x63, 0x61, 0x66, 0xe9])), /not UTF-8/);
  assert.equal(decodeSubtitles(Buffer.from('\uFEFFhé', 'utf16le')), 'hé');
});

test('groups break at a sentence end and at a long pause, not at a short one', () => {
  const list = [...words('One two.', 0), ...words('three', 0.7), ...words('four', 1.5), ...words('five', 2.5)];
  assert.deepEqual(groupCaptions([segment(list)], 40).map((g) => linesOf(g).join('/')), ['One two.', 'three four', 'five']);
});

test('no group passes two lines of maxChars, and a long sentence does not end on a stray word', () => {
  const groups = groupCaptions([segment(words('aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii'))], 20);
  assert.equal(groups.length, 2);
  for (const g of groups) assert.ok(g.lines.length <= 2 && linesOf(g).every((l) => l.length <= 20), JSON.stringify(linesOf(g)));
  assert.ok(groups.every((g) => g.lines.flat().length >= 3));
});

test('two lines are balanced and prefer to break after punctuation', () => {
  const lines = (text, max) => balanceLines(words(text), max).map((l) => l.map((w) => w.text).join(' '));
  assert.deepEqual(lines('the quick brown fox jumps over', 24), ['the quick brown', 'fox jumps over']);
  assert.deepEqual(lines('wait here, then go now', 14), ['wait here,', 'then go now']);
  assert.deepEqual(lines('aaa, bbbb cc dddd', 14), ['aaa,', 'bbbb cc dddd']);
  assert.deepEqual(lines('short line', 24), ['short line']);
});

test('a group stays up 5/6 s, never past the next group or past its clip, and a small gap is bridged', () => {
  const times = (segments) => groupCaptions(segments, 40).map((g) => [g.start, g.end]);
  assert.deepEqual(times([segment(words('Hi.', 0, 0.1))]), [[0, 0.833]]);
  assert.deepEqual(times([{ words: words('Hi.', 0, 0.1), limit: 0.4 }]), [[0, 0.4]]);
  assert.deepEqual(times([segment(words('Hi.', 0, 0.1)), segment(words('Yo.', 0.5, 1))]), [[0, 0.5], [0.5, 1.5]]);
  assert.deepEqual(times([segment(words('Hi.', 0, 1)), segment(words('Yo.', 1.2, 1))]), [[0, 1.2], [1.2, 2.2]]);
  assert.deepEqual(times([segment(words('Hi.', 0, 1)), segment(words('Yo.', 2, 1))]), [[0, 1], [2, 3]]);
});

test('overlapping segments keep every word and one caption at a time', () => {
  const { segments, overlaps } = removeOverlaps([segment(words('c d', 1, 1)), segment(words('a b', 0, 1)), segment(words('e', 5, 1)), segment(words('f', 5, 2))]);
  assert.equal(overlaps, 2);
  assert.deepEqual(segments.map((s) => s.words.map((w) => w.text).join('')), ['ab', 'cd', 'ef']);
  assert.deepEqual(segments[0].words.map((w) => [w.start, w.end]), [[0, 0.5], [0.5, 1]]);
});

test('a clip maps source seconds to film seconds through at, trim, trim-end and rate', () => {
  const clip = { at: 10, trim: 2, trimEnd: 6, rate: 2 };
  const source = [{ text: 'cut', start: 0.5, end: 1.5 }, { text: 'edge', start: 1.8, end: 2.6 }, { text: 'mid', start: 4, end: 5 }, { text: 'tail', start: 6, end: 7 }];
  const made = onClip(source, clip);
  assert.deepEqual(made.words.map((w) => [w.text, w.start, w.end]), [['edge', 10, 10.3], ['mid', 11, 11.5]].map(([t, a, b]) => [t, a, b]));
  assert.equal(made.limit, 12);
});

test('clipsOf reads footage videos only and skips comments', () => {
  const html = '<!-- <video src="footage/old.mp4"></video> --><video src="footage/a.mp4" data-at="2" data-trim="1.5" muted></video><video src="assets/x.mp4"></video><video data-rate=\'2\' src=footage/b.mp4></video>';
  assert.deepEqual(clipsOf(html), [
    { slug: 'a', at: 2, trim: 1.5, trimEnd: Infinity, rate: 1, muted: true },
    { slug: 'b', at: 0, trim: 0, trimEnd: Infinity, rate: 2, muted: false },
  ]);
  assert.throws(() => clipsOf('<video src="footage/a.mp4" data-rate="0">'), (e) => e.exitCode === 3);
});

test('srt and vtt sidecars read back as the same groups', () => {
  const groups = [{ start: 3599.9996, end: 3601.25, lines: [[{ text: 'a<b' }, { text: '&' }], [{ text: 'c' }]] }];
  assert.equal(toSrt(groups), '1\n01:00:00,000 --> 01:00:01,250\na<b &\nc\n');
  assert.equal(toVtt(groups), 'WEBVTT\n\n01:00:00.000 --> 01:00:01.250\na&lt;b &amp;\nc\n');
  assert.equal(textOf(parseSubtitles(toVtt(groups))[0]), 'a<b & c');
});

function filmWith(page, transcripts = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-captions-'));
  fs.mkdirSync(path.join(dir, 'footage'));
  fs.writeFileSync(path.join(dir, 'page.html'), page);
  for (const [slug, list] of Object.entries(transcripts)) fs.writeFileSync(path.join(dir, 'footage', `${slug}.words.json`), JSON.stringify(list));
  return dir;
}

const TALK = [{ word: 'Cut.', start: 0, end: 1 }, { word: 'Hello', start: 2, end: 2.5 }, { word: 'there.', start: 2.5, end: 3 }];
const PAGE = '<meta name="aspect" content="9:16"><video src="footage/talk.mp4" data-at="1" data-trim="2"></video>';

test('writeCaptions uses the transcript of the clips on the page, the page aspect, and gives the same bytes twice', () => {
  const dir = filmWith(PAGE, { talk: TALK });
  const made = writeCaptions(dir);
  const read = () => made.files.map((f) => fs.readFileSync(f, 'utf8'));
  const first = read();
  const json = JSON.parse(first[0]);
  assert.equal(json.maxChars, 22);
  assert.deepEqual(json.groups.map((g) => [g.start, g.end, linesOf(g)]), [[1, 2, ['Hello there.']]]);
  writeCaptions(dir);
  assert.deepEqual(read(), first);
});

test('writeCaptions --from takes film seconds, and clip seconds with --clip', () => {
  const dir = filmWith(PAGE);
  const srt = path.join(dir, 'in.srt');
  fs.writeFileSync(srt, '1\n00:00:02,000 --> 00:00:03,000\nHello\n');
  assert.equal(writeCaptions(dir, { from: srt }).groups[0].start, 2);
  assert.equal(writeCaptions(dir, { from: srt, clip: 'talk' }).groups[0].start, 1);
});

test('writeCaptions never writes over the file it reads', () => {
  const dir = filmWith(PAGE);
  const vtt = path.join(dir, 'captions.vtt');
  const text = 'WEBVTT\n\nNOTE keep me\n\n00:02.000 --> 00:03.000\nHello\n';
  fs.writeFileSync(vtt, text);
  const link = path.join(dir, 'talk.vtt');
  fs.symlinkSync(vtt, link);
  for (const from of [vtt, link]) assert.throws(() => writeCaptions(dir, { from }), (e) => /would overwrite/.test(e.message) && /--from/.test(e.fix));
  assert.equal(fs.readFileSync(vtt, 'utf8'), text);
  assert.equal(fs.existsSync(path.join(dir, 'captions.json')), false);
});

test('the CLI fails with error, fix and an exit code that names the cause', () => {
  const run = (dir, ...args) => spawnSync(process.execPath, ['bin/vawe', 'footage', 'captions', dir, ...args], { encoding: 'utf8' });
  const noTranscript = filmWith(PAGE);
  const bad = path.join(noTranscript, 'bad.srt');
  fs.writeFileSync(bad, 'nothing here\n');
  for (const [args, code, message] of [
    [[], 5, /error: cannot read .*talk\.words\.json: no such file\nfix: run bin\/vawe footage log/],
    [['--from', 'missing.srt'], 5, /no such file for --from: missing\.srt/],
    [['--from', bad], 2, /error: no cue with text.*\nfix: /],
    [['--clip', 'nope'], 3, /error: page\.html has no <video src="footage\/nope\.mp4">\nfix: /],
    [['--max-chars', '3'], 2, /--max-chars needs a whole number/],
    [['extra.srt'], 2, /unexpected argument "extra\.srt"/],
  ]) {
    const r = run(noTranscript, ...args);
    assert.equal(r.status, code, `${args.join(' ')}: ${r.stderr}`);
    assert.match(r.stderr, message);
  }
  const ok = run(filmWith(PAGE, { talk: TALK }));
  assert.equal(ok.status, 0, ok.stderr);
  assert.match(ok.stdout, /captions\.vtt/);
});

test('captionAt is a function of t: the group on screen and the last word that started', () => {
  const groups = groupCaptions([segment(words('one two.', 1, 0.5)), segment(words('three.', 5, 1))], 40);
  assert.equal(captionAt(groups, 0.99), null);
  assert.deepEqual(captionAt(groups, 1), { index: 0, word: 0 });
  assert.deepEqual(captionAt(groups, 1.5), { index: 0, word: 1 });
  assert.equal(captionAt(groups, groups[0].end), null);
  assert.deepEqual(captionAt(groups, 5), { index: 1, word: 0 });
});

test('the type shrinks to fit the longest line and portrait keeps clear of the bottom', () => {
  const tall = captionLayout(1080, 1920, 16);
  const wide = captionLayout(1920, 1080, 30);
  assert.ok(tall.bottom / 1920 > wide.bottom / 1080);
  assert.equal(wide.size, Math.floor(1080 * 0.058));
  const long = captionLayout(1080, 1920, 42);
  assert.ok(long.size * 42 * 0.6 <= 1080 - 2 * long.side);
});

test('footage captions writes in the films folder of the workspace, not of the vawe package', () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-work-'));
  fs.mkdirSync(path.join(work, 'films/talk'), { recursive: true });
  const srt = path.join(work, 'talk.srt');
  fs.writeFileSync(srt, '1\n00:00:01,000 --> 00:00:02,000\nHello\n');
  const r = spawnSync(process.execPath, ['harness/media/footage-cli.mjs', 'captions', 'talk', '--from', srt], { encoding: 'utf8', env: { ...process.env, VAWE_WORK: work } });
  assert.equal(r.status, 0, r.stderr);
  assert.ok(fs.existsSync(path.join(work, 'films/talk/captions.json')));
});
