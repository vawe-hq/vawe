// `vawe batch <page> --data-dir <dir>`: one render of the page per *.json file in the directory.
import fs from 'node:fs';
import path from 'node:path';
import { render as renderOne } from '../api.mjs';
import { EXIT, ExitError } from '../lib/exit-codes.mjs';
import { dataKey, dataValue, DATA_ENV } from '../lib/page-params.mjs';
import { slotCount } from '../lib/render-slots.mjs';
import { parseArgs, UsageError } from './parse.mjs';
import { PAGE } from './helpers.mjs';

export const BATCH_VERB = {
  tier: 'served',
  name: 'batch',
  summary: 'one render of a page per *.json file in a directory, each file the page data; a failed row does not stop the rest',
  positional: [PAGE],
  flags: [
    { name: 'data-dir', type: 'path', help: 'a directory of *.json files; each is one --data, taken in sorted order' },
    { name: 'jobs', type: 'number', default: 1, help: 'renders at once, never more than the machine render slots (VAWE_RENDER_SLOTS, default 2)' },
    { name: 'final', type: 'bool', help: 'final renders (ship) instead of drafts; set VAWE_UNATTENDED=1' },
    { name: 'json', type: 'bool', help: 'one result line per file, then {summary, ok, total, failed, jobs}; the default is one text line per file' },
  ],
  example: 'vawe batch films/my-film/page.html --data-dir rows --jobs 2 --json',
  raw: true,
};

/** The data files of `dir`, sorted by name. */
export function dataFiles(dir) {
  let names;
  try { names = fs.readdirSync(dir); } catch (e) {
    throw new ExitError(EXIT.IO, `--data-dir ${dir}: ${e.code === 'ENOENT' ? 'no such directory' : e.message}`);
  }
  const files = names.filter((n) => n.endsWith('.json')).sort().map((n) => path.join(dir, n));
  if (!files.length) throw new UsageError(`--data-dir ${dir} holds no *.json file`, 'put one JSON file per video in the directory');
  return files;
}

// Two files with one canonical content share one output name, so two renders at once would write the same file.
const contentKey = (file) => {
  try { return dataKey({ [DATA_ENV]: dataValue(file) }); } catch { return file; }
};

/** The jobs that really run: the flag, at least 1, at most the render slots a final may take. */
export function effectiveJobs(requested, { final = false, env = process.env } = {}) {
  const slots = final ? Math.max(1, slotCount(env) - 1) : slotCount(env);
  return Math.max(1, Math.min(Math.floor(requested ?? 1), slots));
}

/** Renders every file with at most `jobs` at once and calls `onRow(row, index)` in file order as each row is ready. Resolves with the rows. */
export async function runRows(files, jobs, renderRow, onRow = () => {}) {
  const rows = new Array(files.length);
  let next = 0;
  let emitted = 0;
  const worker = async () => {
    while (next < files.length) {
      const i = next++;
      rows[i] = await renderRow(files[i]);
      while (emitted < files.length && rows[emitted]) onRow(rows[emitted], emitted++);
    }
  };
  await Promise.all(Array.from({ length: Math.min(jobs, files.length) }, worker));
  return rows;
}

/** The exit code of a batch: 0 when every row passed, the one code every failed row shares, else 1. */
export function batchCode(rows) {
  const codes = new Set(rows.filter((r) => !r.ok).map((r) => r.exitCode));
  if (!codes.size) return EXIT.OK;
  return codes.size === 1 ? [...codes][0] || EXIT.ERROR : EXIT.ERROR;
}

/**
 * Runs the batch verb for `argv`. Returns the exit code; never exits the process.
 * `render` replaces the real render, for tests.
 */
export async function runBatch(argv, { render = renderOne, out = (t) => console.log(t), err = (t) => console.error(t), env = process.env } = {}) {
  let values;
  let page;
  let files;
  try {
    const parsed = parseArgs(BATCH_VERB, argv);
    values = parsed.values;
    [page] = parsed.positional;
    if (!values['data-dir']) throw new UsageError('batch needs --data-dir <dir>', 'vawe batch <page> --data-dir rows');
    if (!fs.existsSync(page)) throw new ExitError(EXIT.IO, `no such page: ${page}`);
    files = dataFiles(values['data-dir']);
  } catch (e) {
    if (!(e instanceof ExitError)) throw e;
    err(e.fix ? `error: ${e.message}\nfix: ${e.fix}` : `vawe: ${e.message}`);
    return e.exitCode;
  }
  const final = Boolean(values.final);
  const jobs = effectiveJobs(values.jobs, { final, env });
  if (jobs < (values.jobs ?? 1)) err(`vawe: --jobs ${values.jobs} lowered to ${jobs}: the machine has ${slotCount(env)} render slots`);
  const first = new Map();
  const rowOf = async (file) => {
    const key = contentKey(file);
    if (!first.has(key)) first.set(key, { file, result: render({ page, data: file, final }) });
    const { file: original, result } = first.get(key);
    if (original !== file) err(`vawe: ${file} has the same content as ${original}: rendered once, one output for both rows`);
    return { data: file, ...(await result), ...(original !== file ? { duplicateOf: original } : {}) };
  };
  const show = (row) => out(values.json ? JSON.stringify(row) : `${row.ok ? 'ok    ' : 'FAILED'} ${path.basename(row.data)} ${row.ok ? row.out ?? '' : row.reason}`);
  const rows = await runRows(files, jobs, rowOf, show);
  const failed = rows.filter((r) => !r.ok).length;
  const code = batchCode(rows);
  const summary = { summary: true, ok: failed === 0, page, total: rows.length, failed, jobs, exitCode: code };
  out(values.json ? JSON.stringify(summary) : `vawe: batch ${failed ? `FAILED (${failed} of ${rows.length} failed)` : `ok (${rows.length} rendered)`}`);
  return code;
}
