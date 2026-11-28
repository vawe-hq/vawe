// harness/media/ref-study-css.mjs: print the :root literals of a measured reference. usage: node ref-study-css.mjs <ref-id> [refs dir]
import fs from 'node:fs';
import path from 'node:path';
import { refsDir } from '../lib/refs.mjs';
import { STUDY_FILE, studyCss } from '../lib/ref-study.mjs';

const [id, dir = refsDir()] = process.argv.slice(2);
const file = path.join(dir, 'spec', id ?? '', STUDY_FILE);
if (!id || !fs.existsSync(file)) {
  console.error(`no ${STUDY_FILE} for ${id ?? '<id>'}: run bin/vawe see ${id ?? '<id>'} --spec first`);
  process.exit(1);
}
console.log(studyCss(JSON.parse(fs.readFileSync(file, 'utf8'))));
