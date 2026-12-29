# Products on screens

How to read an entry, and how types join into a film: [README.md](README.md).

### UI demo
- Also: product demo, walkthrough, app demo
- Scale: film or beat
- Use when: the product is software and the task is easy to see.
- Not when: the interface is not finished, or the feeling matters more than the task.
- Length: 15 to 40 s ([Hera](https://www.hera.video/templates)); keep a full walkthrough under 3 minutes ([Loom](https://www.atlassian.com/software/loom/resources/guides/use-cases/product-demo)).
- Beats: the goal 10%, the steps 75%, the result 15%.
- Build: [ui focus zoom](../moves/ui-focus-zoom.md), [cursor click](../moves/cursor-click.md), [caret follow](../moves/caret-follow.md), [clip expand](../moves/clip-expand.md), [panel live sync](../moves/panel-live-sync.md); recipes 10 and 11 in [RECIPES.md](../moves/RECIPES.md).
- Rules: rebuild the real screen in HTML with real-looking data. Zoom to the part that changes. The cursor has a reason for each move.
- Avoid: a full screen at phone size; a cursor that wanders.
- See: [Loom on product demos](https://www.atlassian.com/software/loom/resources/guides/use-cases/product-demo)

### Device showcase
- Also: mockup, phone or laptop hero
- Scale: beat
- Use when: people must see at once that it is an app or a site.
- Not when: the detail inside is the point. Then drop the frame and crop in.
- Length: 3 to 8 s.
- Beats: the device settles, the screen lives, one move toward it.
- Build: [device tilt stage](../moves/device-tilt-stage.md), [lens](../moves/lens.md), [scale through](../moves/scale-through.md).
- Rules: small angles. The light on the glass follows the turn. The screen shows a real state.
- Avoid: three spinning phones; a still picture on the screen.
- See: [Jitter: devices](https://jitter.video/templates/devices/)

### Screen gallery
- Also: app screens, web gallery, bento showcase
- Scale: beat or film
- Use when: breadth is the message: many screens, a portfolio, a template set.
- Not when: one screen does the selling.
- Length: 4 to 12 s.
- Beats: many screens in motion, one comes forward, the name.
- Build: [marquee along path](../moves/marquee-along-path.md), [simple marquee](../moves/simple-marquee.md), [thumbnail grid](../moves/thumbnail-grid.md), [grid tile flip](../moves/grid-tile-flip.md), [circling elements](../moves/circling-elements.md). Start from [studio-reel](../../templates/studio-reel/page.html).
- Rules: rows move at different, slow speeds. Stop on one screen long enough to see it.
- Avoid: a wall where nothing can be read and nothing wins.
- See: [Jitter: showreels](https://jitter.video/templates/showreels/)

### AI chat demo
- Also: prompt to result, agent demo, voice search
- Scale: film or beat
- Use when: the product answers, writes or does a task from a request.
- Not when: the answer is invented and the real product could not give it.
- Length: 10 to 25 s.
- Beats: the request is typed, a short wait, the answer streams, the result is used.
- Build: [caret typing](../moves/caret-typing.md), [ai stream response](../moves/ai-stream-response.md), [agent progress](../moves/agent-progress.md), [approval gate](../moves/approval-gate.md), [model picker](../moves/model-picker.md); recipe 10 in [RECIPES.md](../moves/RECIPES.md).
- Rules: the prompt is short and real. Cut the wait to under a second. Show what changed at the end.
- Avoid: sparkles and purple light as the sign for AI.
- See: [Jitter: UI elements](https://jitter.video/templates/ui-elements/)

### Terminal demo
- Also: CLI demo, code demo
- Scale: film or beat
- Use when: the users are developers.
- Not when: the buyer does not read code.
- Length: 10 to 45 s.
- Beats: the command, output, the result, the install line.
- Build: [terminal run](../moves/terminal-run.md), [caret typing](../moves/caret-typing.md), [caret follow](../moves/caret-follow.md), [diff card](../moves/diff-card.md). Start from [terminal-demo](../../templates/terminal-demo/page.html).
- Rules: large mono type, at most 8 lines in view, dim all but the active line. Cut waiting time.
- Avoid: real output speed; a full 80 column window on a phone.
- See: [asciinema](https://docs.asciinema.org/)

### Message and notification
- Also: chat bubbles, push notification, iMessage
- Scale: beat
- Use when: news arrives in a person's day: a payment, a reply, an alert.
- Not when: there is no person in the story.
- Length: 3 to 8 s.
- Beats: quiet, it drops in, it is read, something happens because of it.
- Build: [notification pop](../moves/notification-pop.md), [glow record](../moves/glow-record.md), [card assemble](../moves/card-assemble.md).
- Rules: one message a second at most. The words sound like a person.
- Avoid: a pile of alerts, unless the pile is the problem ([overwhelm collapse](../moves/overwhelm-collapse.md)).
- See: [Jitter: devices](https://jitter.video/templates/devices/)

### Interface detail
- Also: micro-interaction, button, toggle, tab, icon state
- Scale: beat or loop
- Use when: one control shows the care in a product, or a design system shows its parts.
- Not when: it needs the page around it to make sense.
- Length: 2 to 5 s; the change itself takes 0.1 to 0.5 s ([NN/g](https://nngroup.com/articles/animation-duration)).
- Beats: rest, press, change, rest.
- Build: [cta morph press](../moves/cta-morph-press.md), [success check](../moves/success-check.md), [gooey filter](../moves/gooey-filter.md), [toggle horizon](../moves/toggle-horizon.md), [letter swap](../moves/letter-swap.md), [command palette summon](../moves/command-palette-summon.md).
- Rules: large in the frame. The exit is shorter than the entrance.
- Avoid: slow film timing on a control: it looks broken.
- See: [Jitter: buttons](https://jitter.video/templates/buttons/) · [60fps](https://60fps.design/)

### Loader
- Also: spinner, progress, empty state
- Scale: loop or beat
- Use when: a wait is part of the product, or a spinner carries a cut.
- Not when: the wait can be cut.
- Length: 1 to 3 s a cycle.
- Beats: a cycle, then a clear end state.
- Build: [skeleton reveal](../moves/skeleton-reveal.md), [spin rotation](../moves/spin-rotation.md), [success check](../moves/success-check.md), [progress timeline](../moves/progress-timeline.md), [match cut](../moves/match-cut.md).
- Rules: the end state grows out of the loader. The loop has no visible join.
- Avoid: progress that jumps back.
- See: [Jitter: UI elements](https://jitter.video/templates/ui-elements/)

### Website promo
- Also: landing page film, site scroll
- Scale: film or beat
- Use when: a site or a redesign goes live.
- Not when: the site is only a form.
- Length: 8 to 20 s.
- Beats: the first screen, a scroll that stops twice, one hover or click, the address.
- Build: [ui focus zoom](../moves/ui-focus-zoom.md), [parallax dive](../moves/parallax-dive.md), [pan stations](../moves/pan-stations.md), [device tilt stage](../moves/device-tilt-stage.md).
- Rules: scroll with stops, not at one speed. Crop to the part that is good.
- Avoid: the whole page at an unreadable size.
- See: [Jitter: websites](https://jitter.video/templates/websites/)

### App store preview
- Also: store listing video
- Scale: film
- Use when: the app has a listing page.
- Not when: it is for Apple and not captured from the app: Apple allows only footage of the app itself ([Apple](https://developer.apple.com/app-store/app-previews/)).
- Length: 15 to 30 s, 30 fps at most ([Apple](https://developer.apple.com/help/app-store-connect/reference/app-information/app-preview-specifications)).
- Beats: the best moment in 3 s, two to four features, a calm end.
- Build: `prompts/interactive-lab-capture.md`; [ui focus zoom](../moves/ui-focus-zoom.md), simple cuts.
- Rules: it starts muted, so the text carries it. No prices or dates. Google Play wants the real app within 10 s ([Google Play](https://support.google.com/googleplay/android-developer/answer/9866151?hl=en)).
- Avoid: effects that show a feature the app does not have.
- See: [Apple app previews](https://developer.apple.com/app-store/app-previews/)

### Fictional interface
- Also: HUD, FUI, sci-fi screen
- Scale: beat
- Use when: the mood is "a system at work": a film, a game, a tech teaser.
- Not when: it stands in for the real product.
- Length: 2 to 8 s.
- Beats: it wakes, one event takes the focus, the result.
- Build: [tracking-hud](../../templates/tracking-hud/page.html), example [tracking-hud](../../films/examples/tracking-hud/page.html); [bracket callout](../moves/bracket-callout.md), [text scramble decode](../moves/text-scramble-decode.md), [lens](../moves/lens.md).
- Rules: one story point that reads at a glance. Everything else is dimmer.
- Avoid: dense noise with no focus.
- See: [Territory Studio on screens in film](https://www.pushing-pixels.org/?p=9769)
