// studio/ui/chat-attach.js: what you paste, drop or pick for the chat, as chips above the box.
import { h } from './dom.js';
import { MAX_ATTACHMENTS, classifyPaste, extKind, sizeProblem } from './refs-model.js';

const $ = (id) => document.getElementById(id);
const PREVIEW = { video: 'VIDEO', svg: 'SVG', audio: 'AUDIO', sound: 'AUDIO', text: 'TEXT', link: 'LINK' };

export async function uploadFile(file, dest) {
  const kind = extKind(file.name);
  const early = kind === 'text' ? null : sizeProblem(kind, file.size);
  if (early) return { ok: false, error: early };
  try {
    const query = new URLSearchParams({ dest, name: file.name });
    const res = await fetch(`/api/assets/upload?${query}`, { method: 'POST', body: file });
    return await res.json();
  } catch {
    return { ok: false, error: 'upload failed: the studio server did not answer' };
  }
}

function preview(item) {
  if (item.error) return h('span', { class: 'chip-thumb', 'aria-hidden': 'true' }, 'FILE');
  if (item.kind === 'image' && item.url) return h('span', { class: 'chip-thumb' }, h('img', { src: item.url, alt: '' }));
  if (item.kind === 'video' && item.url) return h('span', { class: 'chip-thumb' }, h('video', { src: item.url, muted: true, preload: 'metadata', tabindex: '-1', 'aria-hidden': 'true' }));
  return h('span', { class: 'chip-thumb', 'aria-hidden': 'true' }, PREVIEW[item.kind] || 'FILE');
}

function chip(item, remove) {
  const note = item.status === 'uploading' ? 'Uploading…' : item.error || item.detail;
  return h('li', { class: `asset-chip${item.error ? ' bad' : ''}`, 'data-status': item.status || 'ready' },
    preview(item),
    h('span', { class: 'chip-text' },
      h('span', { class: 'chip-name', title: item.href || item.name }, item.name),
      note ? h('span', { class: 'chip-note', role: item.error ? 'alert' : null }, note) : null),
    h('button', { type: 'button', class: 'chip-x', 'aria-label': `Remove ${item.name}`, onclick: () => remove(item) }, '×'));
}

const carries = (e) => ['Files', 'text/uri-list', 'text/plain'].some((type) => e.dataTransfer?.types.includes(type));

function showDrop(on) {
  $('chat-drop').hidden = !on;
  $('tab-ai').classList.toggle('is-drag', on);
}

function wireDrop(onDrop, announce) {
  const panel = $('inspector-panel');
  panel.addEventListener('dragover', (e) => {
    if (!carries(e) || $('tab-ai').hidden) return;
    e.preventDefault();
    if ($('chat-drop').hidden) announce('Drop to attach');
    showDrop(true);
  });
  panel.addEventListener('dragleave', (e) => { if (!panel.contains(e.relatedTarget)) showDrop(false); });
  panel.addEventListener('drop', (e) => {
    if (!carries(e) || $('tab-ai').hidden) return;
    e.preventDefault();
    showDrop(false);
    onDrop(e.dataTransfer);
  });
  // A file dropped anywhere else would replace the studio with that file.
  for (const type of ['dragover', 'drop']) {
    window.addEventListener(type, (e) => { if (e.dataTransfer?.types.includes('Files')) e.preventDefault(); });
  }
}

export function createAttachments({ S, say, announce, changed }) {
  let nextId = 1;

  function render(shown) {
    const box = $('attached-assets');
    box.hidden = !S.attachedAssets.length;
    const chips = S.attachedAssets.map((item) => chip(item, remove));
    box.replaceChildren(...chips);
    changed();
    chips[S.attachedAssets.indexOf(shown)]?.scrollIntoView({ block: 'nearest' });
  }

  function remove(item) {
    const at = S.attachedAssets.indexOf(item);
    if (at < 0) return;
    S.attachedAssets.splice(at, 1);
    if (item.url?.startsWith('blob:')) URL.revokeObjectURL(item.url);
    render();
    const rest = $('attached-assets').querySelectorAll('.chip-x');
    (rest[Math.min(at, rest.length - 1)] || $('chatinput')).focus();
    announce(`Removed ${item.name}`);
    S.onAttachChange?.();
  }

  function add(item) {
    if (S.attachedAssets.length >= MAX_ATTACHMENTS) {
      announce(`At most ${MAX_ATTACHMENTS} attachments in one message`);
      say(`at most ${MAX_ATTACHMENTS} attachments in one message`, true);
      return null;
    }
    const added = { id: `paste-${nextId++}`, status: 'ready', ...item };
    S.attachedAssets.push(added);
    render(added);
    return added;
  }

  async function addFile(file, label) {
    const kind = extKind(file.name);
    const item = add({ name: label || file.name, kind, status: 'uploading', url: ['image', 'video'].includes(kind) ? URL.createObjectURL(file) : '' });
    if (!item) return;
    announce(`Uploading ${item.name}`);
    const res = await uploadFile(file, 'refs');
    if (!res.ok) Object.assign(item, { status: 'error', error: res.error });
    else {
      const { asset } = res;
      Object.assign(item, { status: 'ready', name: label || asset.name, kind: asset.kind, relPath: asset.relPath });
      if (asset.kind === 'video' && !asset.sheet) item.detail = 'no still frames: the AI cannot see this clip';
    }
    render(item);
    announce(item.error ? `${item.name}: ${item.error}` : `${item.name} is attached`);
  }

  const addFiles = (files) => { for (const file of files) addFile(file); };

  function addPasted({ links, text }) {
    for (const href of links || []) add({ name: href.replace(/^https?:\/\//, ''), kind: 'link', href });
    if (text) addFile(new File([text], 'pasted.txt'), `Pasted text, ${text.split('\n').length} lines`);
  }

  function onPaste(e) {
    const editable = e.target.closest?.('input, textarea, select, [contenteditable]');
    if ($('tab-ai').hidden || (editable && editable.id !== 'chatinput')) return;
    const files = [...(e.clipboardData?.files || [])];
    const pasted = files.length ? null : classifyPaste(e.clipboardData?.getData('text/plain') || '');
    if (!files.length && !pasted) return;
    e.preventDefault();
    if (pasted) addPasted(pasted);
    else addFiles(files);
  }

  function onDrop(data) {
    const files = [...data.files];
    if (files.length) return addFiles(files);
    const dropped = data.getData('text/uri-list') || data.getData('text/plain');
    const pasted = classifyPaste(dropped.replace(/^#.*$/gm, ''));
    if (pasted) return addPasted(pasted);
    $('chatinput').value += dropped;
    return changed();
  }

  function wire() {
    $('chat-file-btn').onclick = () => $('chat-file').click();
    $('chat-file').onchange = (e) => { addFiles([...e.target.files]); e.target.value = ''; };
    document.addEventListener('paste', onPaste);
    wireDrop(onDrop, announce);
  }

  return { render, wire };
}
