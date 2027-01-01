import { spawnSync } from 'node:child_process';
import { decodeMono, envelopeOf, SR } from './audio-onsets.mjs';
import { mediaDuration } from './ffprobe.mjs';

const SILENCE_DB = -50;
const EDGE_S = 0.02;
const LEAD_S = 0.005;

/** Reads silence intervals from `silencedetect` stderr; an interval open at the end of the file closes at durationS. */
export function parseSilences(stderr, durationS) {
  const spans = [];
  let open = null;
  for (const m of stderr.matchAll(/silence_(start|end): (-?[\d.]+)/g)) {
    const t = Math.max(0, Number(m[2]));
    if (m[1] === 'start') open = t;
    else if (open !== null) { spans.push([open, t]); open = null; }
  }
  if (open !== null) spans.push([open, durationS]);
  return spans;
}

export function summarise(durationS, peakDb, spans) {
  const lead = spans.find(([a]) => a <= LEAD_S);
  const trail = spans.find(([, b]) => b >= durationS - EDGE_S);
  const silent = spans.reduce((s, [a, b]) => s + (b - a), 0);
  const r = (n) => Math.round(n * 1000) / 1000;
  return {
    durationS: r(durationS),
    peakDb,
    leadingSilenceS: r(lead ? lead[1] : 0),
    trailingSilenceS: r(trail && trail !== lead ? durationS - trail[0] : 0),
    silenceShare: r(durationS > 0 ? Math.min(1, silent / durationS) : 0),
  };
}

/** The centre of the loudest 20 ms window: where the hit of an effect lands. */
export function loudestAt(envelope) {
  const top = envelope.reduce((a, b) => (b.db > a.db ? b : a), { t: 0, db: -Infinity });
  return Math.round((top.t + (top.db > -Infinity ? 0.01 : 0)) * 1000) / 1000;
}

export function measureEffect(file) {
  const durationS = mediaDuration(file);
  if (durationS === null) throw new Error(`cannot read the sound file ${file}`);
  const r = spawnSync('ffmpeg', ['-hide_banner', '-nostdin', '-i', file, '-af', `volumedetect,silencedetect=n=${SILENCE_DB}dB:d=0.01`, '-f', 'null', '-'], { encoding: 'utf8', maxBuffer: 1 << 24 });
  const peak = /max_volume: (-?[\d.]+) dB/.exec(r.stderr);
  if (!peak) throw new Error(`cannot measure the peak of ${file}`);
  const { samples, error } = decodeMono(file, SR, { minSeconds: 0 });
  if (!samples) throw new Error(`cannot decode ${file}: ${error}`);
  return { ...summarise(durationS, Number(peak[1]), parseSilences(r.stderr, durationS)), syncS: loudestAt(envelopeOf(samples)) };
}
