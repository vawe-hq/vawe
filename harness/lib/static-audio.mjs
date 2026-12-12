// Pure static parser for <audio> tags and duration/loudness meta in a page.html,
// avoiding a headless Chrome launch on native renders when audio cues are static.

const ATTR_RE = /([a-zA-Z_:][\w:.-]*)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+)))?/g;

function parseAttrs(tag) {
  const out = {};
  for (const m of tag.matchAll(ATTR_RE)) {
    const key = m[1].toLowerCase();
    out[key] = m[2] ?? m[3] ?? m[4] ?? '';
  }
  return out;
}

const numAttr = (a, k, d) => {
  if (!(k in a)) return d;
  const v = parseFloat(a[k]);
  return Number.isFinite(v) ? v : d;
};

/**
 * Returns { tracks, loudness, duration } if the page's audio can be resolved statically without Chrome,
 * or null if Chrome is needed (data-on, unmuted <video>, duration=auto, or dynamic audio creation). Pure.
 */
export function parseStaticAudioHtml(html) {
  if (/data-on\s*=/.test(html)) return null;
  if (/createElement\s*\(\s*['"]audio['"]\s*\)/i.test(html)) return null;
  const videos = html.match(/<video\b[^>]*>/gi) ?? [];
  if (videos.some((v) => !/\bmuted\b/i.test(v))) return null;

  const durMeta = /<meta\b[^>]*name=["']duration["'][^>]*content=["']([^"']+)["']|<meta\b[^>]*content=["']([^"']+)["'][^>]*name=["']duration["']/i.exec(html);
  const durRaw = durMeta?.[1] ?? durMeta?.[2] ?? '';
  const duration = parseFloat(durRaw);
  if (!(duration > 0)) return null;

  const loudMeta = /<meta\b[^>]*name=["']loudness["'][^>]*content=["']([^"']+)["']|<meta\b[^>]*content=["']([^"']+)["'][^>]*name=["']loudness["']/i.exec(html);
  const loudVal = parseFloat(loudMeta?.[1] ?? loudMeta?.[2] ?? '');
  const loudness = Number.isFinite(loudVal) ? loudVal : null;

  const audioTags = html.match(/<audio\b[^>]*>(?:[\s\S]*?<\/audio>)?/gi) ?? [];
  const tracks = audioTags.map((block) => {
    const open = block.match(/<audio\b([^>]*)>/i)?.[1] ?? '';
    const a = parseAttrs(open);
    const sourceSrc = block.match(/<source\b[^>]*src=["']([^"']+)["']/i)?.[1] ?? null;
    const loop = 'loop' in a;
    return {
      src: a.src || sourceSrc || null,
      synth: a['data-synth'] || null,
      on: null,
      length: numAttr(a, 'data-length', null),
      dur: numAttr(a, 'data-dur', null),
      to: numAttr(a, 'data-to', null),
      hp: numAttr(a, 'data-hp', 0),
      lp: numAttr(a, 'data-lp', 0),
      at: numAttr(a, 'data-at', 0),
      gain: numAttr(a, 'data-gain', null),
      fadeIn: numAttr(a, 'data-fade-in', 0),
      fadeOut: numAttr(a, 'data-fade-out', 0),
      trim: numAttr(a, 'data-trim', 0),
      trimEnd: numAttr(a, 'data-trim-end', null),
      duck: numAttr(a, 'data-duck', null),
      role: a['data-role'] || (loop ? 'music' : null),
    };
  });
  return { tracks, loudness, duration };
}

/** Single-pass mono PCM analysis: { seconds, peakDb, lead } from decoded f32le samples at `rate`. Pure. */
export function analyzeMonoPcm(pcm, rate, { leadLevel = 0.03, prerollS = 0.002 } = {}) {
  const seconds = pcm.length / rate;
  let peak = 0;
  for (let i = 0; i < pcm.length; i++) {
    const v = Math.abs(pcm[i]);
    if (v > peak) peak = v;
  }
  const peakDb = peak > 1e-6 ? Number((20 * Math.log10(peak)).toFixed(2)) : -120;
  let lead = 0;
  if (peak > 0) {
    const first = pcm.findIndex((v) => Math.abs(v) >= leadLevel * peak);
    if (first >= 0) lead = Math.max(0, Number((first / rate - prerollS).toFixed(4)));
  }
  return { seconds, peakDb, lead };
}
