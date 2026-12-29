# Numbers, places and time

How to read an entry, and how types join into a film: [README.md](README.md).

### Big number
- Also: stat hit, counter, milestone
- Scale: beat
- Use when: one number is the news.
- Not when: it means nothing without a comparison. Make a chart.
- Length: 2.5 to 5 s.
- Beats: what it counts, the number lands, what it means.
- Build: [count up](../moves/count-up.md), [scale punch](../moves/scale-punch.md), [split flap](../moves/flap-resolve.md). Start from [stat-poster](../../templates/stat-poster/page.html).
- Rules: tabular digits. Show the number beside a size, a bar or a dot field (`taste/rules/graphic-is-subject.md`). Stop at least 1.2 s on the final value.
- Avoid: a count from 0 that ends on the last frame.
- See: [Jitter: text](https://jitter.video/templates/text/)

### Chart build
- Also: bar, line, donut chart
- Scale: beat
- Use when: the shape of the data is the claim: up, down, first, last.
- Not when: people must study many values. Give them a still.
- Length: 4 to 10 s.
- Beats: axes and title, the data draws in reading order, the key part is lit, hold.
- Build: [chart build](../moves/chart-build.md), [spotlight dim](../moves/spotlight-dim.md), [count up](../moves/count-up.md). Start from [build-times](../../templates/build-times/page.html), [stat-poster](../../templates/stat-poster/page.html).
- Rules: the title says the result. Label the marks, not a legend. Bars start at zero. Each frame between is a true chart ([Heer and Robertson](https://idl.uw.edu/papers/animated-transitions)).
- Avoid: all bars at once; a donut with more than four parts.
- See: [Jitter: charts](https://jitter.video/templates/charts/)

### Infographic
- Also: animated infographic, fact film
- Scale: film
- Use when: a few numbers and pictures make one point.
- Not when: it is a reference table.
- Length: 15 to 40 s ([Hera](https://www.hera.video/templates)).
- Beats: the question, three facts with three different pictures, the point.
- Build: [pan stations](../moves/pan-stations.md), [chart build](../moves/chart-build.md), [count up](../moves/count-up.md), [match cut](../moves/match-cut.md); recipe 12 in [RECIPES.md](../moves/RECIPES.md). Start from [till-receipt](../../templates/till-receipt/page.html).
- Rules: each fact gets the picture of its own thing: a stack, a distance, a crowd.
- Avoid: an icon, a number and a label, three times.
- See: [animation to present trends: what tests found](https://faculty.cc.gatech.edu/~stasko/papers/infovis08-anim.pdf)

### Data story
- Also: report summary, data journalism
- Scale: film
- Use when: several charts make an argument: what changed, why, so what.
- Not when: one chart answers it.
- Length: 30 to 90 s.
- Beats: the surprise, the normal state, the change, the cause, what it means.
- Build: [chart build](../moves/chart-build.md) on one canvas, [depth resolve](../moves/depth-resolve.md), [camera moves](../moves/camera-moves.md), [progress timeline](../moves/progress-timeline.md).
- Rules: the same mark means the same thing in every chart. Change one thing at a time: leave, move, enter ([Heer and Robertson](https://idl.uw.edu/papers/animated-transitions)).
- Avoid: one shape that turns into an unrelated one: it says they are linked.
- See: [animated transitions in statistical graphics](https://idl.uw.edu/papers/animated-transitions)

### Chart race
- Also: bar chart race, ranked bars over time
- Scale: film
- Use when: the ranks change often and the race is fun.
- Not when: the trend must be read. A line chart is clearer ([Built In](https://builtin.com/data-science/bar-chart-races)).
- Length: 20 to 60 s.
- Beats: explain the bars 3 s, the race, slow down at each change of leader, the final order holds 3 s.
- Build: `vawe.onFrame` with values from a table, `keys()` for the speed; [count up](../moves/count-up.md) for the date.
- Rules: 8 to 12 bars, one colour for each name, a large date.
- Avoid: one speed for the whole race.
- See: [animated charts at Flourish](https://flourish.studio/blog/animated-charts/)

### Ranking
- Also: top 5, countdown list
- Scale: film
- Use when: an order is the content.
- Not when: the order has no stated measure.
- Length: 10 to 40 s.
- Beats: the measure, last place to second, a pause, first place.
- Build: [stack cover](../moves/stack-cover.md), [split flap](../moves/flap-resolve.md), [crash zoom](../moves/crash-zoom.md), [speed ramp freeze](../moves/speed-ramp-freeze.md).
- Rules: the places before first get shorter and shorter. First gets twice the time.
- Avoid: the same card five times.
- See: [a ranking prompt](https://www.remotion.dev/prompts/threejs-top-20-games-sold-ranking-1)

### Map route
- Also: travel map, route line, location reveal
- Scale: beat or film
- Use when: place or distance matters: a trip, a delivery, growth by city.
- Not when: a place name in text is enough.
- Length: 5 to 20 s.
- Beats: wide, so people know where they are; the line draws and the camera follows; the arrival holds.
- Build: an SVG map in the page (no live map tiles), [underline road](../moves/underline-road.md), [pull back reveal](../moves/pull-back-reveal.md), [bracket callout](../moves/bracket-callout.md). Start from [transit-roadmap](../../templates/transit-roadmap/page.html).
- Rules: label only the start, the end and the stops that matter. Check borders and the map's licence.
- Avoid: a camera that never rests.
- See: [cinematic routes at Mapbox](https://www.mapbox.com/blog/building-cinematic-route-animations-with-mapboxgl)

### Timeline
- Also: history, roadmap, milestones
- Scale: film or beat
- Use when: the order and the gaps tell the story.
- Not when: the events are not linked.
- Length: 15 to 60 s.
- Beats: the whole span, four to seven events, today or next.
- Build: [pan stations](../moves/pan-stations.md), [progress timeline](../moves/progress-timeline.md), [underline road](../moves/underline-road.md). Start from [transit-roadmap](../../templates/transit-roadmap/page.html).
- Rules: one direction. True spacing, or say that it is not to scale. A large date and one line for each event.
- Avoid: twenty events.
- See: [a timeline prompt](https://www.remotion.dev/prompts/rocket-launches-timeline)

### Countdown
- Also: timer, starting soon
- Scale: film or part
- Use when: something starts at a known time: a stream, a talk, a launch.
- Not when: the deadline is invented.
- Length: 10 to 60 s; a waiting screen can run for minutes.
- Beats: a calm loop, the last 10 s get tighter, the hit.
- Build: [split flap](../moves/flap-resolve.md), [word swap slot](../moves/word-swap-slot.md), [scale punch](../moves/scale-punch.md). Start from [flap-board](../../templates/flap-board/page.html).
- Rules: tabular digits, so nothing shifts. The time left is always in view. At most 3 flashes a second ([WCAG](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html)).
- Avoid: a full-screen flash on each second.
- See: [Jitter: text](https://jitter.video/templates/text/)

### Year in review
- Also: recap, wrapped, annual report film
- Scale: film
- Use when: a person, a team or a product has a year of real numbers.
- Not when: the numbers are few or bad.
- Length: 15 to 60 s; 4 to 8 s for each number.
- Beats: a cold open, numbers that get more surprising, one summary card to share.
- Build: [count up](../moves/count-up.md), [scale through](../moves/scale-through.md), [color block wipe](../moves/color-block-wipe.md), [zoom through](../moves/zoom-through.md). Start from [till-receipt](../../templates/till-receipt/page.html), [stat-poster](../../templates/stat-poster/page.html).
- Rules: one number for each shot, each with its own picture. The last frame works as a still to post. Use `--data` for one film for each person.
- Avoid: the same card with a new number.
- See: [the engineering of Spotify Wrapped](https://engineering.atspotify.com/2024/1/exploring-the-animation-landscape-of-2023-wrapped)
