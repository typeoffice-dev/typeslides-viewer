# Changelog

The embedding API of `slideglance-canvas` (the crate documentation's 「Embedding API」) and every
breaking change to it. Versions follow the workspace's.

## Unreleased

### Added

- `OverlayStyle` and `HandleShape`: the colours, stroke widths, dash, handle size and shape of edit
  mode's overlay, kept in `CanvasState::overlay_style`. The default draws what the canvas drew
  before. `OverlayStyle::painted` false leaves the overlay unpainted and hands back its geometry in
  `CanvasOutput::overlay`.
- `Overlay::with_handle_size`.
- `HighlightArea::Quad`: a highlight over four corners (a turned box), beside `HighlightArea::Box`.
- `Highlight::radius`: corners rounded by a radius in slide px; `None` keeps the 2-point rounding.
- `Highlight::boxed`, `Highlight::quad`, `Highlight::stroke` and `Highlight::paint`, which draws a
  highlight through any mapping from slide px to the screen.
- `Grid`, `GridState`, `GridOutput`, `GridCell`, `GridSize`, `GridStyle`, `GridLayout`, `GridMove`
  and the `GRID_*` constants: the deck's slides as a scrolled grid of previews drawn through
  `SlideCache::picture_ahead`, the viewer's 「여러 슬라이드」 dimensions and colours, for an app that
  draws its own interface.
- `RowMotion`: which rows a list of previews draws next to the ones it shows (it was the viewer's
  `ListMotion`).

### Changed (breaking)

- `Highlight { rect, fill, stroke }` is `Highlight { area, radius, fill, stroke }`: a box is
  `Highlight::boxed(rect, fill)` (with `.stroke(s)` for an outline).
