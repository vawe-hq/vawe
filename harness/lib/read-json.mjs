import fs from 'node:fs';

/** Reads and parses a JSON file, returning `fallback` when missing or invalid. */
export function readJson(file, fallback = null) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch {
    return fallback;
  }
}
