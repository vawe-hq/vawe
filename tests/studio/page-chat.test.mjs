import test from 'node:test';
import assert from 'node:assert/strict';

// The chat needs only these few things of a page to send, fail and retry.
function fakeDocument() {
  const nodes = new Map();
  const node = () => ({
    value: '', textContent: '', hidden: false, disabled: false, dataset: {}, scrollTop: 0, kids: [], listeners: {},
    classList: { toggle() {} },
    setAttribute() {}, focus() {}, remove() {},
    addEventListener(type, fn) { this.listeners[type] = fn; },
    append(...kids) { this.kids.push(...kids); },
    replaceChildren(...kids) { this.kids = kids; },
    querySelectorAll: () => [],
  });
  return {
    nodes,
    getElementById: (id) => nodes.get(id) ?? nodes.set(id, node()).get(id),
    createElement: (tag) => Object.assign(node(), { tag }),
    querySelectorAll: () => [],
    addEventListener() {},
  };
}

const find = (root, test_) => (test_(root) ? root : (root.kids ?? []).map((k) => typeof k === 'object' && find(k, test_)).find(Boolean));

test('a failed send keeps the text and the chips, and Retry sends the same message again', async () => {
  const doc = fakeDocument();
  globalThis.document = doc;
  const sent = [];
  globalThis.fetch = async (url, options) => {
    sent.push(JSON.parse(options.body));
    return { ok: false, status: 500, json: async () => ({ error: 'no luck' }) };
  };
  const { createChat } = await import('../../studio/ui/page-chat.js');
  const chip = { id: 'paste-1', kind: 'link', name: 'a.example', href: 'https://a.example/', status: 'ready' };
  const S = { providers: [{ id: 'claude', name: 'Claude Code', available: true }], aiProvider: 'claude', attachedAssets: [chip], data: { path: 'p' }, t: 0 };
  const chat = createChat({ S, say() {}, selected: () => null, undoAi() {} });
  doc.getElementById('chatinput').value = 'match it';

  await chat.send();
  assert.equal(doc.getElementById('chatinput').value, 'match it');
  assert.deepEqual(S.attachedAssets, [chip]);

  const retry = find(doc.getElementById('chatlog'), (n) => n.tag === 'button' && n.kids[0] === 'Retry');
  assert.ok(retry, 'the failed reply has a Retry button');
  retry.listeners.click();
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(sent.length, 2);
  assert.deepEqual(sent[1], sent[0]);
  assert.equal(sent[1].prompt, 'match it');
  assert.deepEqual(sent[1].assets, [{ kind: 'link', name: 'a.example', href: 'https://a.example/' }]);
});
