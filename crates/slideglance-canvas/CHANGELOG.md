# Changelog

The embedding API of `slideglance-canvas` (the crate documentation's 「Embedding API」) and every
breaking change to it. Versions follow the workspace's.

## Unreleased

### Added

- `SlideCache::images`: the decoded pictures the canvas draws with, for an editor to seed a
  picture whose pixels it made (`slideglance_raster::ImageCache::seed`).
- `CanvasError::Retouch` and `CanvasError::ImageTable`: a picture could not be drawn from the pixels
  edit mode was given for it. A match over `CanvasError` takes them.
- `CanvasOutput::standing`: the picture shown stands in for the one being drawn (a picture of the slide
  at another size, stretched), beside `CanvasOutput::waiting`.
- `OverlayStyle` and `HandleShape`: the colours, stroke widths, dash, handle size and shape of edit
  mode's overlay, kept in `CanvasState::overlay_style`. The default draws what the canvas drew
  before. `OverlayStyle::painted` false leaves the overlay unpainted and hands back its geometry in
  `CanvasOutput::overlay`.
- `Overlay::with_handle_size`.
- `HighlightArea::Quad`: a highlight over four corners (a turned box), beside `HighlightArea::Box`.
- `Highlight::radius`: corners rounded by a radius in slide px; `None` keeps the 2-point rounding.
- `Highlight::boxed`, `Highlight::quad`, `Highlight::stroke` and `Highlight::paint`, which draws a
  highlight through any mapping from slide px to the screen.
- `SlideCache::want_pixels`, `cancel_pixels`, `take_pixels`, `pixels_waiting`, `pixels_kept`, and
  `Pixels` (straight RGBA, with `PixelsAnswer`): a slide rastered at a width for a host that draws it
  itself, by the same raster call as the screens' pictures, within `PICTURE_BUDGET`.

### Changed (breaking)

- `Canvas::new` takes a `SlideSurface` (`SlideSurface::new(&deck)`) in place of the deck: the canvas
  reads the page count and a page's key through `Surface`, and draws the slides of
  `SlideSurface::deck`. `Surface`, `SlideSurface` and `PageId` are new.
- `SlideTransform::place` and `SlideTransform::clamp_pan` take the pages (`&[PageBox]`) and their
  `Arrangement` (`Arrangement::Single` for a slide) in place of a size; `SlideTransform::slide_rect`
  takes a `PageBox`. `PageBox` converts from `(width, height)`.
- `CanvasState::invalidate`, `SlideCache::invalidate`, `PlayedCache::invalidate` and
  `NotesCache::invalidate` take the build's `slideglance_registry::part::PartChanges` in place of
  `all` and a set of slide keys.
- `Highlight { rect, fill, stroke }` is `Highlight { area, radius, fill, stroke }`: a box is
  `Highlight::boxed(rect, fill)` (with `.stroke(s)` for an outline).
