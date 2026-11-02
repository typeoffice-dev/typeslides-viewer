# Changelog

Every breaking change to `slideglance-embed`'s Rust API (`Host`, `SlideView`, `ViewEvent`) and to
its JavaScript interface (`Embed`, `EmbedView`). Versions follow the workspace's.

## Unreleased

### Added

- `Host`, `SlideView` and `ViewEvent`: one deck shown in any number of slide areas sharing its
  session, faces and decoded pictures, each at rest or playing the show, with highlights and the
  selection, words and edit intents handed back.
- `web` (wasm32): `Embed.create`, `open`, `slides`, `fetchedFonts`, `attach`, and `EmbedView`
  `goTo`, `slide`, `setMode`, `setHighlights`, `setLabel`, `startShow`, `step`, `stopShow`,
  `onEvent`, `destroy`.
- `Embed.create(fontsUrl, options?)`: `options.hosted`, an index of the faces the page's host
  serves (`{ families, bold, italic, url, faceIndex?, weight? }` per face), read in the chain where
  installed faces are, each file fetched once from the url the page gave when text first asks for
  it. `Embed.setHostedFonts(index)` replaces the index. `Embed.fetchedFonts()` lists the hosted
  urls beside the font set's files.
- `Host::set_hosted_fonts` and `PendingFace`.
- `Layout` (`Slide`, `Grid`), `GridView`, `GridOptions`, `SlideView::layout`, `SlideView::set_layout`,
  `SlideView::grid` and the events `ViewEvent::Picked`, `Marked`, `GridHovered` and `Layout`: a slide
  area shows one slide fitted or every slide as a scrolled grid of previews, drawn from the same
  cache as the slide, picked by press, tap, Return or Space and moved through by arrows, Page Up,
  Page Down, Home and End.
- `web` (wasm32): `EmbedView` `setLayout`, `getLayout`, `setGridSize`, `setGridOptions`,
  `setGridLabels`, `gridCells`, `scrollGridTo`, and the events `pick`, `mark`, `gridhover` and
  `layout`. `goTo` also scrolls the grid to the slide.

### Changed (breaking)

- `Host::pending_faces` answers `Vec<PendingFace>` (the font set's files and the hosted ones)
  instead of `Vec<String>`.
- `Embed.create` takes a second argument, `options`; a call with the fonts folder alone is
  unchanged.
