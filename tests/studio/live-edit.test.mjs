import test from 'node:test';
import assert from 'node:assert/strict';
import { mergeEdits, planTiming, applyTimingLive, applyOffsetLive, whyReadOnly } from '../../studio/ui/live-edit.js';
import { applyEdits, parsePage } from '../../studio/page-source.mjs';
import { setCssTiming, setAnimateOption, setAnimateOffset, moveCssStop } from '../../studio/ui/page-edit.js';

const fakeEffect = (timing, keyframes = []) => ({
  timing: { ...timing }, kf: keyframes.map((k) => ({ ...k })),
  updateTiming(p) { Object.assign(this.timing, p); },
  getKeyframes() { return this.kf.map((k) => ({ ...k, computedOffset: k.offset })); },
  setKeyframes(k) { this.kf = k.map((x) => ({ ...x })); },
});

const row = (id, o = {}) => ({
  id, source: o.source ?? '@keyframes rise', animation: { effect: o.effect ?? fakeEffect({ delay: 0, duration: 600 }) },
  span: o.span ?? [0, 0.6], keys: o.keys ?? [{ t: 0 }, { t: 0.6 }],
  timing: { delay: { value: o.delay ?? 0, set: o.setDelay }, duration: { value: o.duration ?? 0.6, set: o.setDur }, easing: { value: 'linear', set: o.setEase } },
});

test('a timing change goes to the live animation and moves the row, its span and its keys', () => {
  const r = row('a', { delay: 0.2, span: [0.2, 0.8], keys: [{ t: 0.2 }, { t: 0.5 }, { t: 0.8 }] });
  applyTimingLive([r], { delay: 1, duration: 1.2 });
  assert.deepEqual(r.animation.effect.timing, { delay: 1000, duration: 1200 });
  assert.deepEqual(r.span.map((v) => +v.toFixed(3)), [1, 2.2]);
  assert.deepEqual(r.keys.map((k) => +k.t.toFixed(3)), [1, 1.6, 2.2]);
});

test('a keyframe moves between its neighbours, never past them', () => {
  const effect = fakeEffect({ delay: 0, duration: 1000 }, [{ offset: 0, computedOffset: 0, opacity: 0 }, { offset: 0.5, computedOffset: 0.5, opacity: 1 }, { offset: 1, computedOffset: 1, opacity: 0 }]);
  const r = row('b', { effect, source: 'element.animate at line 3', duration: 1, span: [0, 1], keys: [{ t: 0 }, { t: 0.5 }, { t: 1 }] });
  assert.equal(applyOffsetLive(r, 1, 0.7), 0.7);
  assert.equal(effect.kf[1].offset, 0.7);
  assert.equal(effect.kf[1].opacity, 1);
  assert.ok(!('computedOffset' in effect.kf[1]));
  assert.equal(applyOffsetLive(r, 1, 3), 1);
  assert.equal(r.keys[1].t, 1);
});

test('rows that read the same literal come back together, and a field with no literal says why', () => {
  const set = () => [{ start: 10, end: 14, expect: '0.4s', text: '0.5s' }];
  const a = row('a', { setDelay: set }), b = row('b', { setDelay: set }), c = row('c', { setDelay: () => [{ start: 30, end: 33, expect: '1s', text: '2s' }] });
  assert.deepEqual(planTiming([a, b, c], a, 'delay', 0.5).rows.map((r) => r.id), ['a', 'b']);
  const lone = row('d', { source: 'computed, no literal found' });
  assert.match(planTiming([lone], lone, 'duration', 1).error, /computed in the page script/);
  assert.match(whyReadOnly(row('e', { source: 'element.animate at line 9' }), 'delay'), /element\.animate/);
});

test('mergeEdits drops a repeated edit and refuses two different ones on one range', () => {
  const e = { start: 1, end: 3, expect: 'ab', text: 'cd' };
  assert.deepEqual(mergeEdits([[e], [{ ...e }]]).edits, [e]);
  assert.match(mergeEdits([[e], [{ ...e, text: 'zz' }]]).error, /same text range/);
});

test('source write-back round trip: CSS and animate() edits change only their literals and keep the formatting', () => {
  const page = `<style>
  @keyframes rise { 0% { opacity: 0 } 60% { opacity: 1 } 100% { opacity: 1 } }
  h1   {  animation: rise 0.6s ease-out both 0.4s;  }
</style>
<script>
  el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 800, delay: 100, easing: 'ease' });
</script>`;
  const model = parsePage(page);
  const rule = model.animRules[0];
  const css = applyEdits(page, [...setCssTiming(rule, 'delay', 1.25), ...setCssTiming(rule, 'duration', 0.9)]);
  assert.equal(css, page.replace('0.6s ease-out both 0.4s', '0.9s ease-out both 1.25s'));
  const stop = model.keyframes[0].stops[1].tokens[0];
  assert.equal(applyEdits(page, moveCssStop(stop, 0.75)), page.replace('60%', '75%'));
  const call = model.animates[0];
  const js = applyEdits(page, [...setAnimateOption(call, 'delay', 250), ...setAnimateOption(call, 'duration', 500)]);
  assert.equal(js, page.replace('duration: 800, delay: 100', 'duration: 500, delay: 250'));
  const off = applyEdits(page, setAnimateOffset(call.keyframes[1], 0.4));
  assert.match(off, /\{ offset: 0\.4, opacity: 1 \}|opacity: 1,? ?offset|offset: 0\.4/);
  assert.equal(parsePage(off).animates[0].keyframes[1].offset.text, '0.4');
});

test('an element.animate call with a computed option is not a write target', async () => {
  const { animateCallOf } = await import('../../studio/ui/page-model.js');
  const call = (dur, delay, n = 2) => ({ keyframes: Array(n).fill({}), options: { duration: dur, delay } });
  const lit = (num) => ({ num });
  const timing = { duration: 1000, delay: 500 };
  const exact = call(lit(1000), lit(500));
  assert.equal(animateCallOf([call(lit(1000), { num: null }), exact], 2, timing), exact);
  assert.equal(animateCallOf([call(lit(1000), { num: null }), call(lit(1000), { num: null })], 2, timing), null);
  assert.equal(animateCallOf([call(lit(1000), { num: null })], 2, timing).options.delay.num, null);
});
