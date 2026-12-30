#!/usr/bin/env node
// vawe-dev release-check [--published]: what must be true before a tag goes to GitHub, or, with --published, after the release is there.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { locateEngine, vaweVersion } from '../lib/engine-locate.mjs';
import { engineUrls } from '../lib/engine-install.mjs';
import { hasSecret, newestTag, notesProblems, packageProblems, removedCommands, tagProblems, versionProblems } from '../lib/release-rules.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const REPO = 'vawe-hq/vawe';
const SMOKE_TEMPLATE = 'stat-poster';
const TEXT_FILE = /\.(mjs|js|json|md|html|css|sh|toml|ya?ml|txt|swift|py)$/;
const PRINT_VERBS = 'import(process.argv[1]).then(({ VERBS }) => console.log(JSON.stringify(VERBS.map(({ name, flags }) => ({ name, flags: flags?.map((f) => ({ name: f.name, choices: f.choices })) })))))';

const version = vaweVersion();
const tag = `v${version}`;
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-release-'));

function run(command, args, { cwd = ROOT, env = process.env } = {}) {
  const r = spawnSync(command, args, { cwd, env, encoding: 'utf8', maxBuffer: 1 << 28 });
  if (r.status !== 0) throw new Error(`${command} ${args.join(' ')}: ${(r.error?.message ?? (r.stderr || r.stdout)).trim().split('\n').slice(-6).join('\n    ')}`);
  return r.stdout.trim();
}
const git = (...args) => run('git', args);
const succeeds = (command, args) => spawnSync(command, args, { cwd: ROOT }).status === 0;
const templates = () => fs.readdirSync(path.join(ROOT, 'templates')).filter((id) => fs.existsSync(path.join(ROOT, 'templates', id, 'template.json')));
const verbsOf = (dir) => JSON.parse(run(process.execPath, ['--input-type=module', '-e', PRINT_VERBS, path.join(dir, 'harness/cli/verbs.mjs')]));

function pack(spec, name) {
  const dir = path.join(work, name);
  fs.mkdirSync(dir);
  const [info] = JSON.parse(run('npm', ['pack', spec, '--json', '--pack-destination', dir]));
  run('tar', ['-xzf', info.filename, '-C', dir], { cwd: dir });
  return { ...info, tgz: path.join(dir, info.filename), dir: path.join(dir, 'package') };
}

function treeProblems() {
  const changed = git('status', '--porcelain');
  return changed ? [`not committed:\n    ${changed.split('\n').slice(0, 8).join('\n    ')}`] : [];
}

function mainProblems() {
  git('fetch', '--quiet', 'origin', 'main');
  return succeeds('git', ['merge-base', '--is-ancestor', 'origin/main', 'HEAD']) ? [] : ['main on GitHub has commits that are not here: run git rebase origin/main'];
}

const remoteTags = () => git('ls-remote', '--tags', '--refs', 'origin').split('\n').filter(Boolean).map((line) => line.split('refs/tags/')[1]);

/** The code of a tag on GitHub, in a folder of its own. */
function codeOf(tagName) {
  const dir = path.join(work, 'published');
  const archive = `${dir}.tar`;
  fs.mkdirSync(dir);
  git('fetch', '--quiet', 'origin', `refs/tags/${tagName}`);
  git('archive', '--output', archive, 'FETCH_HEAD', 'package.json', 'core', 'harness');
  run('tar', ['-xf', archive, '-C', dir]);
  return dir;
}

function numberProblems() {
  run(process.execPath, ['engine/packaging/version.mjs', '--check']);
  const previous = newestTag(remoteTags(), tag);
  if (!previous) return [];
  return versionProblems({ published: previous.slice(1), next: version, removed: removedCommands(verbsOf(codeOf(previous)), verbsOf(ROOT)) });
}

function tagIsRight() {
  const tagCommit = succeeds('git', ['rev-parse', '--quiet', '--verify', `refs/tags/${tag}`]) ? git('rev-list', '-n', '1', tag) : null;
  return tagProblems({ tag, tagCommit, head: git('rev-parse', 'HEAD'), remoteTags: remoteTags() });
}

function notesAreRight() {
  const file = `docs/releases/${tag}.md`;
  const at = path.join(ROOT, file);
  return notesProblems({ file, text: fs.existsSync(at) ? fs.readFileSync(at, 'utf8') : null, tag, templates: templates().length });
}

let packed;
function packageIsRight() {
  packed = pack(ROOT, 'next');
  const secrets = packed.files.filter((f) => TEXT_FILE.test(f.path) && hasSecret(fs.readFileSync(path.join(packed.dir, f.path), 'utf8')));
  return [...packageProblems({ files: packed.files, size: packed.size, templates: templates() }), ...secrets.map((f) => `${f.path} holds a key or a token`)];
}

/** Installs `spec` in an empty folder, starts a film from a template and draws one frame of it. */
function installProblems(spec, env) {
  const cwd = fs.mkdtempSync(path.join(work, 'install-'));
  const options = { cwd, env };
  fs.writeFileSync(path.join(cwd, 'package.json'), '{ "private": true }\n');
  run('npm', ['install', spec, '--no-audit', '--no-fund'], options);
  const installed = run('npx', ['vawe', '--version'], options);
  if (installed !== version) return [`vawe --version prints ${installed}`];
  run('npx', ['vawe', 'new', 'smoke', '--template', SMOKE_TEMPLATE], options);
  run('npx', ['vawe', 'frame', 'films/smoke/page.html', '--at', '3'], options);
  return fs.readdirSync(path.join(cwd, 'node_modules')).filter((d) => /puppeteer|playwright|chrom/.test(d)).map((d) => `the install brings ${d}`);
}

function installHere() {
  const { bin } = locateEngine();
  if (!bin) return ['no vawe-engine here to draw with: run make engine'];
  return installProblems(packed.tgz, { ...process.env, VAWE_ENGINE_BIN: bin });
}

async function filesAreThere() {
  const urls = engineUrls(version).flatMap((url) => [url, `${url}.sha256`]);
  const answers = await Promise.all(urls.map(async (url) => ({ url, status: (await fetch(url, { method: 'HEAD' })).status })));
  return answers.filter((a) => a.status !== 200).map((a) => `${a.url} answers ${a.status}`);
}

function installFromGitHub() {
  const env = { ...process.env, VAWE_ENGINE_CACHE: path.join(work, 'engine-cache') };
  delete env.VAWE_ENGINE_BIN;
  return installProblems(`github:${REPO}#${tag}`, env);
}

const BEFORE = [
  ['all work is committed', treeProblems],
  ['this branch has all of main', mainProblems],
  ['the version number is right', numberProblems],
  ['the tag is new and on the newest commit', tagIsRight],
  ['the release notes are right', notesAreRight],
  ['the package holds the right files', packageIsRight],
  ['a new user can install it and draw a frame', installHere],
];
const AFTER = [
  ['the engine files for every computer are there', filesAreThere],
  ['a new user can install it from GitHub and draw a frame', installFromGitHub],
];

async function problemsOf(check) {
  try { return await check(); } catch (e) { return [e.message]; }
}

const published = process.argv.includes('--published');
console.log(`release-check ${tag}${published ? ' on GitHub' : ''}`);
let failed = 0;
for (const [name, check] of published ? AFTER : BEFORE) {
  const problems = await problemsOf(check);
  if (problems.length) failed += 1;
  console.log(`${problems.length ? 'FAIL' : 'ok  '} ${name}${problems.map((p) => `\n  - ${p}`).join('')}`);
}
fs.rmSync(work, { recursive: true, force: true });
console.log(failed ? `\n${failed} check(s) failed: do not release` : '\nall checks passed');
process.exit(failed ? 1 : 0);
