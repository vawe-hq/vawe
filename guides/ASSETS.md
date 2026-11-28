# Real pictures and sounds from the web

Use this at stage 3 (design system and kit), before you draw anything. If the film shows a real thing (food, a place, a tool, a face of a material), find a real picture of it first. A drawn shape stands in only when no picture exists.

## Find, get, use

```
bin/vawe check assets --search "coffee beans closeup"            # images: CC0, public domain, CC BY only
bin/vawe check assets --search "pouring coffee" --kind audio
bin/vawe check assets --get <id> --kind image --film films/<name> --query "coffee beans closeup"
bin/vawe check assets films/<name>/page.html                      # what the page uses, what is unlisted, what needs a credit
```

- The source is Openverse (no key). Licences kept: CC0, public domain, CC BY. NC, ND and SA are dropped, because a film is shared.
- Each download goes to `films/<name>/assets/web/` with a row in `manifest.json` (title, maker, licence, source page, hash) and a line in `CREDITS.md`. Use it in the page as `assets/web/<file>`: `<img>`, `background: url(...)`, or `<audio src=...>`.
- A CC BY file needs its credit shown with the film. Keep `CREDITS.md` next to the page and name it in the end line or the post.

## Use them heavily

- A real picture as a full ground (a photo, dimmed, under the live thing) beats a flat colour and a drawn shape. Try the photo first.
- Let a picture carry a cut: the wipe panel is the picture that becomes the next ground.
- Put a recorded effect on each action (`<audio src="assets/web/<file>" data-at="s">`). Search by the action: pour, peel, click, whoosh.
- Look at the picture before you build on it: read the downloaded file at full size, and keep only a sharp, well lit one.
- A photo is not a reference film. Do not copy a person's photo of a person; take objects, materials and places.

## Limits

- Files over 30 MB are refused. Only https downloads.
- Search words matter more than the filter: try the material (`crema`, `grounds`), the process (`roasting`) and the object (`kettle`) as separate searches.
- The audit prints `no picture or clip in the page` when a film has none. That is advice, never a gate.
