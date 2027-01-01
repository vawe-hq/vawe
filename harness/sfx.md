# SFX: sourcing, beat-fitting and frequency tuning

A sound effect is not a file dropped at a timestamp. It is a timed event fitted to the exact beat or cut window, stretched without shifting its pitch, tuned so its frequency range stays intact, and auditioned with your own ears before shipping.

## 1. Where to get real SFX (agent-ready sources)

Prefer real recorded effects over synth voices (`taste/craft/sound.md`). Look in the kit first: `<audio data-sfx="name" data-at="s">` plays a sound of [sounds/](../sounds/README.md) with its hit on that second, with no download and no fit. Use the sources below only when the kit has nothing that fits. Always check the licence and record the source in `brief.md` (and `films/<name>/assets/sfx/credits.json` when shipping).

| source | licence | best for | how an agent fetches it |
|---|---|---|---|
| **Mixkit** (`mixkit.co/free-sound-effects/`) | Mixkit Free SFX (commercial ok, no attribution, no standalone redistribution) | product launch whooshes, tech slides, cinematic risers, deep impacts, sweeps | Curl category pages (`whoosh`, `transition`, `cinematic`, `impact`, `technology`), parse `assets.mixkit.co/active_storage/sfx/<id>/<id>-preview.mp3` with its `<h2>` title, download directly into `films/<name>/assets/sfx/`. |
| **Kenney** (`~/.vawe/sfx/kenney/` or `kenney.nl/assets?q=audio`) | CC0 (public domain) | UI clicks, taps, glass/wood/metal impacts, interface audio | Already cached locally in `~/.vawe/sfx/kenney/` (`impact-sounds`, `interface-sounds`, `ui-audio`). |
| **Pixabay SFX** (`pixabay.com/sound-effects/`) | Pixabay Content License (irrevocable, commercial ok) | risers, foley, atmospheric hits, tech sweeps | Search by keyword, download MP3/WAV, keep licence note. |
| **Freesound** (`freesound.org`) | Filter strictly to **CC0** or **CC BY** (never CC ND or CC NC) | real mechanical foley, switches, paper, camera shutters, organic textures | Filter by `license:"Creative Commons 0"`, download WAV/MP3. |
| **VSCO 2 Community Edition** (`github.com/sgossner/VSCO-2-CE`) | CC0 | real orchestra hits: drums, timpani, bells, triangle, piano, marimba, cymbal | Curl one file from `raw.githubusercontent.com/sgossner/VSCO-2-CE/master/<path>`, then trim and fade. |
| **Wikimedia Commons** (`commons.wikimedia.org`) | CC0 or public domain, per file | machines, tools, bells | Search the File namespace, read the licence on the file page. |
| **soundeffect-lab** (`soundeffect-lab.info`) | Free commercial use (Japanese site, no attribution required) | ultra-crisp UI clicks, transitions, Japanese broadcast accents | Browse UI and transition categories; clean dry transients. |
| **Sonniss GDC** (`sonniss.com/gameaudiogdc`) | Royalty-free commercial | cinematic hits, mechanical foley, studio-grade whooshes | Local archive if downloaded. |

The files in `sounds/` and `templates/*/assets/sfx/` are given to other people as files: use CC0 or public domain only. The Mixkit, Pixabay and Sonniss GDC terms do not allow that. Never commit third-party commercial-restricted SFX packs as standalone redistributable files in a public repo; keep them in the film's `assets/sfx/` folder or gitignored when the licence forbids redistribution.

## 2. Fit every SFX to its beat (default rule)

A raw 2.8 s whoosh dropped on a 0.75 s cut smears across the next scene and breaks the rhythm. Every SFX must be fitted to the exact duration of the beat, transition, or move it scores.

### Two ways to fit (both preserve pitch by default)

1. **In `page.html` (offline mixer, live-tunable):**
   ```html
   <audio src="assets/sfx/whoosh-fast.mp3" data-at="6.95" data-dur="0.75" data-gain="-11"></audio>
   <audio src="assets/sfx/riser.mp3" data-at="16.20" data-to="17.20" data-hp="70" data-lp="11000" data-gain="-12"></audio>
   ```
   - `data-dur="<seconds>"` (or `data-to="<end_s>"`, which sets `dur = to - at`) automatically **pitch-preserving time-stretches** the trimmed, lead-skipped SFX using chained `atempo` stages (`0.25x` to `4.0x`) so it fills the exact beat window without changing pitch.
   - An 8 ms anti-click fade (`CUT_FADE`) is applied automatically at trimmed/stretched boundaries.
   - `data-hp="<Hz>"` and `data-lp="<Hz>"` shape the frequency band after stretching.

2. **Pre-baked into `assets/sfx/` with `bin/vawe sound --sfx`:**
   ```bash
   bin/vawe sound ~/Downloads/whoosh.mp3 --sfx --film films/my-film/page.html \
     --dur 0.75 --hp 65 --lp 12000 --peak -6 --name cut-23-whoosh
   ```
   This trims leading silence, stretches to `0.75 s` while keeping pitch, shapes the frequency band, normalizes peak to `-6 dBFS`, and prints both the resulting duration and the **spectral centroid before vs after** (`Hz`) so you can verify the tone stayed in the same frequency range.

## 3. Tuning after stretching (keep the frequency range honest)

WSOLA time-stretching (`atempo`) preserves fundamental pitch, but extreme ratios change perceived timbre:
- **Stay within `0.4x` to `2.5x` whenever possible** (hard safe limit `0.25x` to `4.0x`). If a 4 s riser needs to fit 0.6 s, trim the best 1.2 s tail first with `--trim` before stretching `2x`.
- **Check the spectral centroid (`Hz`):** `bin/vawe sound --sfx` reports `centroid: <before> Hz -> <after> Hz`. If stretching drifted the centroid by more than ~20% or left harsh metallic shimmer:
  - **Stretched slower (`rate < 1`):** can create sub-mud below 50 Hz or grainy high flutter. Apply `--hp 60 --lp 11000` (or `data-hp="60" data-lp="11000"`).
  - **Sped up (`rate > 1`):** transients get brighter and sharper. Tame brittle top end with `--lp 9500` and lower `data-gain` by 1 to 2 dB.
  - **Pitch intent:** only use `--pitch <semitones>` when you intentionally want a darker (-2 to -5 st) or brighter (+2 to +4 st) character on top of the beat stretch.

## 4. Audition with your own ears

Numbers catch clipping and silence, not taste. Before locking a mix:
1. Audition individual tuned files directly on macOS: `afplay films/<name>/assets/sfx/<file>.mp3`.
2. Inspect cue placement and levels visually: `bin/vawe sound films/<name>/page.html --waveform`.
3. Render a draft (`bin/vawe dev <page>`) and listen to the transitions:
   - Do risers peak on the exact cut frame (`data-to="<cut_s>"`), leaving a breath before the impact?
   - Does every whoosh end as the transition settles rather than bleeding over the next title?
   - Does the mix sit cleanly in `-24` to `-16 LUFS` with true peak under `-10 dBFS`?
