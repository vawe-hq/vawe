// studio/ui/refs-model.js: the rules for pasted material that the browser and the server share. No DOM, no node.
export const LIMITS = { image: 10e6, svg: 1e6, video: 50e6, audio: 20e6, text: 200e3 };
export const MAX_ATTACHMENTS = 10;

const EXT_KINDS = {
  png: 'image', jpg: 'image', jpeg: 'image', webp: 'image', gif: 'image', svg: 'svg',
  mp4: 'video', mov: 'video', webm: 'video', wav: 'audio', mp3: 'audio', m4a: 'audio', ogg: 'audio',
};
export const extKind = (name) => EXT_KINDS[String(name).toLowerCase().split('.').pop()] ?? 'text';

export const sizeText = (bytes) => (bytes >= 1e6 ? `${+(bytes / 1e6).toFixed(1)} MB` : `${Math.ceil(bytes / 1e3)} KB`);

export function sizeProblem(kind, size) {
  return size > LIMITS[kind] ? `too big: ${sizeText(size)}, the limit is ${sizeText(LIMITS[kind])}` : null;
}

const LINK_RE = /https?:\/\/[^\s<>"'`]+/gi;

function asLink(raw) {
  try { return new URL(raw.replace(/[).,;:!?\]}]+$/, '')).href; } catch { return null; }
}

export function linksIn(text) {
  return [...new Set((String(text).match(LINK_RE) ?? []).map(asLink).filter(Boolean))];
}

export function classifyPaste(text) {
  const clean = String(text).trim();
  if (!clean) return null;
  if (clean.split(/\s+/).every((word) => /^https?:\/\//i.test(word) && asLink(word))) return { links: linksIn(clean) };
  return clean.length >= 400 || clean.split('\n').length >= 6 ? { text: clean } : null;
}

const PRIVATE_HOST = /^(localhost|[\d.]+|\[.*\]|[^.]+)$|\.(localhost|local|internal|home|lan)\.?$/i;

export function webHosts(links) {
  const hosts = links.map((link) => new URL(link).hostname).filter((host) => !PRIVATE_HOST.test(host) && /^[a-z0-9.-]+$/i.test(host));
  return [...new Set(hosts)];
}

const BLIND = (name) => ({
  image: `${name} gets only the file path: it may not see pictures.`,
  video: `${name} gets only the file path: it may not see the clip.`,
  link: `${name} cannot open links here: it only gets the address.`,
});

const NOTES = {
  claude: {
    video: 'Claude cannot play video: it reads a sheet of still frames from the clip.',
    link: 'Claude reads the text of the linked site with a web-read tool. It cannot see its pictures or motion.',
  },
  codex: BLIND('Codex'),
  gemini: BLIND('Gemini'),
  ollama: {
    image: 'Ollama cannot see pictures.',
    video: 'Ollama cannot see clips.',
    link: 'Ollama cannot open links.',
    any: 'Ollama only answers in words: it cannot change the film.',
  },
};

export function providerNotes(provider, items, text) {
  const notes = NOTES[provider] ?? {};
  const links = [...items.filter((item) => item.kind === 'link').map((item) => item.href), ...linksIn(text)];
  const kinds = new Set(items.map((item) => (item.kind === 'svg' ? 'text' : item.kind)));
  if (links.length) kinds.add('link');
  if (items.length || links.length) kinds.add('any');
  const out = [...kinds].map((kind) => notes[kind]).filter(Boolean);
  if (provider === 'claude' && links.length > 0 && webHosts(links).length === 0) return [...out.filter((n) => n !== notes.link), 'Local and private addresses are not opened.'];
  return out;
}
