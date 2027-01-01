#!/usr/bin/env node
// `vawe gen`: a picture or a clip for a film from a service the person has a key for. Nothing is sent without --yes.
//   node harness/media/gen.mjs                                                   the services and which keys are set
//   node harness/media/gen.mjs image|video "<prompt>" --film <name> [--yes]      one file into films/<name>/assets/gen/
//   node harness/media/gen.mjs all --film <name> [--max n] [--yes]               each numbered line of films/<name>/pictures.md
// Exit 2 on a wrong argument or a missing key, 1 when a service or a network step fails.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { PROVIDERS, CHECKED } from '../lib/gen/providers.mjs';
import { GEN_DIR, sha256, requestHash, sniff, slug, freeName, nearestRatio, pageAspect, promptList, recordRow, creditsMarkdown, clean } from '../lib/gen/request.mjs';
import { client, poll, submit, GenError, LIMITS } from '../lib/gen/job.mjs';
import { writeFileAtomic } from '../lib/atomic-write.mjs';
import { withFileLock } from '../lib/file-lock.mjs';
import { addFootage, filmDirOf } from './footage.mjs';

const MAX_SOURCE = 10 * 1024 * 1024;
const env = process.env;
const usage = (message) => new GenError(message, { exit: 2 });
const keysOf = (p) => p.env.map((name) => env[name]?.trim()).filter(Boolean);
const ready = (p) => keysOf(p).length === p.env.length;
const need = (p) => p.env.filter((name) => !env[name]?.trim()).join(' and ');

function listServices() {
  console.log('service      makes              key variables (set: yes or no)');
  for (const [id, p] of Object.entries(PROVIDERS)) {
    const makes = p.video ? 'pictures, clips' : 'pictures';
    console.log(`${id.padEnd(12)} ${makes.padEnd(18)} ${p.env.map((n) => `${n}: ${env[n]?.trim() ? 'yes' : 'no'}`).join(', ')}`);
  }
  console.log(`\nModel names and request fields checked on ${CHECKED}.\nvawe gen image "<prompt>" --film <name> shows the request; --yes sends it.`);
}

function pickService(kind, named) {
  const able = Object.keys(PROVIDERS).filter((id) => PROVIDERS[id][kind]);
  if (named) {
    if (!PROVIDERS[named]) throw usage(`unknown service "${named}": ${Object.keys(PROVIDERS).join(', ')}`);
    if (!able.includes(named)) throw usage(`${named} makes no ${kind}; use ${able.join(', ')}`);
    if (!ready(PROVIDERS[named])) throw usage(`${named} needs a key: set ${need(PROVIDERS[named])}`);
    return named;
  }
  const withKey = able.filter((id) => ready(PROVIDERS[id]));
  if (withKey.length === 1) return withKey[0];
  if (withKey.length) throw usage(`keys are set for ${withKey.join(', ')}; name one with --service`);
  throw usage(`no key set for a ${kind}. Set one of:\n${able.map((id) => `  ${id}: ${PROVIDERS[id].env.join(' and ')}`).join('\n')}`);
}

function secondsFor(provider, service, asked) {
  const { min, max, only } = provider.video.seconds;
  const n = Number(asked ?? 5);
  const ok = Number.isInteger(n) && (only ? only.includes(n) : n >= min && n <= max);
  if (!ok) throw usage(`${service} clips are ${only ? only.join(' or ') : `${min} to ${max}`} whole seconds, not ${asked}`);
  return n;
}

function readSource(filmDir, from) {
  const file = [path.resolve(filmDir, from), path.resolve(from)].find((f) => fs.existsSync(f) && fs.statSync(f).isFile());
  if (!file) throw usage(`--from: no file ${from}`);
  if (fs.statSync(file).size > MAX_SOURCE) throw usage(`--from: ${from} is over ${MAX_SOURCE / 1048576} MB`);
  const bytes = fs.readFileSync(file);
  const type = sniff(bytes);
  if (!['png', 'jpg', 'webp'].includes(type?.ext)) throw usage(`--from takes a png, jpg or webp picture, not ${from}`);
  return { file, bytes, mime: type.mime, name: path.basename(file), sha: sha256(bytes) };
}

function aspectOf(filmDir, asked) {
  const page = path.join(filmDir, 'page.html');
  const aspect = asked ?? (fs.existsSync(page) ? pageAspect(fs.readFileSync(page, 'utf8')) : '16:9');
  const ratio = nearestRatio(aspect);
  if (!ratio) throw usage(`--aspect takes W:H, not ${aspect}`);
  return ratio;
}

/** Everything that says what would be sent. No network. */
function describe({ kind, prompt, filmDir, flags }) {
  const service = pickService(kind, flags.service);
  const provider = PROVIDERS[service];
  const source = flags.from ? readSource(filmDir, flags.from) : null;
  if (source && provider[kind].noFrom && !flags.model) throw usage(`the ${service} picture model takes no --from; name an edit model with --model, or another --service`);
  const model = flags.model ?? provider[kind].model(Boolean(source));
  if (!/^[a-z0-9][\w.-]*(\/[a-z0-9][\w.-]*)*$/i.test(model)) throw usage(`--model: "${model}" is not a model name`);
  const ratio = aspectOf(filmDir, flags.aspect);
  const seconds = kind === 'video' ? secondsFor(provider, service, flags.seconds) : undefined;
  const input = { kind, model, prompt, seconds, ratio };
  const held = source && (provider.inline ? provider.inline(source.mime, '<source>') : '<source>');
  const { path: route, body } = provider.request({ ...input, source: held });
  const hash = requestHash({ service, model, body, sourceSha: source?.sha });
  const settings = { aspect: ratio, ...(seconds ? { seconds } : {}), ...(source ? { from: source.name } : {}) };
  return { service, provider, source, input, route, body, hash, settings, name: flags.name ? slug(flags.name) : slug(prompt) };
}

function openRecord(filmDir) {
  const dir = path.join(filmDir, GEN_DIR);
  const read = (name, empty) => (fs.existsSync(path.join(dir, name)) ? JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8')) : empty);
  const write = (name, text) => { fs.mkdirSync(dir, { recursive: true }); writeFileAtomic(path.join(dir, name), text); };
  const rows = read('manifest.json', []);
  const pending = read('pending.json', {});
  return {
    dir, rows, pending,
    savePending: () => write('pending.json', `${JSON.stringify(pending, null, 2)}\n`),
    addRow(row) {
      rows.push(row);
      write('manifest.json', `${JSON.stringify(rows, null, 2)}\n`);
      write('CREDITS.md', creditsMarkdown(rows));
    },
    hit: (hash) => rows.findLast((r) => r.hash === hash && r.file === path.basename(r.file) && fs.existsSync(path.join(dir, r.file))),
  };
}

function showDryRun(plan, record, again) {
  const { service, provider, source, input, route, body, hash } = plan;
  if (!again && record.pending[hash]) return console.log(`a job for this request is already waiting (${service}); --yes picks it up without a second request`);
  const hit = !again && record.hit(hash);
  if (hit) return console.log(`already made: ${GEN_DIR}/${hit.file} (--again makes a new one)`);
  console.log(`service  ${provider.label}\nmodel    ${input.model}\nsends    POST ${new URL(route, provider.base).href}`);
  console.log(`input    ${JSON.stringify(body)}`);
  if (source) console.log(`file     ${source.file} (${Math.ceil(source.bytes.length / 1024)} KB), ${provider.upload ? 'uploaded to' : 'sent to'} ${provider.label}`);
  console.log(`price    no service gives an exact price before the call; see ${provider.pricing}`);
  console.log('nothing was sent. Add --yes to send it.');
}

function footageLine(filmDir, file) {
  const [clip] = addFootage(filmDir, [file]);
  return `in the page: <video src="footage/${path.basename(clip.file)}" muted> (${clip.seconds} s, ${clip.width}x${clip.height})`;
}

function useLine(filmDir, record, row) {
  const file = path.join(record.dir, row.file);
  return sniff(fs.readFileSync(file))?.kind === 'video' ? footageLine(filmDir, file) : `in the page: <img src="${GEN_DIR}/${row.file}">`;
}

async function fileBytes(http, got, kind) {
  return got.b64 ? Buffer.from(got.b64, 'base64') : http.download(got.url, LIMITS[kind]);
}

async function keep({ filmDir, record, entry, http, result }) {
  if (result.state !== 'done') {
    delete record.pending[entry.hash];
    record.savePending();
    throw new GenError(`${result.state === 'refused' ? 'refused for content' : 'the job failed'}: ${result.why}`);
  }
  const bytes = await fileBytes(http, result.files[0], entry.kind);
  const type = sniff(bytes);
  if (type?.kind !== entry.kind) throw new GenError(`what came back is not a ${entry.kind === 'image' ? 'picture' : 'clip'} (${bytes.length} bytes); nothing saved`);
  fs.mkdirSync(record.dir, { recursive: true });
  const file = freeName(entry.name, type.ext, (name) => fs.existsSync(path.join(record.dir, name)));
  fs.writeFileSync(path.join(record.dir, file), bytes, { flag: 'wx' });
  const row = recordRow({ file, bytes, entry, terms: PROVIDERS[entry.service].terms, date: new Date().toISOString() });
  record.addRow(row);
  delete record.pending[entry.hash];
  record.savePending();
  console.log(`wrote ${path.relative(process.cwd(), path.join(record.dir, file))}`);
  console.log(useLine(filmDir, record, row));
}

/** Sends the request of a pending entry, and keeps the entry only when the service may have taken it. */
async function send({ record, entry, http, request }) {
  try {
    return await submit(PROVIDERS[entry.service], http, request, entry.idem);
  } catch (e) {
    if (e.charged === false) delete record.pending[entry.hash];
    else if (!entry.idem) e.message += '\nthe service may have taken the request: check your account, then add --again';
    record.savePending();
    throw e;
  }
}

/** A job left on disk gives back only what the service said; the rest comes from this request, never from the file. */
const entryFor = ({ service, input, hash, settings, name }, left = {}) => ({ hash, service, kind: input.kind, model: input.model, prompt: input.prompt, settings, name, job: left.job, idem: left.idem, request: left.request });

async function startEntry(plan, record, http) {
  const { provider, source, input, hash } = plan;
  const sent = source && (provider.upload ? await provider.upload(http, source) : provider.inline(source.mime, source.bytes.toString('base64')));
  if (source && !sent) throw new GenError('the upload gave no address', { charged: false });
  const request = provider.request({ ...input, source: sent });
  const entry = entryFor(plan, provider.idempotent ? { idem: `vawe-${crypto.randomUUID()}`, request } : {});
  record.pending[hash] = entry;
  record.savePending();
  return { entry, request };
}

async function waitFor(plan, entry, http) {
  try {
    return await poll(plan.provider, http, entry.job, env);
  } catch (e) {
    e.message += '\nthe job is kept: the same command asks for it again; --again drops it and pays for a new one';
    throw e;
  }
}

/** Makes one file, or picks up the job an earlier run left. */
async function make(plan, filmDir, record, again) {
  const old = again ? undefined : record.pending[plan.hash];
  const hit = !again && !old && record.hit(plan.hash);
  if (hit) {
    console.log(`already made: ${GEN_DIR}/${hit.file}, nothing sent (--again makes a new one)`);
    console.log(useLine(filmDir, record, hit));
    return;
  }
  const http = client(plan.provider, keysOf(plan.provider), env);
  const { entry, request } = old ? { entry: entryFor(plan, old), request: old.request } : await startEntry(plan, record, http);
  if (!entry.job) {
    if (!request) throw new GenError('a run stopped while this request was on its way, so the service may have charged. Check your account, then add --again');
    const sent = await send({ record, entry, http, request });
    if (sent.result) return keep({ filmDir, record, entry, http, result: sent.result });
    entry.job = sent.job;
    record.pending[plan.hash] = entry;
    record.savePending();
  }
  console.log(`${plan.provider.label} job ${old ? 'picked up' : 'sent'}; waiting. A stopped run picks it up with the same command.`);
  await keep({ filmDir, record, entry, http, result: await waitFor(plan, entry, http) });
}

function one({ kind, prompt, filmDir, flags }) {
  const plan = describe({ kind, prompt, filmDir, flags });
  const record = openRecord(filmDir);
  if (!flags.yes) return showDryRun(plan, record, flags.again);
  fs.mkdirSync(record.dir, { recursive: true });
  return withFileLock(path.join(record.dir, '.lock'), () => make(plan, filmDir, openRecord(filmDir), flags.again), { waitMs: 20 * 60 * 1000 });
}

async function all(filmDir, flags) {
  const list = path.join(filmDir, 'pictures.md');
  if (!fs.existsSync(list)) throw usage(`no ${list}; write one numbered line for each picture: "1. a field at dawn"`);
  const prompts = promptList(fs.readFileSync(list, 'utf8'));
  if (!prompts.length) throw usage(`${list} has no numbered line`);
  const max = flags.max === undefined ? prompts.length : Number(flags.max);
  if (!Number.isInteger(max) || max < 0) throw usage(`--max takes a whole number, not ${flags.max}`);
  console.log(`${prompts.length} prompt(s) in pictures.md, at most ${max} new request(s)`);
  let sent = 0;
  for (const [i, prompt] of prompts.entries()) {
    console.log(`\n${i + 1}. ${prompt}`);
    const plan = describe({ kind: 'image', prompt, filmDir, flags });
    const record = openRecord(filmDir);
    const isNew = flags.again || (!record.hit(plan.hash) && !record.pending[plan.hash]);
    if (isNew && sent >= max) { console.log(`stopped by --max ${max}`); break; }
    if (isNew) sent++;
    await one({ kind: 'image', prompt, filmDir, flags: { ...flags, name: `picture-${String(i + 1).padStart(2, '0')}` } });
  }
}

const OPTIONS = { film: 'string', from: 'string', seconds: 'string', service: 'string', model: 'string', aspect: 'string', name: 'string', max: 'string', yes: 'boolean', again: 'boolean' };

function readArgs(argv) {
  try {
    return parseArgs({ args: argv, allowPositionals: true, options: Object.fromEntries(Object.entries(OPTIONS).map(([k, type]) => [k, { type }])) });
  } catch (e) { throw usage(e.message); }
}

async function main(argv) {
  const { values: flags, positionals: [kind, prompt, extra] } = readArgs(argv);
  if (!kind) return listServices();
  if (!['image', 'video', 'all'].includes(kind)) throw usage(`unknown kind "${kind}": image, video or all`);
  if (extra !== undefined || (kind === 'all' && prompt !== undefined)) throw usage(`unexpected argument "${extra ?? prompt}": quote the prompt`);
  if (kind !== 'all' && !prompt?.trim()) throw usage(`give the prompt: vawe gen ${kind} "<prompt>" --film <name>`);
  if (!flags.film) throw usage('name the film with --film <name>');
  const filmDir = filmDirOf(flags.film);
  if (!fs.existsSync(filmDir)) throw usage(`no film ${flags.film}; vawe new writes one`);
  return kind === 'all' ? all(filmDir, flags) : one({ kind, prompt, filmDir, flags });
}

main(process.argv.slice(2)).catch((e) => {
  const secrets = Object.values(PROVIDERS).flatMap(keysOf).filter((k) => k.length >= 4);
  console.error(`vawe gen: ${e.message.split('\n').map((line) => clean(line, secrets)).join('\n')}`);
  process.exit(e.exitCode ?? 1);
});
