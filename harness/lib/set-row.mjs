const TABLE_OPEN = /^const \w+ = \{[ \t]*$/m;
const NUMBER = '-?\\d+(?:\\.\\d+)?(?:e[+-]?\\d+)?';

/** Returns `html` with the number literal of row `key:` in the first top-level `const NAME = {` table set to `value`. Throws when the table or the row is missing, the row is not a plain number, or `value` is not a finite number. Pure. */
export function setRow(html, key, value) {
  if (typeof value !== 'number' || !Number.isFinite(value)) throw new Error(`setRow: ${key} needs a finite number, got ${String(value)}`);
  if (!/^\w+$/.test(key)) throw new Error(`setRow: bad key ${key}`);
  const open = TABLE_OPEN.exec(html);
  if (!open) throw new Error('setRow: no table (a line "const NAME = {") in the page');
  const bodyStart = open.index + open[0].length;
  const close = html.slice(bodyStart).search(/^\};/m);
  if (close < 0) throw new Error('setRow: the table is not closed');
  const body = html.slice(bodyStart, bodyStart + close);
  const row = new RegExp(`^(\\s*${key}:\\s*)(${NUMBER})(?=\\s*,)`, 'm').exec(body);
  if (!row) throw new Error(`setRow: no number row "${key}" in the table`);
  const at = bodyStart + row.index + row[1].length;
  return html.slice(0, at) + String(value) + html.slice(at + row[2].length);
}
