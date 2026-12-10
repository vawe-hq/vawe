// The prompt and the file names of `vawe critique --fresh`. The prompt text itself is owned by skills/vawe-critique/SKILL.md.
import fs from 'node:fs';
import path from 'node:path';

const PROMPT_RE = /"(You are the critic\..*?end with the REJECT or PASS line\.)"/s;
const VERDICT_RE = /^(REJECT|PASS)\b/;

/** The quoted critic prompt of the skill, or null when the section no longer holds it. */
export const criticTemplate = (skillText) => PROMPT_RE.exec(skillText)?.[1].replace(/\s+/g, ' ') ?? null;

// A session's reply can end with an "Insight" block (a title rule, notes, a closing rule) after the critique: it is not part of it.
const INSIGHT_OPEN = /^[`*\s]*[★✦◆]?\s*Insight\b/;

/** The REJECT or PASS line a critique ends with, not counting a trailing Insight block, or null. */
export function verdictLine(text) {
  const lines = String(text).split('\n').map((l) => l.trim().replace(/^[`*]+|[`*]+$/g, '')).filter(Boolean);
  const insight = lines.findLastIndex((l) => INSIGHT_OPEN.test(l));
  const last = (insight > 0 ? lines.slice(0, insight) : lines).at(-1);
  return last && VERDICT_RE.test(last) ? last : null;
}

const FINDING_OPEN = /^\s*(\d+)\.\s+\[\d+(?:\.\d+)?\s*s/;
const FILE_LINE = /[\w./-]+\.(?:html|css|m?js|json|md):\d+/;

/** The numbers of the findings (a numbered line that opens with a second, as in `1. [3.2s, frame 96]`) whose own lines name no file and line. */
export function findingsWithoutFile(text) {
  const blocks = [];
  for (const line of String(text).split('\n')) {
    const open = FINDING_OPEN.exec(line);
    if (open) blocks.push({ n: Number(open[1]), text: line });
    else if (blocks.length && !/^(REJECT|PASS)\b/.test(line.trim())) blocks.at(-1).text += `\n${line}`;
  }
  return blocks.filter((b) => !FILE_LINE.test(b.text)).map((b) => b.n);
}

const critiqueNumber = (film, name) => Number(new RegExp(`^${film}\\.critique-(\\d+)\\.md$`).exec(name)?.[1] ?? 0);

/** The critique files of a film in `outDir`, as { next, previous }: the path to write and the newest existing one (or null). */
export function critiqueFiles(outDir, film) {
  const numbers = fs.existsSync(outDir) ? fs.readdirSync(outDir).map((n) => critiqueNumber(film, n)).filter(Boolean) : [];
  const at = (n) => path.join(outDir, `${film}.critique-${n}.md`);
  const top = Math.max(0, ...numbers);
  return { next: at(top + 1), previous: top ? at(top) : null };
}

/** Writes `text` to the first critique file that does not exist yet and returns its path: a run that started earlier may have taken the number `critiqueFiles` gave. */
export function writeCritique(outDir, film, text) {
  fs.mkdirSync(outDir, { recursive: true });
  for (;;) {
    const file = critiqueFiles(outDir, film).next;
    try { fs.writeFileSync(file, text, { flag: 'wx' }); return file; } catch (e) { if (e.code !== 'EEXIST') throw e; }
  }
}

/** The whole prompt: the skill's critic prompt, then the inputs and how to answer. `inputs` is { page, mp4, ref, brief, previous, images, technique } (a missing one is "none"; `technique` is the brief's Technique lines, harness/lib/technique.mjs). */
export function criticPrompt(template, { page, mp4, ref, brief, previous, images, technique = [] }) {
  const none = (v) => v || 'none';
  return `${template}

Inputs. Open them with the Read tool; you have no other tool.
- Film page: ${page}
- Rendered draft: ${none(mp4)} (a video: judge it through the images below)
- Reference: ${none(ref)}
- Brief: ${none(brief)}
- Previous critique: ${none(previous)}${previous ? ' (check each finding was fixed, not moved)' : ''}
- Views of this draft (Read every one at full size):
${images.length ? images.map((p) => `  ${p}`).join('\n') : '  none were written'}
${technique.length ? `\n${technique.join('\n')}\n` : ''}
Reply with the whole critique as Markdown, one finding per line with a second, a frame and a file with line. The last line is exactly the REJECT or PASS line.`;
}
