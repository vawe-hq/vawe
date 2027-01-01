# Sound effects

448 short effects, indexed in [index.json](index.json). `bin/vawe sound --index --measure` writes this file: do not edit it.

## Pick one

- `bin/vawe sound --index` counts the effects of each action.
- `bin/vawe sound --index whoosh` picks one and prints its `<audio>` line.
- `bin/vawe sound --index "paper tear"` lists every effect whose name, action, tags or uses hold all the words.
- In a page write `<audio data-sfx="name" data-at="s"></audio>`: the name is the file name with no extension, and the hit lands on second `s`.
- `data-on="land:#card"` and `data-gain` work as on any `<audio>`.
- Your own sounds win: a file of the same name in `films/<name>/assets/sfx/`, then in the folder of `<meta name="sounds" content="folder">`. Your file starts on the second.
- Use few effects, only where an action on screen needs one, and no bed: [taste/craft/sound.md](../taste/craft/sound.md).

## Groups

| action | files | tags |
| --- | --: | --- |
| appear | 6 | appear, burst, disappear, dissolve, flip quick, flip slow, materialise, motion graphics, natural, poof, reveal |
| boom | 15 | 808, bass, boom, cinematic, deep, drop, hit, long, low, medium, natural, reveal, rumble, short |
| card | 5 |  |
| celebration | 5 | applause, applause big, applause small, celebration, clapping, confetti, crowd, fireworks, natural, party, popper, success |
| chime | 16 |  |
| click | 6 |  |
| data | 12 | bar, chart, countup, data, decrease, land, long, medium, natural, numbers, progress, short, tick |
| digital | 20 | alert, blip, breach, clear, corrupt, data, decrypt, denied, device, digital, error, glitch, hacker, interference |
| drop | 9 |  |
| foley | 12 | card, fabric, foley, glass, material, natural, paper, plastic, slide, touch, wood |
| glitch | 5 |  |
| impact | 34 | bass, big, cinematic, crisp, deep, drop, drum, heavy, hit, impact, knock, land, light, massive |
| interface | 36 | button, clap, click, clip, firm, hover, interface, latch, medium, mouse, natural, rocker, snap, soft |
| machine | 19 | heavy, latch, light, lock, mechanical, natural, physical, ratchet, shutter, slider, switch |
| money | 7 | card tap, cash, coin, coin drop, coin spin, coin stack, coins pour, money, natural, notes, payment, register |
| motion | 5 | animation, bounce, camera, motion, natural, spin, spring, zoom, zoom in, zoom out |
| notify | 28 | alert, attention, bubble, chime, clear, correct, deflate, ding ding, error, failure, fall, fanfare, flourish, knock |
| paper | 9 |  |
| phone | 5 | buzz, call, dial, digital, keypad, mobile, natural, phone, ring classic, ring modern, vibrate hand, vibrate table, vibration |
| pop | 14 | appear, bubble, disappear, large, medium, natural, pop, small |
| pour | 3 |  |
| prop | 10 | book close, box open, doorbell, drip, foley, natural, objects, page turn, props, scissors, shop bell, splash, tape, water |
| scrape | 6 |  |
| shape | 8 | deflate, empty, fill, grow, inflate, morph, motion graphics, natural, shape, shrink, stretch, transform |
| shimmer | 9 | bright, glint, long, magic, medium, natural, reveal, shimmer, short, soft, sparkle |
| stamp | 7 |  |
| sting | 14 | airy, bold, bright, ending, logo, long, minimal, musical, natural, playful, reveal, short, signature, sting |
| swell | 22 | 1s, 2s, 4s, air, build, collapse, drop, faller, long, medium, natural, reverse, riser, short |
| switch | 8 |  |
| tap | 10 |  |
| tick | 4 |  |
| time | 6 | 321, alarm, beep, clock, clock fast, countdown, digital, natural, stopwatch, time, timer |
| tone | 8 | bell, ding, high, low, marimba, mid, musical, natural, note, step, step 1, step 2, step 3, step 4 |
| type | 19 | firm, key, keyboard, letter, long, medium, natural, quick, return, short, soft, space, steady, typing |
| whoosh | 30 | air, balanced, fast, finger, firm, glass, hard, medium, movement, natural, quick, screen, slow, soft |
| writing | 16 | chalk, draw, drawing, eraser, handwriting, highlighter, marker, natural, pen, pencil, scribble, tick, whiteboard, wipe |

## Licence and credits

Every file is CC0 1.0 or public domain, so the repository and the npm package can carry it. No credit is required. The `credit` field of each row names the author.

SFX Kit by Wyzowl (CC0 1.0): the licence text is in [LICENSE-sfx-kit.txt](LICENSE-sfx-kit.txt).

| source | licence | files |
| --- | --- | --: |
| https://commons.wikimedia.org/wiki/File:Floppy_drive_sounds.ogg | CC0 1.0 | 1 |
| https://commons.wikimedia.org/wiki/File:Pencil_scratchings.ogg | public domain | 2 |
| https://freesound.org/people/12065137/sounds/502458 | CC0 1.0 | 1 |
| https://freesound.org/people/afleetingspeck/sounds/140461 | CC0 1.0 | 1 |
| https://freesound.org/people/AlaskaRobotics/sounds/221091 | CC0 1.0 | 1 |
| https://freesound.org/people/alpinemesh/sounds/627647 | CC0 1.0 | 1 |
| https://freesound.org/people/azumarill/sounds/345056 | CC0 1.0 | 1 |
| https://freesound.org/people/carroll27/sounds/151895 | CC0 1.0 | 1 |
| https://freesound.org/people/DaleT92/sounds/244100 | CC0 1.0 | 3 |
| https://freesound.org/people/greenvwbeetle/sounds/244654 | CC0 1.0 | 1 |
| https://freesound.org/people/greenvwbeetle/sounds/244657 | CC0 1.0 | 1 |
| https://freesound.org/people/gutiyvon/sounds/465579 | CC0 1.0 | 1 |
| https://freesound.org/people/JarredGibb/sounds/248238 | CC0 1.0 | 2 |
| https://freesound.org/people/jc.sg/sounds/565642 | CC0 1.0 | 1 |
| https://freesound.org/people/jim-ph/sounds/194799 | CC0 1.0 | 1 |
| https://freesound.org/people/Jummit/sounds/528561 | CC0 1.0 | 1 |
| https://freesound.org/people/martian/sounds/19305 | CC0 1.0 | 1 |
| https://freesound.org/people/miekyj/sounds/326470 | CC0 1.0 | 1 |
| https://freesound.org/people/Millavsb/sounds/197867 | CC0 1.0 | 3 |
| https://freesound.org/people/neezen./sounds/503799 | CC0 1.0 | 1 |
| https://freesound.org/people/neezen./sounds/503812 | CC0 1.0 | 1 |
| https://freesound.org/people/ngruber/sounds/261244 | CC0 1.0 | 3 |
| https://freesound.org/people/nuncaconoci/sounds/693092 | CC0 1.0 | 1 |
| https://freesound.org/people/qubodup/sounds/60000 | CC0 1.0 | 1 |
| https://freesound.org/people/qubodup/sounds/60007 | CC0 1.0 | 1 |
| https://freesound.org/people/qubodup/sounds/60026 | CC0 1.0 | 1 |
| https://freesound.org/people/rolandseer/sounds/489008 | CC0 1.0 | 1 |
| https://freesound.org/people/scalywhale/sounds/423809 | CC0 1.0 | 1 |
| https://freesound.org/people/SpeedY/sounds/62900 | CC0 1.0 | 1 |
| https://freesound.org/people/suntemple/sounds/253168 | CC0 1.0 | 1 |
| https://freesound.org/people/thepodcastdoctor/sounds/476011 | CC0 1.0 | 1 |
| https://freesound.org/people/TubbsMedia/sounds/377124/ | CC0 1.0 | 1 |
| https://freesound.org/people/yottasounds/sounds/380137 | CC0 1.0 | 1 |
| https://freesound.org/people/yottasounds/sounds/380138 | CC0 1.0 | 1 |
| https://github.com/sgossner/VSCO-2-CE | CC0 1.0 | 14 |
| https://github.com/wyzowl/sfx-kit | CC0 1.0 | 320 |
| https://kenney.nl/assets/impact-sounds | CC0 1.0 | 14 |
| https://opengameart.org/content/100-cc0-metal-and-wood-sfx | CC0 1.0 | 3 |
| https://opengameart.org/content/100-cc0-sfx | CC0 1.0 | 8 |
| https://opengameart.org/content/50-rpg-sound-effects | CC0 1.0 | 7 |
| https://opengameart.org/content/51-ui-sound-effects-buttons-switches-and-clicks | CC0 1.0 | 6 |
| https://opengameart.org/content/54-casino-sound-effects-cards-dice-chips | CC0 1.0 | 7 |
| https://opengameart.org/content/interface-sounds | CC0 1.0 | 23 |
| https://opengameart.org/content/sci-fi-sounds | CC0 1.0 | 2 |
| https://opengameart.org/content/swishes-sound-pack | CC0 1.0 | 2 |
