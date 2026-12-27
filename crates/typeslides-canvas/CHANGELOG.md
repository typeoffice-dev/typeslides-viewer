# Changelog

The embedding API of `typeslides-canvas` (the crate documentation's 「Embedding API」) and every
breaking change to it. Versions follow the workspace's.

## Unreleased

### Added

- `SlideCache::images`: the decoded pictures the canvas draws with, for an editor to seed a
  picture whose pixels it made (`typecore_raster::ImageCache::seed`).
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

- `NotesCache::follow`, `NotesCache::drawn` and `NotesCache::picture` take the build's deck as
  `&Arc<Deck>`: the notes master is compared once a build.
- `CanvasState::notes_page` is the notes page view's own `PageState` (`NotesPageState`): the view
  draws on the shared canvas (`NotesPageCanvas`, over `NotesPageDrawer` and the `NotesPageCache`),
  so edit mode's caret, selection and input method work over the page's body placeholder.
  `NotesPageCache::drawn` answers the page's `DrawnSlide`; `NotesPageCache::picture`,
  `NotesPageCache::work` and `NOTES_PAGE_LIMIT` are gone (the picture cache's own `work` and
  budget stand for them). Call `NotesPageCache::follow` with the deck before the view draws.
- The canvas's own state is `PageState`; `CanvasState` holds it (reached through `Deref`) beside
  `notes` and the show's played slides, and keeps `invalidate` and `release_show` over all three.
  `Canvas::show`, `Canvas::prepare` and the rest take `&mut PageState` (a `&mut CanvasState`
  coerces). `PlayedScene::new` takes the played slides: `let (page, played) = state.split()`, then
  `PlayedScene::new(playing, played)` and `canvas.scene(&scene).show(ui, page)`.
- `Canvas::playing(playing)` is `Canvas::scene(&scene)` with `let scene = PlayedScene::new(playing)`
  made before the canvas; the elements a position could not draw are `PlayedScene::skipped`, read
  after `Canvas::show`, in place of `CanvasOutput::skipped`. `Scene` is what the canvas asks of a
  played page.
- `Need` is imported from `typecore_canvas`. `SlideCache::drawn_by` draws through a `PageDrawer`
  (`SlideDrawer` for a deck with its options), and `DrawnSlide` implements `PageDrawing`.
- `SlideCache` holds a `PageCache<DrawnSlide>`, the cache over any product's page drawings, and
  reads as it through `Deref`; its methods that take a deck and options stay. `SlideCache::source`
  answers the drawing threads' `PageSource` (`DrawSource` implements it), so a caller tests it with
  `is_some` or `is_none`.
- `Canvas::new(pages, index)` takes the slides it draws as a `SlideDrawer`
  (`SlideDrawer::new(deck, options)`) in place of a `SlideSurface` and the options;
  `Canvas::deck()` is `canvas.pages().deck()`. `Canvas` and `PageState` name the generic canvas
  over `SlideDrawer` and `SlideCache`. `Scene` takes the canvas's pages and store as its type
  arguments, and its `paint` and `prepare_played` receive what the drawing records (`DrawnFor`)
  in place of the options. `Prepared` is defined beside `Scene`.
- The canvas widget, its state, edit mode and its intents, the composing of words not built yet,
  the picture cache and its drawing threads, the view lines, the linked marks and the scene are in
  `typecore-canvas` and imported from there: `CanvasOutput`, `Mode`, `Overlay`, `Ghost`,
  `AheadLimits`, `HANDLE_REACH`, `PageCache`, `PageStore`, `Ahead`, `CacheWork`, `DRAWN_LIMIT`,
  `PICTURE_BUDGET`, `DRAWERS`, `IMAGE_BUDGET`, `ComposeWork`, `Intent`, `EditState` and the rest
  of edit mode's types, `LinkedMark`, `Prepared`, `Scene`, `Guide`, `ViewLines`, `MIN_GAP` and
  `gridline_step`. `Canvas` and `PageState` here name the shared ones over `SlideDrawer` and
  `SlideCache`.
- The items every document canvas shares live in the crate `typecore-canvas` and are imported from
  there, not from `typeslides_canvas`: `Surface`, `PageId`, `PageBox`, `Arrangement`, `Zoom`,
  `ZOOM_STEPS`, `PageTransform`, `Highlight`, `HighlightArea`, `MarkSlot`, `OverlayStyle`,
  `HandleShape`, `DragTip`, `TipLabels`, `Handle`, `Side`, `End`, `ROTATION_REACH`, `Drop`, `Mark`,
  `Place`, `LEAVE_REACH`, `SlideLayout`, `Reading`, `CanvasError`, `Pixels`, `PixelsAnswer`, the
  `MAX_PIXEL*` bounds, `Answers`, `Target`, `LINE_REACH` and `hit_rule`. `SlideSurface`,
  `DeckFonts`, `slide_layout` and `slide_reading` stay here.
- `SlideLayout::of(built, index)` is `slide_layout(built, index)`; `SlideLayout::new` takes what a
  product's build placed on a page. `Surface` asks the product for a page's reading
  (`Surface::reading`).
- `CanvasError::Playback` and `CanvasError::NoLayout` are `CanvasError::Product` holding a
  `SlideError`; `CanvasError::Faces` is gone.
- `DrawnSlide::element_at`, `element_box`, `holds_text`, `text`, `elements`, `element`, `body` and
  `on_glyph` are methods of `Answers`, which `DrawnSlide` implements: bring `typecore_canvas::Answers`
  into scope. `Answers` implementors give `elements`, `on_glyph`, `holds_text` and `text`; `target`,
  `sites_at`, `element_at`, `element_box` and `element` are provided. `EditState::selected_text`
  takes `&dyn Answers`.
- `Canvas::new` takes a `SlideSurface` (`SlideSurface::new(&deck)`) in place of the deck: the canvas
  reads the page count and a page's key through `Surface`, and draws the slides of
  `SlideSurface::deck`. `Surface`, `SlideSurface` and `PageId` are new.
- `PageTransform::place` and `PageTransform::clamp_pan` take the pages (`&[PageBox]`) and their
  `Arrangement` (`Arrangement::Single` for a slide) in place of a size; `PageTransform::slide_rect`
  takes a `PageBox`. `PageBox` converts from `(width, height)`.
- `CanvasState::invalidate`, `SlideCache::invalidate`, `PlayedCache::invalidate` and
  `NotesCache::invalidate` take the build's `typeslides_registry::part::PartChanges` in place of
  `all` and a set of slide keys.
- `Highlight { rect, fill, stroke }` is `Highlight { area, radius, fill, stroke }`: a box is
  `Highlight::boxed(rect, fill)` (with `.stroke(s)` for an outline).
