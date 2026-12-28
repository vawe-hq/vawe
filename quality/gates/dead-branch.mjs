// A ternary whose two arms are the same text, `cond ? X : X`: valid, deterministic, and it decides nothing.
//
//   node quality/gates/dead-branch.mjs   ·   vawe-dev check dead-branch
//
// An arm with a nested ternary, an object, a line break or a backslash (a regex) is skipped, not guessed at.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { gateFindings } from '../../harness/lib/findings.mjs';
import { isMain } from '../../harness/lib/is-main.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const SKIP = /(^|\/)(node_modules|vendor|out|tests)\/|quality\/gates\/dead-branch\.mjs$/;
const TERNARY = /(?<!\?)\?(?![?.])\s*([^?:;{}\\]{1,90}?)\s*:\s*([^?:;{},)\n\\]{1,90})(?!\?)/g;

const norm = (s) => s.trim().replace(/\s+/g, ' ');
const count = (s, ch) => s.split(ch).length - 1;
const balanced = (s) => ["'", '"', '`'].every((q) => count(s, q) % 2 === 0) && count(s, '(') === count(s, ')');

/** The arm of each ternary in `line` that has the same text on both sides. */
export function sameArms(line) {
  if (/^\s*(\/\/|\*)/.test(line)) return [];
  return [...line.matchAll(TERNARY)].map((m) => [norm(m[1]), norm(m[2])])
    .filter(([a, b]) => a && a === b && balanced(a)).map(([a]) => a);
}

function main() {
  const files = execFileSync('git', ['ls-files', '*.js', '*.mjs'], { cwd: ROOT, encoding: 'utf8' }).split('\n')
    .filter((f) => f && !SKIP.test(f) && fs.existsSync(path.join(ROOT, f)));
  const f = gateFindings({ line: (r) => `✗ ${r.at}  both arms are \`${r.arm}\`\n    ${r.summary}` });
  for (const file of files) {
    fs.readFileSync(path.join(ROOT, file), 'utf8').split('\n').forEach((line, i) => {
      for (const arm of sameArms(line)) f.fail('identical-arms', norm(line).slice(0, 100), { at: `${file}:${i + 1}`, arm });
    });
  }
  f.emit();
  if (!f.records.length) console.log(`✓ dead-branch: no ternary in ${files.length} files has two equal arms`);
  return f.records.length ? 1 : 0;
}

if (isMain(import.meta.url)) process.exit(main());
