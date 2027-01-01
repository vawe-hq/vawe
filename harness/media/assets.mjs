#!/usr/bin/env node
// `vawe check assets`: free images and sounds from the web for a film, with the licence kept.
//   node harness/media/assets.mjs --search "<words>" [--kind image|audio] [--n 8] [--source wikimedia]       list hits (a source such as wikimedia gives full-size files, others often stop at 1024 px) (CC0, public domain, CC BY only)
//   node harness/media/assets.mjs --get <id> --film films/<name> [--kind image|audio] [--query "<words>"]   download into films/<name>/assets/web/, add a manifest row and CREDITS.md
//   node harness/media/assets.mjs <page.html>                                           audit: files the page uses, unlisted, missing, unused, credit due
// Source: Openverse (no key). Exit 2 on a wrong argument, 1 when a network step fails.
import fs from 'node:fs';
import path from 'node:path';
import { imageSize, sizeNote, searchUrl, itemUrl, hitOf, hitsOf, hitLine, safeUrl, fileName, manifestRow, mergeManifest, creditsMarkdown, auditPage, MANIFEST, ASSET_DIR, MAX_BYTES } from '../lib/web-assets.mjs';
import { GEN_DIR } from '../lib/gen/request.mjs';

const arg = (k) => { const i = process.argv.indexOf(k); return i >= 0 ? process.argv[i + 1] : null; };
const die = (m, code = 1) => { console.error(`vawe check assets: ${m}`); process.exit(code); };
const kind = arg('--kind') ?? 'image';

async function getJson(url) {
  const res = await fetch(url, { headers: { 'User-Agent': 'vawe-assets' }, signal: AbortSignal.timeout(30000) });
  if (!res.ok) die(`${new URL(url).host} answered ${res.status}`);
  return res.json();
}

async function search() {
  const hits = hitsOf(await getJson(searchUrl(kind, arg('--search'), Number(arg('--n') ?? 8), arg('--source') ?? '')));
  if (!hits.length) die(`no free ${kind} for "${arg('--search')}"; try other words`);
  console.log(hits.map(hitLine).join('\n'));
  console.log(`next: node harness/media/assets.mjs --get <id> --kind ${kind} --film films/<name>`);
}

// Wikimedia answers 429 to a quick run of downloads; wait as long as it asks (or 5, 15 s) and try again.
async function download(url) {
  for (let attempt = 1; ; attempt++) {
    const res = await fetch(url, { headers: { 'User-Agent': 'vawe-assets' }, signal: AbortSignal.timeout(120000) });
    if (res.status !== 429 || attempt === 3) return res;
    const asked = Number(res.headers.get('retry-after'));
    await new Promise((r) => setTimeout(r, (asked > 0 && asked <= 60 ? asked : attempt * 5 + (attempt - 1) * 5) * 1000));
  }
}

async function get() {
  const film = arg('--film') ?? die('--get needs --film films/<name>', 2);
  const hit = hitOf(await getJson(itemUrl(kind, arg('--get')))) ?? die('that item is not CC0, public domain or CC BY');
  const res = await download(safeUrl(hit.url));
  if (!res.ok) die(`download answered ${res.status}`);
  const buf = Buffer.from(await res.arrayBuffer());
  if (buf.length > MAX_BYTES) die(`file is ${(buf.length / 1048576).toFixed(0)} MB, over the ${MAX_BYTES / 1048576} MB limit`);
  const dir = path.join(path.resolve(film), ASSET_DIR);
  fs.mkdirSync(dir, { recursive: true });
  const file = fileName(hit, res.headers.get('content-type'));
  fs.writeFileSync(path.join(dir, file), buf);
  const manifestPath = path.join(dir, MANIFEST);
  const rows = fs.existsSync(manifestPath) ? JSON.parse(fs.readFileSync(manifestPath, 'utf8')) : [];
  const merged = mergeManifest(rows, manifestRow(hit, file, buf, arg('--query') ?? ''));
  fs.writeFileSync(manifestPath, `${JSON.stringify(merged, null, 2)}\n`);
  fs.writeFileSync(path.join(dir, 'CREDITS.md'), creditsMarkdown(merged));
  console.log(`${path.join(film, ASSET_DIR, file)}  ${hit.license.toUpperCase()}  "${hit.title}" by ${hit.creator}\nuse it in the page as assets/web/${file}`);
  const note = kind === 'image' ? sizeNote(hit, imageSize(buf)) : null;
  if (note) console.log(`~ ${note}`);
}

function auditDir(page, sub) {
  const dir = path.join(path.dirname(path.resolve(page)), sub);
  const manifestPath = path.join(dir, MANIFEST);
  const rows = fs.existsSync(manifestPath) ? JSON.parse(fs.readFileSync(manifestPath, 'utf8')) : [];
  const disk = fs.existsSync(dir) ? fs.readdirSync(dir) : [];
  return auditPage(fs.readFileSync(page, 'utf8'), rows, disk, sub);
}

const problems = (a) => [['not in manifest.json', a.unlisted], ['named but not on disk', a.missing]].filter(([, list]) => list.length);

function audit(page) {
  const a = auditDir(page, ASSET_DIR);
  const gen = auditDir(page, GEN_DIR);
  console.log(`web assets: ${a.used.length} used, ${a.media} image or video tag(s) in the page`);
  if (gen.used.length) console.log(`generated media: ${gen.used.length} used (${GEN_DIR}/CREDITS.md says which service made each)`);
  const bad = [...problems(a), ...problems(gen)];
  for (const [label, list] of bad) console.log(`✗ ${label}: ${list.join(', ')}`);
  if (a.unused.length) console.log(`~ downloaded but not used: ${a.unused.join(', ')}`);
  if (a.needsCredit.length) console.log(`~ CC BY credit due for ${a.needsCredit.join(', ')}: show assets/web/CREDITS.md with the film`);
  if (!a.media) console.log('~ no picture or clip in the page: if the subject is a real thing, search for one (node harness/media/assets.mjs --search "<words>")');
  process.exit(bad.length ? 1 : 0);
}

const first = process.argv[2];
if (arg('--search')) await search();
else if (arg('--get')) await get();
else if (first && !first.startsWith('--')) audit(first);
else die('usage: --search "<words>" [--kind image|audio] | --get <id> --film films/<name> | <page.html>', 2);
