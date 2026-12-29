# Words

How to read an entry, and how types join into a film: [README.md](README.md).

### Title card
- Also: opener title, chapter card, video title
- Scale: beat
- Use when: the film, a chapter or a talk needs its name on screen.
- Not when: the first frame of the content already says it.
- Length: 2 to 4 s: arrival plus 0.6 s for each word (`taste/rules/readable-hold.md`).
- Beats: arrive 15 to 25%, hold still, leave fast or cut on the hold.
- Build: [mask rise](../moves/mask-rise.md), [letter stagger](../moves/letter-stagger.md), [split flap](../moves/flap-resolve.md), [outline fill](../moves/outline-fill.md), [type match cut](../moves/type-match-cut.md). Start from [swiss-concert](../../templates/swiss-concert/page.html), [sliced-type](../../templates/sliced-type/page.html).
- Rules: one motion idea for each title. The size of the type does most of the work.
- Avoid: a small eyebrow, a title and a subtitle that all fade up; an effect that hides the letters.
- See: [Jitter: video titles](https://jitter.video/templates/video-titles/)

### Title sequence
- Also: main titles, opening credits
- Scale: film or long opener
- Use when: a series, a film or a long talk needs a mood before it starts.
- Not when: it is a social post: it gets two seconds, not twenty.
- Length: 8 to 20 s on the web; under 2 minutes for film and TV ([LA Film School](https://www.lafilm.edu/blog/title-sequence-design/)).
- Beats: mood 20%, one motif grows with the credits 60%, the title 20%.
- Build: [cut-paper-titles](../../templates/cut-paper-titles/page.html), [radiant-lines](../../templates/radiant-lines/page.html), [tracking-hud](../../templates/tracking-hud/page.html); [match cut](../moves/match-cut.md) to join the scenes.
- Rules: one visual metaphor from the theme of the story. The motif changes with each credit and ends as the title.
- Avoid: a row of effects with no theme.
- See: [Spider-Verse at Art of the Title](https://www.artofthetitle.com/title/spider-man-into-the-spider-verse)

### Kinetic type
- Also: kinetic typography, stomp, type in motion
- Scale: film or beat
- Use when: the words are the message: a manifesto, a speech, a claim, a feed that plays muted.
- Not when: the text is dense, or a picture says it faster.
- Length: 6 to 30 s; 60 s needs a voice.
- Beats: one phrase for each beat: arrive 20%, hold 65%, leave 15%.
- Build: [scale punch](../moves/scale-punch.md), [word swap slot](../moves/word-swap-slot.md), [ticker takeover](../moves/ticker-takeover.md), [anchor cycle](../moves/anchor-cycle.md), [variable weight wave](../moves/variable-weight-wave.md), [smear stretch](../moves/smear-stretch.md). Recipes 8 and 13 in [RECIPES.md](../moves/RECIPES.md). Start from [sliced-type](../../templates/sliced-type/page.html), [swiss-concert](../../templates/swiss-concert/page.html).
- Rules: motion time and reading time are separate. Animate by word or line; by letter only for one short word.
- Avoid: each word with its own effect; text that leaves before it is read.
- See: [reading and kinetic type](https://open-design.ai/blog/kinetic-typography-readability/) · [Jitter: text](https://jitter.video/templates/text/)

### Type loop
- Also: looped text, repeated type, type poster
- Scale: film, loops
- Use when: a poster must move: an event, a profile, a wall screen.
- Not when: there is a story with an end.
- Length: 3 to 8 s.
- Beats: none; the last state meets the first.
- Build: [simple marquee](../moves/simple-marquee.md), [text on path](../moves/text-on-path.md), [vertical cut reveal](../moves/vertical-cut-reveal.md), [letter 3d swap](../moves/letter-3d-swap.md). Start from [sliced-type](../../templates/sliced-type/page.html), [radiant-lines](../../templates/radiant-lines/page.html).
- Rules: every cycle length divides the film length. One row carries the readable words and stays readable.
- Avoid: a visible jump at the join; equal speed in every row.
- See: [Jitter: text](https://jitter.video/templates/text/)

### Quote card
- Also: animated quote, pull quote
- Scale: beat or short film
- Use when: one person's words prove the point or are the point.
- Not when: the quote is invented, not approved, or longer than about 25 words.
- Length: 5 to 10 s.
- Beats: who speaks 0 to 10%, the quote by line 10 to 35%, hold to 80%, name and role stay to the end.
- Build: [blur word cascade](../moves/blur-word-cascade.md), [marker highlight](../moves/marker-highlight.md), [caption editorial](../moves/caption-editorial.md), [weight morph](../moves/weight-morph.md).
- Rules: highlight two or three words, not a line. Always give the name.
- Avoid: typing it letter by letter: it delays the reading.
- See: [quotes in a case study](https://hera.video/blog/case-study-video-template-motion-graphics)

### Captions
- Also: subtitles, karaoke captions
- Scale: part, over speech
- Use when: someone speaks. Many feeds start muted ([facts.md](facts.md)).
- Not when: the frame already shows the same words.
- Length: each line follows the speech; at least 0.83 s and at most 7 s ([Netflix](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215758617)).
- Beats: one line in, the spoken word lifts, next line.
- Build: [caption karaoke](../moves/caption-karaoke.md), [caption editorial](../moves/caption-editorial.md); example [captions](../../films/examples/captions/page.html).
- Rules: break lines at the end of a phrase. One place on screen for the whole film, above the platform buttons.
- Avoid: one word at a time for a long talk; a new colour for each word.
- See: [Netflix timed text guide](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215758617)

### Lyric video
- Also: lyrics, sing-along
- Scale: film
- Use when: a song has no footage, or the words are the reason to share it.
- Not when: the artist on camera is the point.
- Length: the song, or a 15 to 30 s chorus cut.
- Beats: follow the song: a quiet verse, a chorus with its own look that comes back each time.
- Build: [caption karaoke](../moves/caption-karaoke.md), [text on path](../moves/text-on-path.md), [variable weight wave](../moves/variable-weight-wave.md); `prompts/music-video-beat-synced.md`.
- Rules: take the times from the track (`bin/vawe sound`), not by eye. A word lands with the voice, never after.
- Avoid: motion on every beat; lines too long for a phone.
- See: [Jitter: text](https://jitter.video/templates/text/)

### List reveal
- Also: feature list, agenda, animated menu
- Scale: beat
- Use when: three to five short items belong together.
- Not when: there are more than five, or one of them matters more. Then show that one.
- Length: 3 to 8 s.
- Beats: the first item sets the rule, the rest follow on a stagger of 0.03 to 0.08 s, the active one is lit, hold.
- Build: [vertical cut reveal](../moves/vertical-cut-reveal.md), [word sweep](../moves/word-sweep.md), [spotlight dim](../moves/spotlight-dim.md). Start from [release-notes](../../templates/release-notes/page.html), [till-receipt](../../templates/till-receipt/page.html).
- Rules: same grammar in each line, under six words. Light one line at a time if a voice reads them.
- Avoid: icons that say nothing; items that each arrive another way.
- See: [Jitter: text](https://jitter.video/templates/text/)

### Headline highlight
- Also: news clipping, marker on an article
- Scale: beat
- Use when: an outside source says it better than you can: a press line, a paper, a review.
- Not when: you cannot show the real source and its date.
- Length: 3 to 5 s.
- Beats: the page as an object, push to the line, the marker crosses it, hold.
- Build: [marker highlight](../moves/marker-highlight.md), [ui focus zoom](../moves/ui-focus-zoom.md), [rack focus](../moves/rack-focus.md), [hand drawn notes](../moves/hand-drawn-notes.md).
- Rules: the quoted words are exact and the name of the source stays readable.
- Avoid: a made-up newspaper.
- See: [a prompt for this shot](https://www.remotion.dev/prompts/news-article-headline-highlight)

### Callout
- Also: annotation, pointer label
- Scale: part
- Use when: one detail in a picture, a product or a screen needs a name.
- Not when: the detail is already the only thing in the frame.
- Length: 2 to 4 s for each label.
- Beats: the target is marked, the line draws out, the label opens, hold.
- Build: [bracket callout](../moves/bracket-callout.md), [underline draw](../moves/underline-draw.md), [spotlight dim](../moves/spotlight-dim.md), [hand drawn notes](../moves/hand-drawn-notes.md). Start from [patent-drawing](../../templates/patent-drawing/page.html), [tracking-hud](../../templates/tracking-hud/page.html).
- Rules: the line starts at the target and ends at the text. At most three labels on screen.
- Avoid: lines that cross; labels that move while they are read.
- See: [call-outs at Mixkit](https://mixkit.co/free-premiere-pro-templates/)

### End card
- Also: outro, call to action, end screen
- Scale: last beat
- Use when: the viewer has a next step: an address, a command, a date.
- Not when: the film is a piece of art or a loop.
- Length: 2 to 5 s. A YouTube end screen needs a calm last 5 to 20 s, in a video of 25 s or more ([YouTube](https://support.google.com/youtube/answer/6388789)).
- Beats: the mark, one action, the address, then stillness.
- Build: [cta pop](../moves/cta-pop.md), [cta morph press](../moves/cta-morph-press.md), [calm lockup](../moves/calm-lockup.md), [ui strip away](../moves/ui-strip-away.md), [thanks sweep](../moves/thanks-sweep.md).
- Rules: one action. Leave room where the platform puts its own buttons.
- Avoid: three links; a card that leaves before the address is read.
- See: [YouTube end screens](https://support.google.com/youtube/answer/6388789)
