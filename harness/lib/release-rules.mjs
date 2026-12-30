// The rules of `vawe-dev release-check`. Each takes facts and returns the problems it found, one text each.
const FILE_LIMIT = 5e6;
const PACKAGE_LIMIT = 30e6;
const PRIVATE_FILE = /(^|\/)(\.env[^/]*|\.npmrc|id_(rsa|ed25519)|[^/]+\.(pem|p12|key))$|(^|\/)node_modules\/|^engine\/|^films\/(?!examples\/)/;
const SECRET = /-----BEGIN [A-Z ]*PRIVATE KEY-----|\bsk-ant-[\w-]{20,}|\bgh[pousr]_\w{36}\b|\bgithub_pat_\w{40,}|\bnpm_[A-Za-z0-9]{36}\b|\bAKIA[0-9A-Z]{16}\b/;

const parts = (version) => version.split('-')[0].split('.').map(Number);
const newer = (a, b) => {
  const [x, y] = [parts(a), parts(b)];
  const at = x.findIndex((n, i) => n !== y[i]);
  return at >= 0 && x[at] > y[at];
};

/** The commands, flags and choices of `before` that `after` does not have, as a person types them. Both are lists of { name, flags: [{ name, choices }] }. */
export function removedCommands(before, after) {
  const now = new Map(after.map((v) => [v.name, new Map((v.flags ?? []).map((f) => [f.name, f]))]));
  return before.flatMap((verb) => {
    const flags = now.get(verb.name);
    if (!flags) return [`vawe ${verb.name}`];
    return (verb.flags ?? []).flatMap((flag) => {
      const kept = flags.get(flag.name);
      if (!kept) return [`vawe ${verb.name} --${flag.name}`];
      if (!kept.choices) return [];
      return (flag.choices ?? []).filter((c) => !kept.choices.includes(c)).map((c) => `vawe ${verb.name} --${flag.name} ${c}`);
    });
  });
}

export const isBeta = (version) => parts(version)[0] === 0;

/** The newest `v<version>` tag that is not `tag`, or null. */
export function newestTag(tags, tag) {
  const others = tags.filter((t) => /^v\d+\.\d+\.\d+$/.test(t) && t !== tag);
  return others.reduce((best, t) => (best === null || newer(t.slice(1), best.slice(1)) ? t : best), null);
}

/** Semantic versioning: a release that takes a command away raises the first number, or in the 0.x beta the second. */
export function versionProblems({ published, next, removed }) {
  if (!newer(next, published)) return [`GitHub has ${published} already, and ${next} is not newer`];
  if (!removed.length) return [];
  const [major, minor] = parts(published);
  const needed = isBeta(published) ? `0.${minor + 1}.0` : `${major + 1}.0.0`;
  if (!newer(needed, next)) return [];
  return [`${next} takes away ${removed.length} thing(s) that ${published} has, so it must be ${needed}:\n    ${removed.join('\n    ')}`];
}

export function tagProblems({ tag, tagCommit, head, remoteTags }) {
  if (remoteTags.includes(tag)) return [`${tag} is on GitHub already`];
  if (tagCommit && tagCommit !== head) return [`the local tag ${tag} is on ${tagCommit.slice(0, 9)}, but the newest commit is ${head.slice(0, 9)}`];
  return [];
}

/** `files` is the list that `npm pack --json` prints: [{ path, size }]. */
export function packageProblems({ files, size, templates }) {
  const paths = new Set(files.map((f) => f.path));
  return [
    ...files.filter((f) => PRIVATE_FILE.test(f.path)).map((f) => `${f.path} must not be in the package`),
    ...files.filter((f) => f.size > FILE_LIMIT).map((f) => `${f.path} is ${(f.size / 1e6).toFixed(1)} MB`),
    ...templates.map((id) => `templates/${id}/page.html`).filter((p) => !paths.has(p)).map((p) => `${p} is not in the package`),
    ...(size > PACKAGE_LIMIT ? [`the package is ${(size / 1e6).toFixed(1)} MB, more than ${PACKAGE_LIMIT / 1e6} MB`] : []),
  ];
}

export const hasSecret = (text) => SECRET.test(text);

export function notesProblems({ file, text, tag, templates }) {
  if (text === null) return [`${file} is not there`];
  const counts = [...text.matchAll(/\b(\d+) templates\b/g)].map((m) => Number(m[1]));
  return [
    ...(text.includes(tag) ? [] : [`${file} does not name ${tag}`]),
    ...counts.filter((n) => n !== templates).map((n) => `${file} says ${n} templates, templates/ has ${templates}`),
  ];
}
