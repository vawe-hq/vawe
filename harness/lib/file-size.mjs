// The file size limit of the code-quality gate.
export const SIZE_LIMIT = 600;
export const SIZE_STEP = 100;

/** One finding per started SIZE_STEP lines over the limit, so a long file cannot keep growing under one recorded finding. */
export function sizeFindings(file, lines) {
  const steps = Math.max(0, Math.ceil((lines - SIZE_LIMIT) / SIZE_STEP));
  const message = `${lines} lines (${lines}); the limit is ${SIZE_LIMIT}`;
  return Array.from({ length: steps }, () => ({ file, rule: 'file-size', line: 1, message }));
}
