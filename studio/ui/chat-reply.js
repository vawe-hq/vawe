// studio/ui/chat-reply.js: one reply in the chat log: how it streams in and how it ends (done, failed, stopped).
import { h } from './dom.js';

const $ = (id) => document.getElementById(id);
const LABELS = { stopped: 'Stopped', failed: 'Failed' };

async function readEvents(res, onEvent) {
  const reader = res.body.getReader();
  const dec = new TextDecoder();
  let buf = '';
  for (;;) {
    const { value, done } = await reader.read();
    if (done) return;
    buf += dec.decode(value, { stream: true });
    const blocks = buf.split('\n\n');
    buf = blocks.pop();
    for (const block of blocks) {
      onEvent(/^event: (.*)$/m.exec(block)?.[1], JSON.parse(/^data: (.*)$/m.exec(block)?.[1] || '{}'));
    }
  }
}

/** The outcome of a finished reply: { error, changed }. Calls onText for every piece that arrives. */
export async function readReply(res, onText) {
  if (!res.ok) {
    const data = await res.json().catch(() => ({}));
    return { error: data.error || `request failed (HTTP ${res.status})` };
  }
  const out = { error: 'the reply was cut off', changed: false };
  let failure = null;
  await readEvents(res, (event, data) => {
    if (event === 'text') onText(data.text);
    if (event === 'result' && data.isError) failure = data.result || 'the AI tool reported an error';
    if (event === 'done') Object.assign(out, { error: data.error, changed: !!data.changed });
  });
  return { ...out, error: out.error || failure };
}

export function replyCard(message) {
  const log = $('chatlog');
  const names = message.items.map((a) => a.name).join(', ');
  log.append(h('p', { class: 'me' }, message.text, names ? h('span', { class: 'me-items' }, names) : null));
  const body = h('p', {}, '');
  const status = h('span', { class: 'reply-status' }, '');
  const actions = h('div', { class: 'ai-reply-actions' }, status);
  const card = h('div', { class: 'ai-reply-card' }, body, actions);
  log.append(card);
  log.scrollTop = log.scrollHeight;
  return { card, body, status, actions };
}

function addUndo(view, undo, announce) {
  const button = h('button', { type: 'button', class: 'btn-noir btn-xs', onclick: async () => {
    button.disabled = true;
    view.status.textContent = (await undo()) ? 'Undone' : 'Nothing to undo';
    announce(view.status.textContent);
  } }, 'Undo');
  view.actions.append(button);
}

const stateOf = (outcome) => {
  if (outcome.stopped) return 'stopped';
  return outcome.error ? 'failed' : 'done';
};

/** Marks the card with how it ended and returns that state: done, failed or stopped. */
export function settleReply(view, outcome, { undo, retry, announce }) {
  const state = stateOf(outcome);
  view.card.dataset.state = state;
  if (state === 'failed') view.body.textContent = [view.body.textContent, outcome.error].filter(Boolean).join('\n');
  if (state === 'done' && !view.body.textContent) view.body.textContent = 'Done.';
  view.status.textContent = LABELS[state] || (outcome.changed ? 'Changed the film' : 'No change to the film');
  if (outcome.changed) addUndo(view, undo, announce);
  if (state !== 'done') view.actions.append(h('button', { type: 'button', class: 'btn-white btn-xs', onclick: retry }, 'Retry'));
  announce(state === 'done' ? view.status.textContent : `${view.status.textContent}. Retry is available.`);
  return state;
}
