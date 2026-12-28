// Draws films/<name>/captions.json (`vawe footage captions`) on the page. What is on screen is a function of the seek time alone.
// Inline styles only: the native engine does not apply a <style> added by script.
const INK = 'var(--caption-ink, #fff)';
const ACCENT = 'var(--caption-accent, #ffd23f)';
const STYLES = {
  box: {
    plate: { padding: '0.35em 0.7em', borderRadius: '0.35em', background: 'var(--caption-ground, rgba(10, 10, 12, 0.8))' },
    line: { gap: '0.28em' },
    word: {},
    states: { said: { color: INK }, now: { color: ACCENT }, next: { color: 'var(--caption-dim, rgba(255, 255, 255, 0.45))' } },
  },
  pop: {
    plate: {},
    line: { gap: '0.14em', marginTop: '0.14em' },
    word: { padding: '0.08em 0.2em', borderRadius: '0.22em' },
    states: {
      said: { color: INK, background: 'var(--caption-ground, #101014)' },
      now: { color: 'var(--caption-on-accent, #101014)', background: ACCENT },
      next: { color: 'var(--caption-dim, #8d8d96)', background: 'var(--caption-ground, #101014)' },
    },
  },
};
export const CAPTION_STYLES = Object.keys(STYLES);

/** The group on screen at `t` and the index of the last word that has started, or null between groups. */
export function captionAt(groups, t) {
  const index = groups.findIndex((g) => t >= g.start && t < g.end);
  if (index < 0) return null;
  return { index, word: groups[index].lines.flat().findLastIndex((w) => t >= w.start) };
}

/** Safe area and type size in px. Portrait keeps clear of the app controls over the bottom of a phone video. */
export function captionLayout(width, height, longestLine) {
  const tall = height > width;
  const side = width * (tall ? 0.08 : 0.1);
  const bottom = height * (tall ? 0.22 : width > height ? 0.08 : 0.1);
  const base = tall ? width * 0.066 : height * 0.058;
  // 0.65 em a character covers a wide bold face; the 2 em are the plate and chip padding.
  return { side, bottom, size: Math.floor(Math.min(base, (width - 2 * side) / (longestLine * 0.65 + 2))) };
}

const element = (css, children = []) => {
  const el = document.createElement('div');
  Object.assign(el.style, css);
  children.forEach((c) => el.appendChild(c));
  return el;
};

/** Draws the captions on every frame. `style` is one of CAPTION_STYLES. No await needed: the first seek waits for the file. */
export function mountCaptions({ src = 'captions.json', style = 'box', into = document.body } = {}) {
  const look = STYLES[style];
  if (!look) throw new Error(`captions: unknown style "${style}": ${CAPTION_STYLES.join(' or ')}`);
  const ready = load(src, look, into);
  window.vawe?.onFrame(async (t) => (await ready).draw(t));
  return ready;
}

async function load(src, look, into) {
  const res = await fetch(src);
  if (!res.ok) throw new Error(`captions: cannot load ${src}: run bin/vawe footage captions <film>`);
  const { groups } = await res.json();
  const longest = Math.max(1, ...groups.flatMap((g) => g.lines.map((l) => l.map((w) => w.text).join(' ').length)));
  const { side, bottom, size } = captionLayout(window.vawe?.width ?? window.innerWidth, window.vawe?.height ?? window.innerHeight, longest);
  const root = element({ position: 'absolute', zIndex: '10', left: `${side}px`, right: `${side}px`, bottom: `${bottom}px`, display: 'flex', flexDirection: 'column', alignItems: 'center', fontSize: `${size}px`, fontWeight: '700', lineHeight: '1.3', color: INK });
  root.setAttribute('data-ui', '');
  into.appendChild(root);
  let shown = -1;
  let words = [];
  const draw = (t) => {
    const now = captionAt(groups, t);
    root.style.visibility = now ? 'visible' : 'hidden';
    if (!now) return;
    if (now.index !== shown) {
      words = [];
      const lines = groups[now.index].lines.map((line) => element({ display: 'flex', justifyContent: 'center', whiteSpace: 'nowrap', ...look.line }, line.map((w) => {
        const word = element(look.word);
        word.textContent = w.text;
        words.push(word);
        return word;
      })));
      root.textContent = '';
      root.appendChild(element({ display: 'flex', flexDirection: 'column', alignItems: 'center', ...look.plate }, lines));
      shown = now.index;
    }
    words.forEach((el, i) => Object.assign(el.style, look.states[i < now.word ? 'said' : i === now.word ? 'now' : 'next']));
  };
  return { draw };
}
