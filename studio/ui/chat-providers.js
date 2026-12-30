// studio/ui/chat-providers.js: which AI tool is chosen, and whether it and the studio server are there.
import { h } from './dom.js';

const $ = (id) => document.getElementById(id);

export function createProviders({ S, say, changed }) {
  let serverDown = false;
  const provider = () => S.providers.find((p) => p.id === S.aiProvider) || S.providers[0];

  function problem() {
    if (serverDown) return 'The studio server does not answer. Start it again, then check.';
    if (navigator.onLine === false && S.aiProvider !== 'ollama') return 'You are offline. The AI tool needs a connection.';
    if (provider()?.available === false) return `${provider().name} was not found on this computer. Install it or choose another tool.`;
    return null;
  }

  function renderPill() {
    const p = provider();
    $('ai-sub-label').textContent = p ? p.name : 'BYO AI';
    $('ai-sub-dot').className = `status-dot ${p?.available === false ? 'warn' : 'ok'}`;
  }

  function renderList() {
    $('ai-provider-list').replaceChildren(...S.providers.map((p) => {
      const active = p.id === S.aiProvider;
      return h('button', { type: 'button', class: `provider-row${active ? ' active' : ''}`, onclick: () => select(p.id) },
        h('span', { class: 'provider-info' },
          h('span', { class: `status-dot ${p.available === false ? 'warn' : 'ok'}` }),
          h('span', {}, h('b', {}, p.name), h('small', {}, p.available === false ? 'Not found on this computer' : p.subtitle || p.id))),
        h('span', { class: 'provider-tag' }, active ? 'ACTIVE' : 'Select'));
    }));
  }

  async function load() {
    try {
      const data = await (await fetch('/api/ai/providers', { cache: 'no-store' })).json();
      S.providers = data.providers;
      S.aiProvider = data.active;
      serverDown = false;
    } catch {
      serverDown = true;
    }
    renderPill();
    renderList();
    changed();
  }

  async function select(id) {
    try {
      await fetch('/api/ai/select', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ provider: id }) });
    } catch { /* load() reports the server */ }
    await load();
    say(`AI provider: ${provider()?.name || id}`);
  }

  return { load, renderList, problem, serverLost: () => { serverDown = true; } };
}
