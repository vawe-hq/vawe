---
name: vawe-brief
description: "Plan an HTML to video film (motion graphics as code). Turn a film request into films/<name>/brief.md: ask the person for the details that make a good film (subject, message, what to show, look), then write the brief in the measured anatomy and name the first draft command. Load when a person asks for a film and no brief.md exists yet."
effort: medium
license: Apache-2.0
---

# vawe-brief: the interview, then the brief

When you talk to the person, use plain words: describe what the viewer sees, not the harness terms (map: harness/lib/plain-words.mjs).
Run this skill inside a vawe checkout (`AGENTS.md`, `taste/`, `bin/vawe`). With none, get one: `git clone https://github.com/vawe-hq/vawe.git && cd vawe && npm install && bin/vawe-dev doctor`.

A thin request makes a thin film. Ask the person for the missing details once, at the start, then write the brief. Once the Board is filled, show the plan and end with "If you like it, type /vawe-approve".

## 0. Ask for the details

```bash
bin/vawe new <name> --request "<the ask>" --questions-json
```

This writes nothing. It prints the open details as `calls`, each call at most 4 questions in the shape of
the AskUserQuestion tool (required details first). The list is `DETAILS` in `harness/lib/measured-brief.mjs`.
Call AskUserQuestion once per call, in order, with that call's `questions` as given. Map each answer (the chosen label without "(Recommended)", or the "Other" text) to a `key: value` line in an answers file, the key being the header in lower case. Then run `bin/vawe new <name> --request "<the ask>" --answers <file>`.

If the person answers "you decide", or no person is there (hill-climb, CI), run `bin/vawe new` with `--defaults`: it guesses each open detail and names which.

When the request is thin, add one more call before the answers file: offer 2 or 3 ideas for the key beat as one AskUserQuestion question (each idea an option with its device and a one-line description, the least typical one marked Recommended). Make the ideas with `guides/IDEATE.md`; the pick goes in the `film` row of the brief's `## Ideas` table.

## 0.5 Pitch with the person

The person is the author of the idea. You draw it out of them, you do not write it for them. Wait for the person at these steps only, one round, and take the default for any question they skip. Say each step in plain words.

1. **Show the average.** `bin/vawe check pitch --request "<the ask>" --out films/<name> --probe` writes `films/<name>/defaults.md`: what blind runs make for this ask (1 to 3 min). Read the person the "Do not do" lines and ask: what is wrong with this film? What would you never do?
2. **Ask about their world.** Read `prompts/pitch/mine.md` to the person in chat. They are open questions, not a menu. Write each answer under "In your words" in the brief later, verbatim.
3. **Offer five concepts.** Use `prompts/pitch/offer.md`: five concepts built from their words, each a different device, one the opposite of the average. They pick one, mix two or rewrite one. A rewrite counts for more than a pick.
4. **Write the card in their words.** Use `prompts/pitch/card.md`: message, hook, turn, peak and end. They edit each line.
5. **Start the film from the card.** `bin/vawe new <name> --request "<the ask>" --detail message="..." --detail hook="..." --detail turn="..." --detail peak="..."`. The message goes in `<meta name="message">`, the hook is the first headline, and the turn and peak go in the Board.
6. Paste their answers from step 2 under `## In your words` in `films/<name>/brief.md`, word for word.

No person (CI, a hill-climb)? `bin/vawe check pitch --request "<the ask>" --out films/<name> --auto` has fresh sessions stand in, writes `pitch-auto.md` and prints the `bin/vawe new` call. It is a fallback: say so, and use the person's own words as soon as you have them.

## 1. Start the film

`guides/ROUTING.md` maps the request to a film type and a `prompts/<t>.md` (a real product from a URL is `brand-launch-from-url`; a song that exists is `music-video-beat-synced`; a reference mp4 is `reference-rebuild`; no brief at all is `showreel-one-liner`). Add `--from prompts/<t>.md` to the `new` call above. It writes `films/<name>/brief.md` with every default marked `[unanswered: default taken]` and the measured-brief sections (`prompts/ANATOMY.md`) with guesses marked `(guess: change me)`.

The template's question bank is for what step 0 did not cover: take each default, delete its marker, and never reopen a question (a wrong default is fixed at the critique).

## 2. Write the brief

Replace each `(guess: change me)` with a number:

- **look**: hex for ground, ink and accent, typeface and weight, cap height as a percent of frame height.
- **spec**: the Shots, Words and Objects tables (times in seconds, positions as a percent of the frame). Start a 20 to 30 s film from a RECIPES.md chain, and turn its `invent` row into the film's own moment.
- **acceptance**: pre-filled; keep the rows, fill the measured value after each draft.

A director's brief (a music video, a story) may leave the tables to the first draft; it keeps task, acceptance and gates (`prompts/ANATOMY.md`, "When a director's brief wins").
The brief starts with two drawn limits (its Constraints section). Before the concepts, run `bin/vawe check pitch <page> --probe` and copy its "Do not do" lines under them; after the five concepts, `bin/vawe check pitch <page> --pick` (`guides/PITCH.md`).
Name the genre or the reference in the directions: a brief with no anchor reads as a template. Show the three directions with `bin/vawe frame <page> --directions`, then write `picked:`.

## 3. Name the first draft

End the interview turn with the one next command: `bin/vawe dev films/<name>/page.html`. Then load `vawe-page`, and `vawe-critique` in a fresh session.
