// Free web assets for a film: search Openverse (anonymous API), keep only licences a film may carry,
// and write one manifest row per file so the credit line is never lost.
import crypto from 'node:crypto';
import path from 'node:path';

export const API = 'https://api.openverse.org/v1';
export const KINDS = { image: 'images', audio: 'audio' };
// A film is a derivative that is shared, so no NC, ND or SA. BY needs a credit line.
export const LICENSES = new Set(['cc0', 'pdm', 'by']);
export const MAX_BYTES = 30 * 1024 * 1024;
export const MANIFEST = 'manifest.json';
export const ASSET_DIR = 'assets/web';
const EXT = { 'image/jpeg': '.jpg', 'image/png': '.png', 'image/webp': '.webp', 'audio/mpeg': '.mp3', 'audio/wav': '.wav', 'audio/x-wav': '.wav', 'audio/ogg': '.ogg' };

export function searchUrl(kind, query, n = 8, source = '') {
  if (!KINDS[kind]) throw new Error(`kind is ${Object.keys(KINDS).join(' or ')}, not ${kind}`);
  const q = new URLSearchParams({ q: query, license: [...LICENSES].join(','), page_size: String(Math.min(n, 20)), mature: 'false' });
  if (source) q.set('source', source);
  return `${API}/${KINDS[kind]}/?${q}`;
}

export const itemUrl = (kind, id) => `${API}/${KINDS[kind]}/${encodeURIComponent(id)}/`;

/** One search hit as the fields a film needs; null when the licence is not allowed or there is no file. */
export function hitOf(r) {
  if (!r?.url || !LICENSES.has(r.license)) return null;
  return {
    id: r.id, title: (r.title || 'untitled').trim(), creator: r.creator || 'unknown', license: r.license, licenseVersion: r.license_version || '',
    licenseUrl: r.license_url || '', landing: r.foreign_landing_url || '', url: r.url, width: r.width ?? null, height: r.height ?? null, duration: r.duration ?? null,
  };
}

export const hitsOf = (body) => (body?.results ?? []).map(hitOf).filter(Boolean);

export function hitLine(h, i) {
  const size = h.width ? `${h.width}x${h.height}` : h.duration ? `${(h.duration / 1000).toFixed(1)} s` : '';
  return `${i + 1}. ${h.id}  ${h.license.toUpperCase()}  ${size}  ${h.title.slice(0, 60)}  (${h.creator})`;
}

/** { width, height } read from a PNG, JPEG or WebP header; null for any other bytes. */
export function imageSize(buf) {
  if (buf.length > 24 && buf.readUInt32BE(0) === 0x89504e47) return { width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
  if (buf.length > 30 && buf.toString('ascii', 0, 4) === 'RIFF' && buf.toString('ascii', 8, 12) === 'WEBP') {
    const kind = buf.toString('ascii', 12, 16);
    if (kind === 'VP8X') return { width: 1 + buf.readUIntLE(24, 3), height: 1 + buf.readUIntLE(27, 3) };
    if (kind === 'VP8 ') return { width: buf.readUInt16LE(26) & 0x3fff, height: buf.readUInt16LE(28) & 0x3fff };
    if (kind === 'VP8L') { const b = buf.readUInt32LE(21); return { width: (b & 0x3fff) + 1, height: ((b >> 14) & 0x3fff) + 1 }; }
    return null;
  }
  if (buf.length > 4 && buf[0] === 0xff && buf[1] === 0xd8) {
    for (let i = 2; i + 9 < buf.length;) {
      if (buf[i] !== 0xff) return null;
      const marker = buf[i + 1];
      if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) return { height: buf.readUInt16BE(i + 5), width: buf.readUInt16BE(i + 7) };
      i += 2 + buf.readUInt16BE(i + 2);
    }
  }
  return null;
}

/** A note when the file that came down is clearly smaller than the search row promised; null otherwise. */
export function sizeNote(hit, got) {
  if (!hit.width || !got || got.width >= hit.width * 0.9) return null;
  return `the search row said ${hit.width}x${hit.height}, but the file is ${got.width}x${got.height}: the source gave a smaller copy, so pick another hit for a large frame`;
}

/** Only https, and only the hosts Openverse itself names for a hit. */
export function safeUrl(u) {
  const url = new URL(u);
  if (url.protocol !== 'https:') throw new Error(`refusing ${url.protocol} download`);
  return url;
}

export function fileName(hit, type) {
  const slug = hit.title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 32) || 'asset';
  const ext = EXT[type?.split(';')[0].trim()] ?? path.extname(new URL(hit.url).pathname) ?? '';
  return `${slug}-${hit.id.slice(0, 6)}${ext}`;
}

export const sha = (buf) => crypto.createHash('sha256').update(buf).digest('hex');

export function manifestRow(hit, file, buf, query) {
  return { file, sha256: sha(buf), bytes: buf.length, query, id: hit.id, title: hit.title, creator: hit.creator, license: hit.license, licenseVersion: hit.licenseVersion, licenseUrl: hit.licenseUrl, source: hit.landing };
}

export const mergeManifest = (rows, row) => [...rows.filter((r) => r.file !== row.file), row].sort((a, b) => a.file.localeCompare(b.file));

/** The credit lines a BY file needs, one per file; CC0 and public domain need none but are listed. */
export function creditsMarkdown(rows) {
  const lines = rows.map((r) => `- ${r.file}: "${r.title}" by ${r.creator}, ${r.license === 'by' ? `CC BY ${r.licenseVersion}` : r.license.toUpperCase()}. ${r.source}`);
  return `# Credits\n\nFree assets in this film (the file assets/web/${MANIFEST} holds the full rows).\n\n${lines.join('\n')}\n`;
}

/** What a page uses: the asset paths it names under `dir` and the ones the manifest does not list. */
export function auditPage(html, manifestRows, filesOnDisk, dir = ASSET_DIR) {
  const used = [...new Set([...html.matchAll(new RegExp(`${dir}/([\\w.-]+)`, 'g'))].map((m) => m[1]))];
  const listed = new Set(manifestRows.map((r) => r.file));
  const media = (html.match(/<(img|video)\b/gi) ?? []).length + (html.match(/url\(['"]?assets\//gi) ?? []).length;
  return {
    used,
    unlisted: used.filter((f) => !listed.has(f)),
    missing: used.filter((f) => !filesOnDisk.includes(f)),
    unused: manifestRows.map((r) => r.file).filter((f) => !used.includes(f)),
    needsCredit: manifestRows.filter((r) => r.license === 'by' && used.includes(r.file)).map((r) => r.file),
    media,
  };
}
