// The pure half of `vawe gen`: what a request is, what a file is, and what the record of it says.
import crypto from 'node:crypto';

export const GEN_DIR = 'assets/gen';
export const sha256 = (data) => crypto.createHash('sha256').update(data).digest('hex');

const sorted = (v) => {
  if (Array.isArray(v)) return v.map(sorted);
  if (!v || typeof v !== 'object') return v;
  return Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted(v[k])]));
};

/** The same service, model, input and source file give the same hash, so a file is paid for once. */
export const requestHash = ({ service, model, body, sourceSha }) => sha256(JSON.stringify(sorted({ service, model, body, sourceSha: sourceSha ?? null })));

const startsWith = (buf, bytes, at = 0) => bytes.every((b, i) => buf[at + i] === b);
const ascii = (s) => [...Buffer.from(s)];

/** { kind, ext, mime } from the first bytes; null for anything that is not a picture or a clip. */
export function sniff(buf) {
  if (startsWith(buf, [0x89, ...ascii('PNG')])) return { kind: 'image', ext: 'png', mime: 'image/png' };
  if (startsWith(buf, [0xff, 0xd8, 0xff])) return { kind: 'image', ext: 'jpg', mime: 'image/jpeg' };
  if (startsWith(buf, ascii('GIF8'))) return { kind: 'image', ext: 'gif', mime: 'image/gif' };
  if (startsWith(buf, ascii('RIFF')) && startsWith(buf, ascii('WEBP'), 8)) return { kind: 'image', ext: 'webp', mime: 'image/webp' };
  if (startsWith(buf, ascii('ftyp'), 4)) return { kind: 'video', ext: 'mp4', mime: 'video/mp4' };
  if (startsWith(buf, [0x1a, 0x45, 0xdf, 0xa3])) return { kind: 'video', ext: 'webm', mime: 'video/webm' };
  return null;
}

export const slug = (text) => text.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 32).replace(/-+$/, '') || 'gen';

export function freeName(base, ext, taken) {
  let name = `${base}.${ext}`;
  for (let n = 2; taken(name); n++) name = `${base}-${n}.${ext}`;
  return name;
}

const RATIOS = ['16:9', '9:16', '1:1'];

/** The ratio a service can make that is nearest to `aspect` ("4:5" gives "1:1"). */
export function nearestRatio(aspect) {
  const value = (r) => { const [w, h] = r.split(':').map(Number); return Math.log(w / h); };
  if (!/^[1-9]\d*:[1-9]\d*$/.test(aspect)) return null;
  return RATIOS.reduce((best, r) => (Math.abs(value(r) - value(aspect)) < Math.abs(value(best) - value(aspect)) ? r : best));
}

export const pageAspect = (html) => /<meta\s+name=["']aspect["']\s+content=["'](\d+:\d+)["']/i.exec(html)?.[1] ?? '16:9';

/** The numbered lines of pictures.md ("1. a field at dawn"), in file order. */
export const promptList = (markdown) => markdown.split('\n').map((line) => /^\s*\d+[.)]\s+(.*\S)/.exec(line)?.[1]).filter(Boolean);

export function recordRow({ file, bytes, entry, terms, date }) {
  const { hash, prompt, service, model, settings } = entry;
  return { file, prompt, service, model, date, settings, hash, sha256: sha256(bytes), terms };
}

export const creditsMarkdown = (rows) => `# Credits\n\nGenerated media in this film (the file ${GEN_DIR}/manifest.json holds the full rows).\n\n${rows.map((r) => `- ${r.file}: AI-generated with ${r.service}, ${r.model}. Terms: ${r.terms}`).join('\n')}\n`;

/** Removes each secret and each control character from text that a service wrote. */
export function clean(text, secrets) {
  let out = String(text).replace(/\p{Cc}+/gu, ' ');
  for (const s of secrets) out = out.split(s).join('***');
  return out.slice(0, 400);
}
