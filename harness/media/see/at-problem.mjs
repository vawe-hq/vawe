// The one message for an --at that is not one second. Pure; harness/cli/verbs.mjs loads the -math files that import it.

/** The problem with `at` as one moment in seconds, or null. A list gets the verb that takes a list. */
export function atProblem(at) {
  if (at !== '' && Number.isFinite(Number(at)) && Number(at) >= 0) return null;
  if (/[,\s]/.test(String(at).trim())) {
    return `--at takes one second, got a list: "${at}". Run it once per second, or use bin/vawe frame <page|mp4> --at ${String(at).trim().split(/[,\s]+/).join(',')} for one tile per second`;
  }
  return `--at is not a number of seconds: "${at}"`;
}

/** The seconds of a `--at` that is one second or a comma list (`1.2,3.4`). */
export function parseAtList(at) {
  return String(at).split(',').map((x) => Number(x.trim()));
}

/** The problem with `at` as a comma list of seconds, or null. */
export function atListProblem(at, name = '--at') {
  const parts = String(at).split(',');
  if (parts.every((x) => x.trim() !== '' && Number.isFinite(Number(x)) && Number(x) >= 0)) return null;
  return `${name} is not a number of seconds or a comma list of them: "${at}"`;
}
