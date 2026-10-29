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
