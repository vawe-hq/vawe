<p align="center">
  <a href="https://vawe.dev"><img alt="vawe skills: six agent skills from a video request to a render" src="assets/banner.png" width="100%"></a>
</p>

<p align="center">
  <a href="https://github.com/vawe-hq/skills/blob/main/LICENSE"><img src="https://img.shields.io/github/license/vawe-hq/skills?style=flat" alt="License"></a>
  <a href="https://github.com/vawe-hq/skills/stargazers"><img src="https://img.shields.io/github/stars/vawe-hq/skills?style=flat" alt="GitHub stars"></a>
  <a href="https://github.com/vawe-hq/skills/commits/main"><img src="https://img.shields.io/github/last-commit/vawe-hq/skills?style=flat" alt="Last commit"></a>
</p>

<p align="center"><b>Agent skills that take a coding agent from a film request to a rendered mp4.</b></p>

<p align="center">
  <a href="https://vawe.dev">vawe.dev</a> |
  <a href="https://vawe.dev/docs">Docs</a> |
  <a href="https://github.com/vawe-hq/vawe">vawe</a>
</p>

# vawe skills

Agent skills for [vawe](https://github.com/vawe-hq/vawe), the open-source framework that renders
one HTML page to an mp4. They take a coding agent from a film request to a brief, a page, a critique
and a re-render.

| Skill | Use it when |
|---|---|
| `vawe-page` | you write or edit the film's `page.html`; start here |
| `vawe-transitions` | you plan what carries over at each cut |
| `vawe-gradients` | the film needs a new moving gradient, a glow, foil, a ribbon of light, or a ground that moves with the music |
| `vawe-reference-to-template` | the person shares a reel and a song and wants an original film in that style, or a template |
| `vawe-threejs-film` | the film has 3D scenes built in code, cut to a song |
| `vawe-critique` | you review a rendered film in a fresh session |
| `vawe-approve` | the person approves a draft for the final render |

## Install

Any agent the `skills` CLI supports:

```bash
npx skills add vawe-hq/skills
```

Claude Code, as a plugin:

```bash
claude plugin marketplace add vawe-hq/skills
claude plugin install vawe@vawe-skills
```

The skills run inside a vawe checkout. Get one with:

```bash
git clone --filter=blob:none https://github.com/vawe-hq/vawe.git && cd vawe && npm install && bin/vawe-dev doctor
```

## Where to change them

This repository is a copy. The skills live in
[vawe-hq/vawe/skills](https://github.com/vawe-hq/vawe/tree/main/skills), and a workflow copies them
here on each change. Open issues and pull requests there.

Apache-2.0. Docs: [vawe.dev/docs](https://vawe.dev/docs).
