# washing-line-lyrics: brief

## Task
What: a 14 s lyric video, 16:9. For: a band or a singer who wants their own four lines on screen.
Message: a whole verse hung out to dry.
Spectacle: at 11.6 s the camera pulls back and all four washing lines show the verse in one gust.
Type: lyric video.

## Style
A sunlit washing yard on a blue limewashed brick wall. Each word is printed on a piece of laundry (towel, shirt, tee, frock, slip, hanky) held by two wooden pegs on a sagging line with pulleys. Cloth unrolls on its beat, swings, settles, folds with shade, and casts a soft shadow.
Palette: wall #2d55a0, linen #f4ecd9, tomato #df4f34, mustard #efb336, mint #a3d6c2, pink #f0a0ac, ink #17254a.
Face: Fraunces 900.
Song: original words, written for this film.

## Shots
| time | what |
|---|---|
| 0 to 2.9 | line one pegs word by word, the camera draws back as the line fills |
| 2.9 to 5.9 | down to line two |
| 5.9 to 8.7 | down to line three |
| 8.7 to 11.4 | down to line four |
| 11.5 to 14 | pull back to the whole verse, title tag, one last gust |

## Sound
Add the user's own song. Set each word's second in `#song` to match it. Cues:
| second | action | lands on |
|---|---|---|
| 0.35 | wooden peg snap | the first word |
| 5.9 | cloth flap | the drop to line three |
| 9.25 | wooden peg snap | "come" |
| 11.6 | long wind gust | the pull back |
| 12.4 | soft paper tap | the title tag |

## Edit
Words and their seconds are in `#song`: one `li` for each line, `data-times` holds one second for each word. Four lines fit. Move the first word of a line at least 0.7 s after the last word of the line before. The title tag is `#title` and `#artist`. Colours are in `:root`.
