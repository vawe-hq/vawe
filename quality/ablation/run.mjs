// Runs the ablation. usage: node run.mjs <conditions.json> <results.json> [replicates=3] [prompt=title-sting] [parallel=2]
// Each session is one headless `claude -p` in the condition's checkout (harness-bench runOne), then the objective probe.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { runOne, loadPrompts } from '../../harness/dev/harness-bench.mjs';
import { probe } from './probe.mjs';

const WORDS = { 'title-sting': ['Ember'], 'product-ui': ['share'], 'kinetic-type': ['lunch'] };

function docsOf(dir) {
  const files = execFileSync('git', ['ls-files', '*.md', '*.mdc'], { cwd: dir, encoding: 'utf8' }).split('\n').filter(Boolean);
  return files.filter((f) => !/^(site|films|templates|tests|quality)\//.test(f));
}

function opened(stream) {
  const reads = [];
  for (const line of stream.split('\n')) {
    if (!line.includes('"tool_use"')) continue;
    try {
      for (const b of JSON.parse(line).message?.content ?? []) {
        if (b.type !== 'tool_use') continue;
        if (b.name === 'Read') reads.push(b.input.file_path ?? '');
        else if (b.name === 'Bash') reads.push(b.input.command ?? '');
        else if (b.name === 'Skill') reads.push(`skills/${b.input.skill}/SKILL.md`);
      }
    } catch { /* skip a torn line */ }
  }
  return reads;
}

export const docsRead = (docs, stream) => {
  const hay = opened(stream);
  return docs.filter((d) => hay.some((h) => h.includes(d)));
};

async function one(cond, prompt, rep, docs) {
  const t = await runOne(prompt, { model: 'sonnet', root: cond.dir });
  const streamFile = path.join(cond.dir, 'out', `${t.film}.bench-stream.jsonl`);
  const stream = fs.existsSync(streamFile) ? fs.readFileSync(streamFile, 'utf8') : '';
  const p = probe(cond.dir, t.film, WORDS[prompt.id] ?? [], streamFile);
  return { condition: cond.id, rep, film: t.film, score: p.score, parts: p.parts, pageCheckRaw: p.pageCheckRaw, docsRead: docsRead(docs, stream), turns: t.turns, costUsd: t.costUsd, output: t.output, wallS: t.wallS };
}

async function pool(jobs, size) {
  let next = 0;
  await Promise.all(Array.from({ length: size }, async () => {
    while (next < jobs.length) await jobs[next++]();
  }));
}

const [condFile, resultsFile, reps = '3', promptId = 'title-sting', par = '2'] = process.argv.slice(2);
const conds = JSON.parse(fs.readFileSync(condFile, 'utf8'));
const prompt = loadPrompts().find((p) => p.id === promptId);
const docs = docsOf(conds.find((c) => c.id === 'A').dir);
const results = [];
const jobs = [];
for (let r = 1; r <= Number(reps); r++) {
  for (const c of conds.filter((x) => !process.env.ONLY || process.env.ONLY.split(',').includes(x.id))) {
    jobs.push(async () => {
      const row = await one(c, prompt, r, docs);
      results.push(row);
      fs.writeFileSync(resultsFile, JSON.stringify(results, null, 1));
      console.log(c.id, r, row.score);
    });
  }
}
await pool(jobs, Number(par));
