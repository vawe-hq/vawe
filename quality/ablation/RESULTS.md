# Ablation results

Rule and conditions: `PREREG.md` (sha256 of the first version `9e441b92`; amendments are dated in the file). Model `sonnet`, headless, one checkout per session.

## Scorecard (automated score, 0 to 100)

| task | A full text | B domain only | C minimal root |
|---|---|---|---|
| title-sting | 90, 90, 90 | 90, 95, 94 | 93, 90, 94 |
| kinetic-type | not run | 90, 90, 90 | 90, 90, 91 |
| median | 90 | 90 (6 runs) | 90.5 (6 runs) |

- A over B: 90 vs 94 on title-sting, so A fails the 2 point rule. Delete A's extra text.
- B over C: 90 vs 90.5 over 6 runs, so B fails the rule. Delete B's extra text.
- Blinded judge (sheets only, 3 per condition, secondary): A 22.3 of 30, B 19.3, C 18.3. The gap is inside the noise of one judge on three sheets. It did not decide.
- Cost and turns were similar. C used the fewest turns on title-sting (6, 6, 6 vs 7, 8, 7 for B).

## Void run and a harness bug

Run 1 of B and C is void. The builder deleted `guides/ROUTING.md`, which `harness/cli/route.mjs` reads, so `bin/vawe new` crashed and 2 of 3 C runs made no film (score 30). B survived by working around it. The rule "text that code reads stays" was right; the builder broke it. The re-run kept the file.

## Leak audit (which docs a session opened)

Across all 15 sessions the only docs opened were the vawe-page skill (in A and B), `guides/ROUTING.md` and `prompts/showreel-one-liner.md` (named by tool output). In C, no session opened any doc. The root file is in the system prompt, so it cannot be counted as opened. Every other skill, guide and craft doc was never opened.

## What was deleted

Everything in A beyond the minimal root that no code or test reads: 4 skills, 7 guides, the harness README, the motion README, and the rest of `AGENTS.md` (7.2 KB down to 0.5 KB). 16 files changed, 1333 lines out.

Kept because code or a test parses them, so they are data and not prose: `guides/ROUTING.md`, `guides/judge.md`, `guides/ENGINE-CHANGES.md`, `taste/rules`, `taste/craft`, `taste/README.md`, `agents/vawe.md`, `skills/vawe-approve`, `skills/vawe-transitions`, `skills/vawe-critique`, `skills/vawe-page/API.md`, `.claude/skills`. A follow-up can turn each into a real data file and drop the prose around it.

## Limits

One easy task (a title sting) plus one more, a ceiling near 90, 3 runs per cell. The score measures contract, renders and determinism, not taste. The judge hints that full text may help looks. This run cannot show a taste or hard-film benefit; a harder task and a larger judged set can. The pointers in tool output now name deleted docs (the `doc-refs` gate warns).
