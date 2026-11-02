# Changelog

Every breaking change to `slideglance-embed`'s JavaScript interface. Versions follow the
workspace's.

## Unreleased

### Changed (breaking)

The embedding is the viewer run without its frame; the earlier embedding (`Host`, `SlideView`,
`ViewEvent` in Rust and `Embed`, `EmbedView` in JavaScript) is gone, and so are its names where
the viewer has the same thing under another one.

| Before | Now |
| --- | --- |
| `Embed.create(fontsUrl, options?)` and `embed.attach(canvas)` | `load({ glue, wasm })` once, then `create(canvas, { fontsUrl, hosted, language })` for each canvas: one view, one instance of the module, one deck |
| `embed.open(bytes, options?)` answering the slide count | `await view.open(bytes, { name })` resolving with `{ slides }`; a password, an integrity check or a repair is a `prompt` event answered with `run("answer-password" \| "answer-integrity" \| "answer-repair", ...)`, and `run("cancel")` rejects the open with `cancelled`; an open that cannot be read rejects with the viewer's refusal code |
| `view.goTo(i)` | `view.goTo(i)`, now a Promise |
| `view.setMode("view" \| "read" \| "edit")` | `run("normal")` and `run("reading")`; there is no edit mode in the viewer |
| `view.startShow()`, `view.step(forward)`, `view.stopShow()` | `run("from-current")` or `run("from-start")`, `run("next")` and `run("previous")`, `run("end-show")` |
| `view.setHighlights(list)`, `view.setLabel(text)` | `view.find(query)` marks what it finds; the slide's name is the viewer's, in the `language` option |
| the events `select`, `editing`, `intent`, `hover`, `show` | the `state` event, whose `selection` and `show` fields change; no event for editing, intents or hovering |
| `embed.setHostedFonts(index)`, `embed.fetchedFonts()` | the same names on `view` |
| Rust `Host` and `SlideView` | `slideglance-canvas` and `slideglance-session` directly, as the viewer uses them |
