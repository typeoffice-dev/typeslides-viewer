# Changelog

Every breaking change to `typeslides-embed`'s JavaScript interface. Versions follow the
workspace's.

## Unreleased

### Added

- The animation display: `view.setAnimationTags(on)` draws the order tags on the slide shown (and
  `view.run("animations")` toggles them), `await view.effects(slide?)` reads a slide's effect rows,
  `view.selectEffect(shape | null)` selects a shape with an effect on the canvas,
  `view.playEffects({ from? })` and `view.stopEffects()` play and stop the slide's animations. The state
  has `animationTags` and `effectsPlaying`, and the events `effectSelected` and `effectsEnded`.
- `view.goTo(index, { drawn: true })` resolves to `{ slide }` once the slide is drawn on the canvas, and
  rejects with `cannot-draw` (the slide failed) or `superseded` (another slide was shown first); without
  the option `goTo` resolves at once with nothing, as before.
- `view.prepare(index)`: draws the slide at the size the canvas shows now and resolves to `{ slide }` once
  it is drawn, so going to it takes its picture from the cache. Rejects with `no-deck`, `no-slide`,
  `not-ready` (no slide was drawn yet) or `cannot-draw`.
- The `slideDrawn` event `{ mode: "normal" | "show", slide, step }`, told when the canvas has drawn the
  slide shown whole (with its fonts, at the size shown), once for each time the state's `drawing` went off;
  `step` is the show's step, `null` in the normal view.
- While the rest of a presentation opened with `start` is built, `goTo`, `prepare` and `thumbnail` do not
  wait: the slide asked for is built first and the rest of the build starts again after it.

### Changed

- `view.exportPptx()` states in the package when it was exported (`dcterms:modified`), by the browser's
  clock. A presentation nothing changed in still comes back as it was opened.
- A video or a sound at an address on the web plays only when a person presses it: a slide that starts
  one by itself keeps its poster with a play mark, and no frame is made. A press on one whose address
  `options.onlineVideo` does not allow is handled as a press on a hyperlink with that address: a `link`
  event, and with `links: "open"` a new tab.
- The state's `drawing` is also on while the slide shown waits for fonts that are not here (a prompt, a
  fetch under way), and is kept for the slide and step of a show. It goes off when the slide is drawn with
  its fonts.
- `open(bytes, { start })` and `openFiles(files, { start })` resolve once the slide shown first is drawn
  (the state's `drawing` is off then), not when it is built; a slide that waits for fonts resolves with
  `drawing` on.

- `view.open(bytes, { name, start })` and `view.openFiles(files, { name, start })`: with `start`, a
  slide number from 0, the slide is shown as soon as it is built and the rest of the presentation
  is built after it, between the frames. The open resolves with `{ slides, start, building: true }`
  once that slide is shown; a `deck-ready` event `{ slides }` and `view.built()` (a Promise of
  `{ slides }`) tell when the whole presentation is built, and the state's `building` is `true` in
  between. A call that needs the whole presentation (`run`, the calls that take a value,
  `exportPdf`, `thumbnail`) waits for it in the order it was made, a `queued` event `{ call, command }`
  says so, and `can` and `commands()` answer that no command runs. A `start` past the last slide
  opens the last; a `start` that is no slide number is rejected with `bad-arguments`. Without `start`
  nothing changes.
- `createView`'s `options.onlineVideo`: no online video plays by default; `true` lets the
  providers `youtube-nocookie.com` and `player.vimeo.com` play, `{ origins: [host or origin, ...] }`
  the hosts listed and their subdomains. Only an `https` address on the default port that is not
  the page's own origin gets a frame; the frame's sandbox, `referrerpolicy="no-referrer"` and
  `allow` are fixed and it never has a `srcdoc`. The viewer's own web page lets any other origin's
  `https` video play, as before.
- `view.thumbnail(index, width, { priority, signal })`: the slide drawn `width` pixels wide, as a
  Promise of `{ index, key, width, height, pixels }`, `pixels` a `Uint8ClampedArray` of straight RGBA
  bytes. It is drawn the way the grid of all slides draws its previews, one a still frame, the lowest
  `priority` first; an aborted `signal` rejects a request not yet drawn with `cancelled`. Other rejection
  codes: `no-deck`, `no-slide`, `bad-arguments`, `superseded` and `cannot-draw`.
- A call made while 4096 calls wait for the next frame is rejected with `busy`; the host calls
  again once the calls before it settled.

- `view.fontHosts()`: the domains the view fetches fonts from, as a Promise of an array of strings, each
  once, in lower case and without scheme, port or path: the domain of `fontsUrl` resolved against the
  page's address (the page's own server when it is relative) and the domains of the `hosted` index's
  `url`s. It reads and changes nothing.
- `view.fontOrigins()`: the base addresses the view fetches fonts from, as a Promise of an array of
  strings, each once: `scheme://host[:port]/path/` of the folder of `fontsUrl` resolved against the
  page's address and of each `hosted` `url`, with no file name, query, fragment or credentials. It
  reads and changes nothing; the viewer's bars and settings page give the same addresses.

### Changed (breaking)

The embedding is the viewer run without its frame; the earlier embedding (`Host`, `SlideView`,
`ViewEvent` in Rust and `Embed`, `EmbedView` in JavaScript) is gone, and so are its names where
the viewer has the same thing under another one.

| Before | Now |
| --- | --- |
| `Embed.create(fontsUrl, options?)` and `embed.attach(canvas)` | `load({ glue, wasm })` once, then `create(canvas, { fontsUrl, hosted, language })` for each canvas: one view, one instance of the module, one deck |
| `embed.open(bytes, options?)` answering the slide count | `await view.open(bytes, { name })` resolving with `{ slides }`; a password, an integrity check or a repair is a `prompt` event answered with `run("answer-password" \| "answer-integrity" \| "answer-repair", ...)`, and `run("cancel")` rejects the open with `cancelled`; an open that cannot be read rejects with the viewer's refusal code |
| `view.goTo(i)` | `view.goTo(i)`, now a Promise |
| `view.setMode("view" \| "read" \| "edit")` | `"view"` and `"read"` are the viewer's normal view, where a press selects an element and its words to copy (`run("normal")`); `run("reading")` and `run("sorter")` are its other layouts. Edit mode is not part of the embed: the editor application provides it |
| `view.startShow()`, `view.step(forward)`, `view.stopShow()` | `run("from-current")` or `run("from-start")`, `run("next")` and `run("previous")`, `run("end-show")` |
| `view.setHighlights(list)`, `view.setLabel(text)` | `view.find(query)` marks what it finds; the slide's name is the viewer's, in the `language` option |
| the events `select`, `editing`, `intent`, `hover`, `show` | the `state` event, whose `selection` and `show` fields change; no event for editing, intents or hovering |
| `embed.setHostedFonts(index)`, `embed.fetchedFonts()` | the same names on `view` |
| Rust `Host` and `SlideView` | `typeslides-canvas` and `typeslides-session` directly, as the viewer uses them |
