# slideglance-embed

SlideGlance slide areas in another app's interface, through the embedding API alone
(`slideglance-session`, `slideglance-canvas`, `slideglance-playback`). The contract is
`docs/design/embedding.md` in slideglance-builder.

- Native: `Host` owns the deck; each `SlideView` draws one slide into an `egui::Ui`.
  `examples/two_views.rs` shows two views of one deck in an eframe window:
  `SLIDEGLANCE_FONTS=<font folder> cargo run -p slideglance-embed --example two_views -- deck.pptx`.
- Web: the `web` module's `Embed` and `EmbedView` put views on `<canvas>` elements of a page
  (the module's documentation has the JavaScript). `testing/embed` builds a page with two canvases
  and checks it in headless Chrome.
