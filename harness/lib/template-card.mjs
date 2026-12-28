// The rules of a template card (templates/<id>/template.json). The gallery on vawe.dev refuses a card that breaks one of them,
// so the test of the shipped templates checks each card here first. Pure.
import { slotListProblem } from './template-slots.mjs';

export const CATEGORIES = [
  { id: 'titles', label: 'Titles' },
  { id: 'logos', label: 'Logos' },
  { id: 'product', label: 'Product' },
  { id: 'launch', label: 'Launch' },
  { id: 'explainer', label: 'Explainer' },
  { id: 'social-proof', label: 'Social proof' },
  { id: 'devices', label: 'Devices' },
  { id: 'art', label: 'Art' },
];
const TIERS = ['free', 'pro'];
const ID = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
const SUMMARY_MAX = 120;

const missing = (row, keys) => keys.find((k) => typeof row[k] !== 'string' || !row[k]);

/** The first problem with a card as one line, or null. */
export function cardProblem(card) {
  if (!ID.test(card.id ?? '')) return 'id must be lowercase words joined by dashes';
  const field = missing(card, ['title', 'summary', 'structure', 'aspect']);
  if (field) return `${field} is required`;
  if (card.summary.length >= SUMMARY_MAX) return `summary must be under ${SUMMARY_MAX} characters, it has ${card.summary.length}`;
  if (!CATEGORIES.some((c) => c.id === card.category)) return `category must be one of ${CATEGORIES.map((c) => c.id).join(', ')}, got ${card.category}`;
  if (!TIERS.includes(card.tier)) return 'tier must be free or pro';
  if (!(card.length > 0)) return 'length must be a number of seconds';
  if (!Array.isArray(card.inputs) || !card.inputs.length) return 'inputs must be a list with one input or more';
  const bad = card.inputs.map((i) => [i.key, missing(i, ['key', 'label', 'where']) ?? (typeof i.default === 'string' ? null : 'default')]).find(([, k]) => k);
  if (bad) return `input ${bad[0]} needs ${bad[1]}`;
  if (card.tags !== undefined && !Array.isArray(card.tags)) return 'tags must be a list';
  return slotListProblem(card.slots);
}
