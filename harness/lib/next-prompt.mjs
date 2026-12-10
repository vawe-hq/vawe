// Stage-aware recommended next prompt for the person working on a film.
// Pure: one owner for the copy-pasteable prompt shown by hooks, bin/vawe, MCP replies, and Studio.

const PROMPTS = {
  brief: (n) => ({
    label: 'Write the brief',
    forUser: `Create the brief for ${n}: what is the one message viewers should remember, who watches it, and where will it play?`,
  }),
  study: (n) => ({
    label: 'Study reference frames',
    forUser: `Study 4 to 6 reference frames for ${n}, inspect each at full size, and record what we are taking in brief.md.`,
  }),
  moves: (n) => ({
    label: 'Study reference cuts',
    forUser: `Inspect the cuts on 2 reference films and log 3 motion moves and grammar patterns into ${n}'s brief.md.`,
  }),
  technique: (n) => ({
    label: 'Decide the rendering technique',
    forUser: `Decide the rendering technique for ${n} yourself, without asking me: read taste/craft/technique.md, compare at least 2 candidates per look against what the look needs, pick one, and record why in the Technique table of brief.md.`,
  }),
  design: (n) => ({
    label: 'Build design system and kit',
    forUser: `Write DESIGN.md and the reusable kit/ parts for ${n} based on our reference study.`,
  }),
  skills: (n) => ({
    label: 'Pick visual skills',
    forUser: `Pick and read the ui-skills for each missing rung in ${n}'s DESIGN.md and record each decision.`,
  }),
  states: (n) => ({
    label: 'Build scene states',
    forUser: `Build the static scene states in films/${n}/page.html from the kit and render the key frames so we can check composition.`,
  }),
  cut: (n) => ({
    label: 'Fill the cut list',
    forUser: `Review the footage contact sheets for ${n} and fill the Cut list with in/out seconds and why each clip stays.`,
  }),
  ideas: (n) => ({
    label: 'Brainstorm scene ideas',
    forUser: `Fill the Ideas ledger for ${n} with 4 distinct visual ideas per scene and choose the strongest one for each.`,
  }),
  board: (n) => ({
    label: 'Build the storyboard',
    forUser: `Complete the timing, transitions, big moment, and sound cues in ${n}'s Board and generate the storyboard to review.`,
  }),
  plan: (n) => ({
    label: 'Review the plan',
    forUser: `Show me the directions board and storyboard for ${n} so I can pick a direction and approve the plan.`,
  }),
  draft: (n) => ({
    label: 'Render the draft',
    forUser: `Animate ${n} from the approved storyboard and render a draft video I can watch.`,
  }),
  motion: (n) => ({
    label: 'Run the movement check',
    forUser: `Inspect every cut of ${n} at pacing-matched 30/60fps, fix anything that reads flat, and fill Motion pass.`,
  }),
  critique: (n) => ({
    label: 'Run fresh critique',
    forUser: `Run a fresh critique of ${n}'s draft in a clean session and report the top findings with exact seconds.`,
  }),
  approve: (n, mode) => ({
    label: 'Review and approve',
    forUser: `Show me ${n}'s draft and critique summary; if it looks good, I will type ${mode === 'mcp' ? '/vawe-agent:approve' : '/vawe-approve'}.`,
  }),
  ship: (n) => ({
    label: 'Render the final video',
    forUser: `Render the 60fps final video for ${n} and wait for it to finish.`,
  }),
  judge: (n) => ({
    label: 'Judge the final render',
    forUser: `Run a fresh judge pass on ${n}'s final video and report the scores.`,
  }),
  clip: (n) => ({
    label: 'Render move clip',
    forUser: `Render the move demo clip for ${n} and inspect the contact sheet.`,
  }),
  test: (n) => ({
    label: 'Check test frame',
    forUser: `Inspect the target second of ${n}'s test page at full size and verify the visual change.`,
  }),
};

/** The recommended next prompt for the person at `stage` of film `name`. Pure. */
export function recommendedPrompt({ stage, name = 'this film', mode = 'cli' } = {}) {
  const fn = PROMPTS[stage];
  if (!fn) return null;
  return { stage, ...fn(name, mode) };
}

/** One formatted shell/hook line for a recommended prompt, or null when absent. Pure. */
export function formatPromptLine(rec) {
  return rec?.forUser ? `  recommended prompt: "${rec.forUser}"` : null;
}
