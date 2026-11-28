---
when: the brief is unformed, "make a video about X" with no locked angle yet
answers: "diverge before you converge: five concepts sampled wide, an anti-median probability gate, a silhouette check, the three-line pitch format"
group: crosscutting
---

# PITCH: diverge before the storyboard converges

A request like "make a video about the launch" has no field to ask about yet. Asking for the message
hands the user back the blank they came to fill. Run one pitch round first, then converge.

Why: an early Hinge cut was a serif headline, two couple photos and a tagline. It rendered clean and
was still the median: the film anyone asked for "a Hinge ad" makes first. No check catches that. Only a
second question does: is this the film a hundred other attempts would land on?

## Four questions (ask yourself, do not show them)

1. What does the subject look like in its own visual world? Name the objects. A tax product is paper,
   stamps and dates. A running shoe is impact and stride.
2. What does the target emotion look like as a frame? Longing is empty space. Urgency is compression.
   Awe is one element too large for its container.
3. What does the playback surface demand? A feed fights for the first second. A lobby screen has minutes.
4. What does every other video on this subject look like? That is the anti-pattern.

## Five concepts, one per path

1. The subject's own world (a captured surface, a real number counting up).
2. The emotion staged as a frame.
3. The audience, met or deliberately broken.
4. The anti-pattern, inverted (question 4, structural opposite).
5. An unusual format: a letter, a countdown, a recipe, a front page, a map.

## The pitch card

Four plain sentences in the brief's "Pitch card", written before the concepts. They are the parts of a
great video that a model skips when it starts from the template.

| line | what it holds | why |
|---|---|---|
| message | the one thing to remember, 6 words or fewer; it is also `<meta name="message">` | one thought, not one feature |
| hook | the question the first frame raises, answered at the end | an open loop keeps the viewer; the answer is the payoff (`taste/craft/story.md`, the prime rule) |
| turn | "everyone expects X, until Y", or once, every day, until one day, because of that, until finally | a film with no turn is a list |
| peak and end | the one intense second with the message on screen, and what the last second holds | people remember the peak and the end (Kahneman, peak-end rule) |

The draft advice names a missing line (`card-missing`), a message over 6 words (`card-message-long`) and
a message with no word on screen around the spectacle second (`card-peak-message`). Advice only. Waive a
code in the page with a reason, for a wordless film. The fresh critic asks the same four questions of the
frames (`skills/vawe-critique/SKILL.md`, "The anatomy").

## Measure the defaults, then let someone else pick (no person)

1. `bin/vawe check pitch <page> --probe` (about 4 fresh sessions, 1 to 3 min) gets the request with no
   guides and writes `films/<name>/defaults.md`: the devices and first frames the runs repeat. Copy its
   "Do not do" lines into the brief's Constraints section. Do not make a film they describe, unless the
   story needs it and the Ideas row says why. Before the film exists, give the request and a folder instead:
   `bin/vawe check pitch --request "<the ask>" --out films/<name> --probe`. The prompts live in `prompts/pitch/`.
2. Write the five concepts. Then `bin/vawe check pitch <page> --pick` has a session that wrote none of
   them choose, and writes `pick.md`. Write its number in the `chosen` cell, or write in `why` what you
   know that it did not. A pick you make yourself is the one the same model would make again.
3. The two cards in the brief's Constraints section are drawn from the request. They are limits, not
   taste rules: keep both, or drop one and write the reason.

## Gates

- Run the method in `guides/IDEATE.md` for the concept: write the meaning, give each concept a device
  and a typicality number, and write four of them as the `film` row of the brief's `## Ideas` table. At
  least two concepts must sit below 0.10, or the set is not diverse: resample, push on paths 4 and 5.
- Sketch each concept as rough boxes (hero mass, type, how full the frame is). Two concepts with one
  silhouette are one concept. Replace one.

## What got rejected after the whole film was built

Each was visible earlier and cheaper. A glass film that was four frosted rectangles drifting (one line of concept text). A saturated AI-default serif (one token, in a style frame). An explainer whose first slide carried nothing (one element, in a style frame). A scroll-driven deck whose motion was the point, and missed (a sentence of concept). A film whose first two seconds held one character (one line of the beat sheet). So write the concept in one line, build two or three stills at final quality before any motion, and look at them. Render a hand-written fragment on its own (`bin/vawe frame <page> --at t`) before it goes into a film.

## Presenting

Three lines per concept: the concept, the visual world, the literal first thing on screen. Show all
five, then recommend one with a one-sentence reason. Mixing two is a valid answer. Silence accepts the
recommendation. This is one round, not an iteration loop. With no person to ask, never wait for a reply: show the round, take the recommendation and go on. With a person present, wait at the creative steps of `skills/vawe-brief/SKILL.md` ("Pitch with the person"): show the average film, ask about their world, offer concepts built from their words, write the card in their words. The chosen concept is the brief's `angle`.

Autonomous ("just build it", no person): run the same round, pick yourself, and name in one line the most typical
direction you left behind. Requester without video vocabulary: skip the pitches and give a short
decision map (where it plays, how long, what register), each with a marked default.
