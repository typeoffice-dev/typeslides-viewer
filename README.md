# SlideGlance Viewer

The deck session (the one owner of an open deck), the canvas that draws a slide on screen in view
mode and in edit mode (no UI around it), and the viewer: the canvas in view mode, wrapped in the
viewer's UI.

It builds on `slideglance-builder`, pinned to one commit in `Cargo.toml`. Checked out beside it
under one folder, that folder's `.cargo/config.toml` patches the pin to the sibling checkout.

## License

MIT
