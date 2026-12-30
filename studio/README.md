---
when: changing the studio UI, adding a panel, or working out where its code lives
answers: "what studio/ is: the local live preview for a page film, and where its server, source editor and UI live"
group: engine
---

# studio/

The live scrubbable preview for one page film: a static server that serves the page with the render
clock installed, a scrub bar, and in-place editing of the page's tunable literals.

```
bin/vawe dev films/<name>/page.html --studio [--port 8799]
```

Open the printed URL, leave it running (Ctrl-C to stop). The page is seeked, never played, by the
same clock and seek code the renderer uses (`core/engine/page-clock.js`, `core/engine/page-seek.js`).

## Layout

```
studio/
  page-server.mjs   the http server: serves the page framed by aspect, the edit and undo routes
  page-source.mjs   parses the page (acorn) into its tunable literals and applies an edit in place
  chat.mjs          the Claude Code run behind the chat, streamed to the studio UI
  ai-routes.mjs     which AI tool runs, and one message with its attachments
  ai-providers.mjs  the other AI command line tools, and the page snapshots for undo
  asset-routes.mjs  the asset list and the one upload route
  refs.mjs          saves pasted files in the film and names them to the agent
  ui/
    page-studio.html  the markup
    page-studio.css   the styling
    page-chat.js      the chat: send, stop and the state the composer shows
    chat-attach.js    paste, drop and file button, and the chips
    chat-providers.js the AI tool choice, and the no-tool and offline banner
    chat-reply.js     one reply: streaming, done with undo, failed or stopped with retry
    refs-model.js     limits, link detection and what each AI tool can read; shared with the server
    page-eases.js     the named eases: read from the page, written in the form each place takes, curve samples
    page-ease-menu.js the ease picker: a curve per ease, hover or focus tries it in the preview, a click writes it
```

A tunable is a literal in the page: a `[[f, v], ...]` table, a `@keyframes` stop, an
`element.animate` keyframe or a `:root` custom property. The studio changes that text and nothing
else, so a save that changes nothing is a zero-byte diff.

## Pasted material

Paste (Cmd+V), drop or add a file in the chat. Pictures, clips, SVG and long text are saved in
`films/<name>/refs/`, which Git ignores. The server reads the type from the file content. SVG is saved as
`.svg.txt`, so the browser never runs it. The limits are in `ui/refs-model.js`.

The studio never fetches a pasted link. With Claude Code, a message with a link lets the agent read that
host, and no other, with WebFetch. For a clip the studio makes a sheet of still frames, because the agent
cannot play video.

Claude Code runs with `--restricted` and `--strict-mcp-config`: no shell, no MCP server and no user settings.
