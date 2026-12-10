import test from 'node:test';
import assert from 'node:assert/strict';
import { techniqueProblem, techniqueRows, techniqueLines, pageTechniques } from '../../harness/lib/technique.mjs';

const HEAD = '## Technique\n\nintro\n\n| world or look | the look needs | candidates | chosen | why | what the others miss |\n|---|---|---|---|---|---|\n';
const PLACEHOLDER = '| [s1] | [additive light, grain] | [Canvas 2D; GPU shaders] | [GPU shaders] | [additive light: ...] | [Canvas 2D: ...] |\n';
const GOOD = '| s1 | additive light, grain | Canvas 2D; GPU shaders with HDR post | GPU shaders with HDR post | additive light: summed in float and tonemapped; grain: hash of pixel and frame | Canvas 2D: clips at 1, glows never burn white |\n';
const brief = (rows) => `# f\n\n${HEAD}${rows}\n## Design system and kit\n\nx\n`;

test('a brief with no Technique section, or only the placeholder row, is not decided', () => {
  assert.match(techniqueProblem('# f\n\n## Look\n'), /no "## Technique" section/);
  assert.match(techniqueProblem(brief(PLACEHOLDER)), /no filled row/);
});

test('a decided row passes and parses into its cells', () => {
  assert.equal(techniqueProblem(brief(GOOD)), null);
  const [row] = techniqueRows(brief(GOOD));
  assert.deepEqual(row.needs, ['additive light', 'grain']);
  assert.equal(row.candidates.length, 2);
  assert.equal(row.chosen, 'GPU shaders with HDR post');
});

test('one candidate, or two that name nothing from the menu, is refused', () => {
  const one = GOOD.replace('Canvas 2D; GPU shaders with HDR post', 'GPU shaders with HDR post');
  assert.match(techniqueProblem(brief(one)), /names 1 candidate technique\(s\) from the menu; name 2 or more/);
  const vague = GOOD.replace('Canvas 2D; GPU shaders with HDR post', 'something; another thing');
  assert.match(techniqueProblem(brief(vague)), /names 0 candidate/);
});

test('a need with no "need: reason" in why is refused by name', () => {
  const noGrain = GOOD.replace('; grain: hash of pixel and frame', '');
  assert.match(techniqueProblem(brief(noGrain)), /no reason for the need "grain"/);
  const prose = GOOD.replace('additive light: summed in float and tonemapped; grain: hash of pixel and frame', 'it looks better');
  assert.match(techniqueProblem(brief(prose)), /no reason for the need "additive light"/);
});

test('a pick off the menu, or an empty miss cell, is refused', () => {
  assert.match(techniqueProblem(brief(GOOD.replace('| GPU shaders with HDR post | additive', '| magic | additive'))), /picks "magic"/);
  assert.match(techniqueProblem(brief(GOOD.replace('Canvas 2D: clips at 1, glows never burn white', ''))), /empty or \[placeholder\] cell/);
});

test('a waived section is decided', () => {
  assert.equal(techniqueProblem(`${HEAD}${PLACEHOLDER}\nWaived: one CSS title card, no light\n`), null);
});

test('the judge lines name the pick, its needs, and a pick the page code never uses', () => {
  const canvasPage = '<canvas></canvas><script>c.getContext("2d")</script>';
  const lines = techniqueLines(brief(GOOD), canvasPage);
  assert.match(lines[0], /^Technique decided in the brief/);
  assert.match(lines[1], /s1: picked GPU shaders with HDR post for additive light, grain; rejected: Canvas 2D/);
  assert.match(lines[1], /The page code shows no shaders/);
  assert.equal(lines.at(-1), '- the page code shows: canvas-2d');
  assert.deepEqual(techniqueLines(brief(PLACEHOLDER)), []);
});

test('pageTechniques reads the menu from page code', () => {
  assert.deepEqual(pageTechniques('<svg></svg><script>gl = c.getContext("webgl2")</script>'), ['css-svg', 'shaders']);
  assert.deepEqual(pageTechniques("import * as THREE from '/core/three/index.js'"), ['three']);
});
