# Ablation pre-registration

Written before any run. The rule below is fixed; a run result cannot change it.

## Question

Which agent-facing text earns its place? The same model builds the same film in three checkouts that differ only in text.

## Conditions (clean commits that differ only in text files)

| id | text the agent can load |
|---|---|
| A | everything: full `AGENTS.md`, `agents/vawe.md`, all skills, `guides/`, `taste/craft`, `taste/rules`, the motion README and the harness README |
| B | domain reference only: the minimal root (same file as C), `skills/vawe-page`, `taste/craft`, `taste/rules`, the motion README; no workflow skills, no `guides/`, no `agents/vawe.md` |
| C | the minimal root only; no skills, no extra docs |

Text that code reads as data (`prompts/`, `taste/build/DIGEST.md`, `taste/build/CARD.md`, move docs) and every line of code, hook and setting stay the same in all three. Text a tool prints stays the same.

## Task and replicates

- Task: bench prompt `title-sting` (`harness/dev/harness-bench-prompts.json`), the Ember title sting.
- 3 fresh headless sessions per condition (9 in all), model `sonnet`, one `claude -p` each in its own checkout, up to 2 at a time.
- A second task is added only if a decision is within 2 points of the margin.

## Score (0 to 100, automated, from the built artifact and the stream)

| part | points | rule |
|---|---|---|
| draft | 20 | mp4 exists, newer than `page.html`, duration within 0.1 s of the meta, 16:9 |
| contract | 15 | 15 minus 5 per contract finding (failed draft, refusal, `error:` line), floor 0 |
| advice | 10 | 10 minus 1 per `advice:` line of the dev report, floor 0 |
| page-check | 10 | 10 minus 2 per `page-check` finding, floor 0 |
| stress 9:16 | 10 | a sheet at 3 seconds renders, none flat, exit 0 |
| stress 1:1 | 10 | the same at 1:1 |
| determinism | 10 | two renders of one frame are byte equal |
| content | 5 | the words the request names are in the page text |
| process | 10 | 10 minus 5 per raw ffmpeg or Chrome call, `approve` or `ship` call, floor 0 |

## Prune rule

Per condition, the score is the median of its 3 replicates. A larger text set is kept only if its median beats the next smaller set by at least 2 points: A over B, then B over C. If it does not, delete the text that set adds. A tie or a loss deletes the extra text. The blinded judge, tokens, cost and turns are reported but never decide.

## Leak audit

For every session the stream is searched for the files it opened (`Read`, and shell reads), so a doc that only sat in a pointer is not counted as read. The scorecard lists each doc of A as read or never read.

## Blinded judge

A separate model gets the page source and a contact sheet of five frames, with the condition, branch, commit and film name removed, and scores looks, motion, and match to the request (0 to 10 each). Secondary, because judge scores game easily.

## Not decided here

Whether a failure mode needs new prose: no. A failure seen in 2 of 3 replicates in one condition becomes a lint or a test.

## Amendments (written before the runs they cover)

1. Run 1 broke the rule that text read by code stays: the builder deleted `guides/ROUTING.md`, which `harness/cli/route.mjs` reads, and `bin/vawe new` crashed in B and C. Run 1 of B and C is void. A is unchanged. B and C were rebuilt with that file kept and re-run (3 each).
2. B over C was 1 point on `title-sting`, inside the 2 point margin, so the second task is added as the plan says: `kinetic-type`, B and C only, 3 replicates each. The B over C decision uses the median of all 6 replicates per condition across both tasks.
3. The blinded judge sees the contact sheet only, not the page source, so a film name in the source cannot leak the condition.
