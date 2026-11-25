// Constraint cards: two small limits drawn per film so two films on the same ask do not land on the same shape.
// Pure and seeded: the same request always draws the same cards, so a run can be repeated. Advice for the author, never a gate.
import crypto from 'node:crypto';

// Two cards of one group would pull the same lever, so a draw never takes both.
export const CARDS = [
  { id: 'one-object', group: 'carry', text: 'One object carries every cut: it is in the last frame of each world and the first of the next.' },
  { id: 'one-colour', group: 'colour', text: 'One colour besides the ground and the ink. Every accent is that colour.' },
  { id: 'silent-open', group: 'text', text: 'No text for the first 3 s. The picture says it.' },
  { id: 'camera-moves', group: 'camera', text: 'The camera never stops: every hold has a slow push, drift or orbit.' },
  { id: 'camera-locked', group: 'camera', text: 'The camera is locked. Only the things in the frame move.' },
  { id: 'one-word', group: 'text', text: 'No line longer than three words, anywhere.' },
  { id: 'real-first', group: 'content', text: 'The first world shows the real thing (a screen, a number, a photo) with no title over it.' },
  { id: 'wide-then-close', group: 'scale', text: 'Open on the widest shot you can build and end on one detail of it.' },
  { id: 'one-direction', group: 'direction', text: 'Everything travels one way across the film (left to right, or up). Only the reversal at the spectacle goes against it.' },
  { id: 'one-material', group: 'carry', text: 'One material (paper, glass, metal, cloth) is the surface of every object.' },
  { id: 'no-ui-chrome', group: 'content', text: 'No window frames, buttons or cursors. Show what the product makes, not its screen.' },
  { id: 'hold-the-end', group: 'rhythm', text: 'The last world holds still for 2 s with one thing alive.' },
  { id: 'count', group: 'content', text: 'A number runs through the film and changes at every cut.' },
  { id: 'big-small', group: 'scale', text: 'Every world has one thing far too big for its frame and one thing very small.' },
  { id: 'dark-then-light', group: 'colour', text: 'The ground goes from dark to light across the film, and the ink swaps with it at the turn.' },
  { id: 'type-moves', group: 'text', text: 'Type is never still: each word moves with the thing it names.' },
];

const seedOf = (request) => crypto.createHash('sha256').update(String(request ?? '').trim().toLowerCase()).digest().readUInt32BE(0);

// A small seeded generator (mulberry32): the sequence depends on the seed alone.
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** `n` cards for a request, none sharing a group; the same request gives the same cards. */
export function drawConstraints(request, n = 2) {
  const next = rng(seedOf(request));
  const pool = [...CARDS];
  const picked = [];
  while (picked.length < n && pool.length) {
    const card = pool.splice(Math.floor(next() * pool.length), 1)[0];
    if (picked.some((p) => p.group === card.group)) continue;
    picked.push(card);
  }
  return picked;
}
