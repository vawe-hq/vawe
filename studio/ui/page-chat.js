// studio/ui/page-chat.js: the AI Director chat: the send, the stop and the state the composer shows.
import { createAttachments } from './chat-attach.js';
import { createProviders } from './chat-providers.js';
import { readReply, replyCard, settleReply } from './chat-reply.js';
import { providerNotes } from './refs-model.js';

export { uploadFile } from './chat-attach.js';

const $ = (id) => document.getElementById(id);
const PHASES = { sending: 'Sending', thinking: 'Thinking', streaming: 'Replying' };
const announce = (text) => { $('chat-state').textContent = text; };

function wireStarters(paint) {
  document.querySelectorAll('.ai-starter').forEach((b) => b.addEventListener('click', () => {
    $('chatinput').value = b.dataset.prompt;
    $('chatinput').focus();
    paint();
  }));
}

function postMessage({ S, selected }, message, signal) {
  const assets = message.items.map(({ kind, name, relPath, href }) => ({ kind, name, relPath, href }));
  return fetch('/api/ai/prompt', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ prompt: message.text, path: S.data?.path, assets, t: S.t, clip: selected()?.row.label || null }),
    signal,
  });
}

/** The message in flight: its phase, and the stop that ends it. */
function createRun({ app, providers, paint }) {
  const run = { phase: null };
  let abort = null;
  let stopped = false;

  run.setPhase = (next) => {
    run.phase = next;
    if (next) announce(PHASES[next]);
    paint();
  };

  run.deliver = async (message, view) => {
    abort = new AbortController();
    stopped = false;
    let outcome;
    run.setPhase('sending');
    try {
      const res = await postMessage(app, message, abort.signal);
      run.setPhase('thinking');
      outcome = await readReply(res, (text) => {
        view.body.textContent = text;
        run.setPhase('streaming');
        $('chatlog').scrollTop = $('chatlog').scrollHeight;
      });
    } catch (e) {
      const lost = !stopped && e instanceof TypeError;
      if (lost) providers.serverLost();
      outcome = { error: lost ? 'The studio server did not answer.' : e.message };
    }
    run.setPhase(null);
    return stopped ? { stopped: true, changed: outcome.changed } : outcome;
  };

  run.stop = () => {
    if (!run.phase) return;
    stopped = true;
    // Before the reply starts, the stop request can overtake the message: dropping the request also stops the run.
    if (run.phase === 'sending') return abort.abort();
    fetch('/api/chat/stop', { method: 'POST' }).catch(() => abort.abort());
  };

  return run;
}

const uploading = (S) => S.attachedAssets.some((a) => a.status === 'uploading');

function paintComposer({ S, phase, blocked }) {
  $('tab-ai').dataset.state = phase || (blocked ? 'offline' : 'idle');
  $('tab-ai').classList.toggle('is-thinking', phase !== null);
  $('chat-banner').hidden = !blocked;
  $('chat-banner-text').textContent = blocked || '';
  $('chatsend').hidden = phase !== null;
  $('chatstop').hidden = phase === null;
  $('chatsend').disabled = !!blocked || uploading(S);
  const notes = providerNotes(S.aiProvider, S.attachedAssets.filter((a) => !a.error), $('chatinput').value);
  $('chat-notes').hidden = !notes.length;
  $('chat-notes').textContent = notes.join(' ');
}

export function createChat({ S, say, selected, undoAi }) {
  const paint = () => paintComposer({ S, phase: run.phase, blocked: providers.problem() });
  const providers = createProviders({ S, say, changed: paint });
  const attachments = createAttachments({ S, say, announce, changed: paint });
  const run = createRun({ app: { S, selected }, providers, paint });

  /** Puts a message that did not go through back in the box, unless the person already started another. */
  function restore(message) {
    if ($('chatinput').value.trim() || S.attachedAssets.length) return;
    $('chatinput').value = message.text;
    S.attachedAssets.push(...message.items);
    attachments.render();
    S.onAttachChange?.();
  }

  async function deliver(message) {
    const view = replyCard(message);
    const retry = () => {
      if (run.phase) return;
      if ($('chatinput').value === message.text) $('chatinput').value = '';
      S.attachedAssets = S.attachedAssets.filter((a) => !message.items.includes(a));
      attachments.render();
      view.card.remove();
      deliver(message);
    };
    const outcome = await run.deliver(message, view);
    if (settleReply(view, outcome, { undo: undoAi, retry, announce }) !== 'done') restore(message);
  }

  function refusal(text) {
    if (run.phase) return 'A reply is still coming. Press Stop first.';
    if (uploading(S)) return 'Wait: a file is still uploading.';
    if (!text && S.attachedAssets.length) return 'Say what to do with it, then send.';
    return providers.problem();
  }

  function send() {
    const input = $('chatinput');
    const text = input.value.trim();
    const why = refusal(text);
    if (why || !text) {
      announce(why || '');
      input.focus();
      return undefined;
    }
    const items = S.attachedAssets.filter((a) => !a.error);
    S.attachedAssets = S.attachedAssets.filter((a) => a.error);
    input.value = '';
    attachments.render();
    S.onAttachChange?.();
    return deliver({ text, items });
  }

  function newChat() {
    run.stop();
    for (const node of $('chatlog').querySelectorAll(':scope > p, :scope > .ai-reply-card')) node.remove();
    fetch('/api/chat/reset', { method: 'POST' }).catch(() => {});
    $('chatinput').focus();
    announce('New chat');
  }

  function onKey(e) {
    if (e.key === 'Escape') run.stop();
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
    e.preventDefault();
    send();
  }

  function wire() {
    $('chatsend').onclick = send;
    $('chatstop').onclick = run.stop;
    $('chatnew').onclick = newChat;
    $('chat-check').onclick = providers.load;
    $('chat-choose').onclick = () => $('ai-sub-btn').click();
    $('chatinput').addEventListener('input', paint);
    $('chatinput').addEventListener('keydown', onKey);
    window.addEventListener('online', paint);
    window.addEventListener('offline', paint);
    wireStarters(paint);
    attachments.wire();
  }

  return { wire, send, renderChips: attachments.render, loadProviders: providers.load, renderProviderList: providers.renderList };
}
