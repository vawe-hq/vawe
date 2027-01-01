---
name: vawe-reference-to-template
description: "Turn a reference video and a song into an original vawe film, then into a reusable template (reference-to-template). Use when the person shares a reel, a site recording or a pin and wants a film in that style, or asks to pack a finished film as a template."
license: Apache-2.0
---

# vawe-reference-to-template: reference, song, film, template

Run this skill inside a vawe checkout. With no checkout, get one: `git clone https://github.com/vawe-hq/vawe.git && cd vawe && npm install && bin/vawe-dev doctor`.

Do the steps in order. Where a step says STOP, end your turn and wait for the person.
For a film with 3D scenes, load `vawe-threejs-film` at step 2. For the page itself, load `vawe-page`.
If the film must match the reference shot by shot, this is the wrong skill: take row 1 of `guides/ROUTING.md`.

## The request

The person can paste this to start:

```
Use vawe-reference-to-template.
Reference: [attach the video]
Song: [attach it], background music only
Vibe: [3 words, for example chrome, rainy, arcade]
Main 3D object: [for example a cassette player that opens]
Words on screen: [name + one line]
Length and shape: [20 seconds, 9:16]
```

## 1. Reference

Study the video: `bin/vawe see <ref.mp4>` writes its shots, motion, type and sound; read every grid it makes.
Reply with:

- a shot list: time, what is on screen, how it enters, how it leaves
- what code can make, what needs pictures, and what cannot be matched

Take the structure and the pace. Never take its pictures, logo, text or code.

## 2. Direction

Get the song, the vibe and the words on screen. If any are missing, ask once, all together.
Suggest a new palette and a main 3D object. Both must differ from the last film in `films/`.

## 3. Pictures

Write `films/<name>/pictures.md`: numbered prompts, ready to paste into any image tool. Each one has the subject, the style,
the light, the colours, the shape (16:9, 1:1) and "no text". Name no living artist, brand or real person.
Mark the pictures that matter most. Build every 3D object in three.js, not as a picture.

STOP until the person sends the pictures and the song.

## 4. Build

- The song is background music only: one `<audio src="assets/song.mp3" data-role="music" data-at="0">`.
- `bin/vawe sound <song>` gives the tempo and the beat grid. Find the drop and cut every scene on a beat.
- Write the board in `brief.md` in beats, one line for each scene, with the hand-over to the next scene.
- Look at stills with `bin/vawe frame <page> --at 1,2.5,6.1`. Fix what is wrong before you show anything.

## 5. Draft

`bin/vawe dev <page>` renders the draft. Check the finished file, not the page: stills from start to end, the drop on its beat,
the sound in sync (`bin/vawe sound <song> --cuts <page>`). Send the draft with a short scene list.

STOP for notes. Change only what the person asks for, then send a new draft.

## 6. HD

Render the final only after the person approves that exact draft. The person approves with `/vawe-approve`; an agent never does.
A new draft needs a new approval.

## 7. Template

Only when the person asks. Make `templates/<id>/` with these files and nothing else:

| file | what it holds |
|---|---|
| `page.html` | all words in one `WORDS` block; titles shrink to fit their space |
| `assets/` | fonts, pictures, scripts, and `CREDITS.md` with the source and licence of each one |
| `template.json` | the card: `summary` under 120 characters, `inputs` for the words, `slots` for the pictures |
| `brief.md` | the board, and how to change the words, pictures, colours and tempo |
| `poster.webp`, `preview.mp4` | the still and the clip on the card |

- Load only from the folder itself and from `../../core/`.
- Leave out the song, and any picture, footage, font or person the template has no right to share.
- Test it: change the words, swap one picture with `bin/vawe new test-<id> --template <id> --slot key=path`, and look at the stills.
