# Brand marks and show graphics

How to read an entry, and how types join into a film: [README.md](README.md).

### Logo sting
- Also: logo reveal, logo animation, logo resolve
- Scale: film or last beat
- Use when: a name or mark must be remembered, at the start of a series or the end of any film.
- Not when: the viewer came for content and waits behind the logo. Then put the mark last.
- Length: 3 to 7 s ([autoae](https://autoae.online/blog/logo-sting)). Make a 2 s cut of it too.
- Beats: quiet ground 0 to 20%, build 20 to 65%, the mark locks at 65%, still hold to the end.
- Build: [logo sting](../moves/logo-sting.md), [mark trace](../moves/mark-trace.md), [shape trace morph](../moves/shape-trace-morph.md), [wordmark cascade](../moves/wordmark-cascade.md), [tracking collapse](../moves/tracking-collapse.md). Start from [matchbox-mark](../../templates/matchbox-mark/page.html), [colour-sting](../../templates/colour-sting/page.html), [kintsugi-mark](../../templates/kintsugi-mark/page.html).
- Rules: take one idea from the shape of the mark itself. End on a clean, still lockup. Put the loudest sound on the frame the mark locks.
- Avoid: particles or light rays that have no link to the mark; a lockup that is still moving on the last frame.
- See: [Jitter: logos](https://jitter.video/templates/logos/)

### Ident
- Also: station ident, channel ident
- Scale: film, made as a set
- Use when: a channel, a show or a podcast comes back every week and needs the same signature with small changes.
- Not when: it plays once. Make a logo sting.
- Length: 3 to 10 s.
- Beats: a small world 0 to 60%, the logo arrives 60 to 85%, hold.
- Build: [late-night-ident](../../templates/late-night-ident/page.html); [lens](../moves/lens.md) for a filmed screen; one page with `--param` for each variant.
- Rules: keep the mark, the sound and the timing fixed; change the scene. Design three variants before you call it a system.
- Avoid: one generic sting with the word "ident" on it.
- See: [what an ident is](https://en.wikipedia.org/wiki/Station_identification)

### Bumper
- Also: break bumper, 6 second ad
- Scale: film
- Use when: a programme goes to or comes from a break, or a paid slot allows one message in six seconds.
- Not when: the idea needs an explanation.
- Length: 5 to 6 s for the YouTube ad format ([Google Ads](https://support.google.com/google-ads/answer/2375464)). A show bumper can run to 15 s.
- Beats: hook 0 to 1.5 s, one claim 1.5 to 4.5 s, brand 4.5 to 6 s.
- Build: [scale punch](../moves/scale-punch.md), [cut on motion](../moves/cut-on-motion.md), [logo sting](../moves/logo-sting.md). Recipe: brand or product sting in [RECIPES.md](../moves/RECIPES.md).
- Rules: one message, readable with no sound, the brand on screen before the last second.
- Avoid: a 30 s ad cut down to 6 s. Write it for 6 s.
- See: [Jitter: ads](https://jitter.video/templates/ads/)

### Stinger
- Also: transition wipe, stream stinger
- Scale: part
- Use when: a big section changes and the cut must hide under something: a replay, a chapter, a stream scene.
- Not when: every cut would get one. Plain hard cuts are the default (`taste/rules/hard-cut-default.md`).
- Length: 1 to 2 s ([Elgato](https://docs.elgato.com/obs/transitions/stinger-transitions)).
- Beats: cover the frame in the first 45%, full cover at the swap, open in the last 45%.
- Build: [color block wipe](../moves/color-block-wipe.md), [liquid wipe](../moves/liquid-wipe.md), [shape morph wipe](../moves/shape-morph-wipe.md), [slice shift](../moves/slice-shift.md). For an editor or a stream, render it with alpha.
- Rules: the shape covers 100% of the frame on the swap frame. The sound peaks there.
- Avoid: one frame of the old scene that shows through; a logo so small that nobody sees it at speed.
- See: [how a stinger swaps scenes](https://docs.elgato.com/obs/transitions/stinger-transitions)

### Lower third
- Also: name strap, chyron, super
- Scale: part, over footage
- Use when: a person, a place or a product appears for the first time.
- Not when: the shot is too short to read it, or the text is really a headline.
- Length: 3 to 6 s on screen; in 0.3 to 0.6 s, out 0.2 to 0.4 s.
- Beats: line or plate, name, role, hold, a faster exit.
- Build: [lower third](../moves/lower-third.md), [mask rise](../moves/mask-rise.md), [exit fast](../moves/exit-fast.md).
- Rules: the name is larger than the role. Keep it inside the graphics safe area ([facts.md](facts.md)). Test it with the longest name you have.
- Avoid: covering the face; an entrance that eats the reading time.
- See: [sports lower thirds](https://www.schoolofmotion.com/blog/sports-lower-thirds) · [the parts of a lower third](https://en.wikipedia.org/wiki/Lower_third)

### Show package
- Also: broadcast package, brand motion kit, overlay pack
- Scale: kit
- Use when: a series, an event, a channel or a podcast needs opener, name straps, cards, stingers and an end board that match.
- Not when: there is one film. Its `DESIGN.md` and `kit/` are enough.
- Length: each part has its own.
- Beats: none: it is a system.
- Build: one token file in `kit/kit.css`, one page per part, the same `EASE` for the same job in each.
- Rules: decide type, colour and one motion habit (one way in, one way out) first. Test every part with long and short text.
- Avoid: parts that look good alone and fight each other in one programme.
- See: [standards for a graphics package](https://www.smashingmagazine.com/2010/03/graphics-package-standards-and-practices/)

### Palette reveal
- Also: colour cards, brand colours, brand sheet
- Scale: beat or short film
- Use when: a brand or a design system shows its colours, type or parts: a rebrand post, a case study beat.
- Not when: the viewer does not care about the brand's own rules.
- Length: 4 to 8 s.
- Beats: one colour fills the frame, the others join in a rhythm, names and codes appear, then one real use of them.
- Build: [color block wipe](../moves/color-block-wipe.md), [stack cover](../moves/stack-cover.md), [split reveal](../moves/split-reveal.md), [grid stagger wave](../moves/grid-stagger-wave.md).
- Rules: the area of each colour matches its real share. End on the colours in use, not on swatches.
- Avoid: six equal cards that arrive one by one at the same speed.
- See: [Jitter: brand](https://jitter.video/templates/brand/)
