// Runs first in every isolate. The ve-js agent grows this: window, document, Element wrappers over the ops.
globalThis.window = globalThis;
globalThis.__veSeek = (seconds) => {
  if (globalThis.__pageClock) globalThis.__pageClock.set(seconds);
  if (typeof globalThis.seek === 'function') globalThis.seek(seconds);
};
