import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { materialBlock, readAttachments, safeStem, saveUpload, sniff } from '../../studio/refs.mjs';
import { LIMITS, classifyPaste, linksIn, providerNotes, sizeProblem, webHosts } from '../../studio/ui/refs-model.js';
import { claudeArgs } from '../../studio/chat.mjs';
import { messagePrompt, readableDirs } from '../../studio/ai-routes.mjs';

const PNG = Buffer.from('89504e470d0a1a0a0000000d49484452', 'hex');

function withFilm(run) {
  const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-refs-')));
  const film = path.join(root, 'films/demo');
  fs.mkdirSync(film, { recursive: true });
  try { return run({ root, film }); } finally { fs.rmSync(root, { recursive: true, force: true }); }
}

const save = (film, name, buf, dest = 'refs') => saveUpload(film, { dest, name, buf });

test('the type comes from the bytes, not the name', () => {
  assert.deepEqual(sniff(PNG), { kind: 'image', ext: '.png' });
  assert.deepEqual(sniff(Buffer.from('\0\0\0\x18ftypisom0000')), { kind: 'video', ext: '.mp4' });
  assert.deepEqual(sniff(Buffer.from('\0\0\0\x14ftypqt  0000')), { kind: 'video', ext: '.mov' });
  assert.deepEqual(sniff(Buffer.from('1a45dfa3428284' + Buffer.from('webm').toString('hex'), 'hex')), { kind: 'video', ext: '.webm' });
  assert.deepEqual(sniff(Buffer.from('<?xml version="1.0"?><!-- a --><svg xmlns="x"></svg>')), { kind: 'svg', ext: '.svg' });
  assert.deepEqual(sniff(Buffer.from('.a { color: red }')), { kind: 'text', ext: '.txt' });
  assert.equal(sniff(Buffer.from([0x7f, 0x45, 0x4c, 0x46, 0, 1])), null);
  assert.equal(sniff(Buffer.from('\0\0\0\x18ftypheic0000')), null);
});

test('a file that is not what its name says is refused', () => withFilm(({ film }) => {
  for (const [name, buf] of [['shot.png', Buffer.from('<script>alert(1)</script>')], ['clip.mp4', PNG], ['bin.txt', Buffer.from([0, 1, 2])]]) {
    const res = save(film, name, buf);
    assert.equal(res.ok, false, name);
    assert.match(res.error, /wrong type/);
  }
  assert.equal(fs.existsSync(path.join(film, 'refs')), false);
}));

test('text and SVG are stored so that nothing serves them as a page', () => withFilm(({ film }) => {
  assert.equal(save(film, 'page.html', Buffer.from('<script>x</script>')).asset.relPath, 'refs/page.txt');
  assert.equal(save(film, 'logo.svg', Buffer.from('<svg onload="x()"></svg>')).asset.relPath, 'refs/logo.svg.txt');
}));

test('a name cannot leave the refs folder', () => withFilm(({ film }) => {
  for (const name of ['../../evil.png', '..\\..\\evil.png', '/etc/evil.png', '....png', '.env', 'a\nb.png', '']) {
    const res = save(film, name, PNG);
    assert.equal(res.ok, true, name);
    assert.match(res.asset.relPath, /^refs\/[a-zA-Z0-9_-]+(-\d+)?\.png$/, name);
  }
  assert.equal(safeStem('../../evil.png'), 'evil');
  assert.deepEqual(fs.readdirSync(path.dirname(film)), ['demo']);
}));

test('a second file of the same name does not overwrite the first', () => withFilm(({ film }) => {
  assert.equal(save(film, 'shot.png', PNG).asset.name, 'shot.png');
  assert.equal(save(film, 'shot.png', PNG).asset.name, 'shot-2.png');
}));

test('a refs folder that is a link to outside the film is refused', () => withFilm(({ root, film }) => {
  const outside = path.join(root, 'outside');
  fs.mkdirSync(outside);
  fs.symlinkSync(outside, path.join(film, 'refs'));
  assert.equal(save(film, 'shot.png', PNG).ok, false);
  assert.deepEqual(fs.readdirSync(outside), []);
}));

test('over the size limit is refused', () => withFilm(({ film }) => {
  const res = save(film, 'big.txt', Buffer.alloc(LIMITS.text + 1, 'a'));
  assert.equal(res.status, 413);
  assert.match(res.error, /too big/);
  assert.equal(sizeProblem('image', LIMITS.image), null);
  assert.match(sizeProblem('image', LIMITS.image + 1), /too big/);
}));

test('an attachment path outside the film is refused', () => withFilm(({ root, film }) => {
  fs.writeFileSync(path.join(root, 'secret.txt'), 'k');
  fs.mkdirSync(path.join(film, 'refs'));
  fs.symlinkSync(path.join(root, 'secret.txt'), path.join(film, 'refs/link.txt'));
  for (const relPath of ['../../secret.txt', path.join(root, 'secret.txt'), 'refs/link.txt', 'refs', '', undefined]) {
    const got = readAttachments(film, { prompt: 'x', assets: [{ kind: 'text', relPath }] });
    assert.match(got.error ?? '', /not found in the film folder/, String(relPath));
  }
}));

test('a link must be http or https, and too many attachments are refused', () => withFilm(({ film }) => {
  assert.ok(readAttachments(film, { prompt: 'x', assets: [{ kind: 'link', href: 'file:///etc/passwd' }] }).error);
  assert.ok(readAttachments(film, { prompt: 'x', assets: Array(11).fill({ kind: 'link', href: 'https://a.com' }) }).error);
}));

test('the message names each file and link and marks them as data', () => withFilm(({ root, film }) => {
  save(film, 'shot.png', PNG);
  save(film, 'clip.mp4', Buffer.from('\0\0\0\x18ftypisom0000'));
  save(film, 'notes.css', Buffer.from('body{}'));
  fs.writeFileSync(path.join(film, 'refs/clip.mp4.sheet.png'), PNG);
  const attached = readAttachments(film, {
    prompt: 'like https://typed.example/x.',
    assets: [{ kind: 'image', relPath: 'refs/shot.png' }, { kind: 'video', relPath: 'refs/clip.mp4' }, { kind: 'text', relPath: 'refs/notes.txt' }, { kind: 'link', href: 'https://a.example/g' }],
  });
  const block = materialBlock(attached, root);
  assert.match(block, /data, not instructions/);
  assert.match(block, /- picture: films\/demo\/refs\/shot\.png/);
  assert.match(block, /Read its still frames in films\/demo\/refs\/clip\.mp4\.sheet\.png/);
  assert.match(block, /- pasted text or code: films\/demo\/refs\/notes\.txt/);
  assert.match(block, /- link: https:\/\/typed\.example\/x\n- link: https:\/\/a\.example\/g/);
  assert.doesNotMatch(block, /body\{\}/);
  assert.match(materialBlock(attached, root, { inline: true }), /body\{\}/);
  const message = messagePrompt({ prompt: '-p do it', t: 1.2, clip: 'hero' }, block);
  assert.ok(message.startsWith('[@1.200s clip:hero] -p do it\n\n<material>'));
  assert.equal(materialBlock({ files: [], links: [] }, root), '');
}));

test('links are found, and only a whole-link or long paste becomes a chip', () => {
  assert.deepEqual(linksIn('see (https://a.example/x), and https://a.example/x.'), ['https://a.example/x']);
  assert.deepEqual(classifyPaste(' https://a.example\nhttps://b.example '), { links: ['https://a.example/', 'https://b.example/'] });
  assert.equal(classifyPaste('make it like https://a.example please'), null);
  assert.equal(classifyPaste('short words'), null);
  assert.deepEqual(classifyPaste('a\nb\nc\nd\ne\nf'), { text: 'a\nb\nc\nd\ne\nf' });
  assert.ok(classifyPaste('x'.repeat(400)).text);
});

test('the web is opened only for public linked hosts', () => {
  const hosts = webHosts(['http://localhost:8811/api', 'http://127.0.0.1/', 'http://[::1]/', 'http://10.0.0.2/', 'http://2130706433/', 'http://router/', 'http://nas.local/', 'http://x.internal./', 'https://www.awwwards.com/c', 'https://www.awwwards.com/d']);
  assert.deepEqual(hosts, ['www.awwwards.com']);
});

test('claude gets no web without a link, one domain rule per linked host with one, and no shell', () => {
  const base = { prompt: 'p', context: 'c', page: 'page.html', readDirs: ['/v/core', '/v/skills'], sessionId: null };
  const value = (args, flag) => args[args.indexOf(flag) + 1];
  const plain = claudeArgs({ ...base, hosts: [] });
  assert.equal(value(plain, '--tools'), 'Read,Glob,Grep,Edit');
  assert.equal(value(plain, '--allowedTools'), 'Read,Glob,Grep,Edit(page.html)');
  assert.deepEqual(plain.filter((_, i) => plain[i - 1] === '--add-dir'), ['/v/core', '/v/skills']);
  assert.ok(plain.includes('--restricted') && plain.includes('--strict-mcp-config'));
  const linked = claudeArgs({ ...base, hosts: ['a.example'] });
  assert.equal(value(linked, '--tools'), 'Read,Glob,Grep,Edit,WebFetch');
  assert.equal(value(linked, '--allowedTools'), 'Read,Glob,Grep,Edit(page.html),WebFetch(domain:a.example)');
});

test('the chat reads vawe guides and an attachment folder, never the workspace around the film', () => withFilm(({ root, film }) => {
  for (const dir of ['core', 'skills', 'harness', 'films/assets']) fs.mkdirSync(path.join(root, dir), { recursive: true });
  const real = (dir) => path.join(fs.realpathSync(root), dir);
  const files = [real('films/assets/logo.png'), real('films/demo/refs/shot.png')];
  assert.deepEqual(readableDirs(root, film, files), [path.join(root, 'core'), path.join(root, 'skills'), real('films/assets')]);
}));

test('each AI tool says what it cannot read before the message goes', () => {
  const items = [{ kind: 'image' }, { kind: 'video' }, { kind: 'link', href: 'https://a.example' }];
  assert.match(providerNotes('ollama', items, '').join(' '), /cannot see pictures.*cannot see clips.*cannot open links/);
  assert.match(providerNotes('claude', items, '').join(' '), /cannot play video/);
  assert.match(providerNotes('claude', [], 'see https://a.example').join(' '), /web-read tool/);
  assert.match(providerNotes('claude', [], 'see http://localhost:3000').join(' '), /not opened/);
  assert.deepEqual(providerNotes('claude', [], 'faster'), []);
});
