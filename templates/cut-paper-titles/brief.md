# cut-paper-titles: brief

## Inputs
- request: a 12 s title sequence for a thriller, in the cut-paper style of mid-century film titles. Film and people are invented.
- Length: 12 s. Aspect: 16:9. Sound: recorded effects only.

## Task
- what: three credits and the title of the film
- for: the opening of a short film, a trailer or a festival reel
- message: ONE KEY TOO MANY, and who made it
- spectacle: 9.0 s, the closed sheets fly apart to the title

## Style
- Flat coloured paper cut with scissors: cream `#ebe2ca`, black `#16130f`, burnt orange `#d4541f`, deep blue `#1e3a68`. Two or three per shot.
- Edges slightly wrong, a hairline cut shadow, fine paper tooth. Crude silhouettes drawn for this film: a key, stairs, a door, a hand.
- Capitals cut from paper, drawn for this film, each a little off its line.
- Motion law: stop motion at 12 fps. Pieces jerk in and are re-placed. No eased glide, no fade.

## Shots
| time | picture |
|---|---|
| 0 to 2.75 | a black key slides across orange and cream sheets; credit 1 |
| 2.75 to 5.25 | the sheet wipes down, a bar lands and becomes stairs; a small key climbs; credit 2 |
| 5.25 to 8 | blue: a door, a keyhole, a hand turns the key, the door opens; credit 3 |
| 8 to 9 | two black sheets close to a slit; a still |
| 9 to 12 | the sheets fly apart; the title is laid letter by letter |

## Sound
| second | file | on |
|---|---|---|
| 0.17 to 1.02 | card-place-1, card-slide-3, card-place-2, stamp-bookplace2 | sheets, key, credit 1 |
| 2.02 | switch-metallatch | the key rocks |
| 2.85 | paper-02 | wipe to the stairs |
| 3.2 to 4.27 | stamp-chop, stamp-bookplace2 | steps and credit 2 |
| 4.52, 4.85 | drop-chip-lay-3 | the key climbs |
| 5.33 to 6.6 | paper-bookflip2, card-place-1, stamp-bookplace2, card-slide-3 | blue sheet, door, credit 3, hand |
| 6.85, 7.44 | switch-metallatch | key in, key turns |
| 7.9, 8.1, 8.44 | paper-bookflip1, paper-02, stamp-chop | door opens, sheets close, slit shut |
| 9.02 | impact-wood-slam-02 | the sheets fly apart |
| 9.27, 9.75, 11.02 | paper-bookflip3, card-place-1, switch-metallatch | letters, key laid, key rocks |

## Edit
- Text: change the words in the element with that id. Letters A to Z, 0 to 9 and `' . , - ! ? : &` exist; accents are removed. A long line shrinks to fit. Keep a title under about 24 characters.
- Colours: the four `:root` variables.
- Length: the shot times are frame numbers at 12 fps in the script, with the sound `data-at` values.
