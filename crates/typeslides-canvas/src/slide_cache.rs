//! The slides of a presentation as the canvas keeps them ([`SlideCache`]): the canvas's picture
//! cache ([`PageCache`]) over the deck's slides, asked by the deck and the options a build draws
//! with, and the pictures of the deck's slide layouts the galleries show ([`LayoutPictures`]).
//! It reads as the picture cache through `Deref`.

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use egui::{Context, TextureId};
use typecore_canvas::ahead::Source;
use typecore_canvas::error::CanvasError;
use typecore_canvas::page::Need;
use typecore_font::DrawingFonts;
use typeslides_model::deck::Deck;
use typeslides_render::{RenderOptions, slide_size};

use crate::layouts::LayoutPictures;
use crate::slide_drawn::{DrawSource, DrawnSlide, SlideDrawer, drawn_for};
use crate::slide_surface::SlideSurface;
use typecore_canvas::drawn::{Ahead, PageCache, PageStore};

/// The drawings and pictures of the slides the canvas shows, and the pictures of the deck's
/// slide layouts.
#[derive(Default)]
pub struct SlideCache {
    pages: PageCache<DrawnSlide>,
    /// The pictures of the deck's slide layouts ([`SlideCache::layout_picture`]).
    layouts: LayoutPictures,
}

impl SlideCache {
    /// The drawing of the slide at `index` of `deck`: the kept one, or drawn now with
    /// `options` and the character boxes of its words. A kept drawing serves when it holds
    /// edit geometry or `options` asks for none, and its paragraphs apart or `options` asks
    /// for them together.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
    ) -> Result<Arc<DrawnSlide>, CanvasError> {
        self.pages
            .drawn_by(&SlideDrawer::new(deck, options), index, drawn_for(options))
    }

    /// The size in slide px of the slide at `index`: the one kept, or its drawing's.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide is not kept and cannot be drawn.
    pub fn size(
        &mut self,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
    ) -> Result<(f64, f64), CanvasError> {
        self.pages
            .size_by(&SlideDrawer::new(deck, options), index, drawn_for(options))
    }

    /// The picture of the slide at `index` drawn at `scale` device pixels a slide px
    /// (`typecore_raster::render`), or at the largest scale whose picture fits the
    /// screen's largest texture, uploaded to `ctx`, and its size in pixels.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide cannot be drawn or rasterised.
    pub fn picture(
        &mut self,
        ctx: &Context,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
        scale: f64,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        self.pages.picture_by(
            ctx,
            &SlideDrawer::new(deck, options),
            index,
            drawn_for(options),
            scale,
        )
    }

    /// The picture of the slide layout at `layout` of the master at `master` of `deck`, `width`
    /// pixels wide, as the galleries of 「새 슬라이드」 and 「레이아웃」 show it ([`LayoutPictures`]),
    /// drawn with the cache's decoded pictures.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the layout is not in the deck or cannot be drawn.
    pub fn layout_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        master: usize,
        layout: usize,
        width: usize,
        options: &RenderOptions<'_>,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        self.layouts.picture(
            ctx,
            deck,
            (master, layout),
            width,
            options,
            self.pages.images(),
        )
    }

    /// The kept picture of the slide layout at `layout` of the master at `master` of `deck`,
    /// `width` pixels wide, or none when it is not drawn at that size; never draws
    /// ([`LayoutPictures::kept_picture`]).
    ///
    /// # Errors
    ///
    /// [`CanvasError::NoLayout`] when the layout is not in the deck.
    pub fn kept_layout_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        master: usize,
        layout: usize,
        width: usize,
    ) -> Result<Option<(TextureId, [usize; 2])>, CanvasError> {
        self.layouts
            .kept_picture(ctx, deck, (master, layout), width)
    }

    /// The pictures of the slide layouts the cache keeps.
    #[must_use]
    pub fn layouts(&self) -> &LayoutPictures {
        &self.layouts
    }

    /// Drops the pictures of the slide layouts: the galleries showing them closed.
    pub fn release_layouts(&mut self) {
        self.layouts.release();
    }

    /// Makes the drawing threads draw from `source` from now on, the deck of the build the
    /// screens show; `None` draws what is asked for in a still frame instead
    /// ([`SlideCache::pump`]). Set once a build, after the build's drops
    /// ([`PageCache::invalidate`]). Answers the source it replaces.
    pub fn set_source(&mut self, source: Option<DrawSource>) -> Option<Source<DrawnSlide>> {
        self.pages
            .set_source(source.map(|s| Arc::new(s) as Source<DrawnSlide>))
    }

    /// The size in slide px of the slide at `index` as kept, else the deck's slide size;
    /// draws nothing.
    #[must_use]
    pub fn size_ahead(&self, deck: &Deck, index: usize) -> (f64, f64) {
        self.pages
            .size_ahead_by(&SlideSurface::new(deck), index)
            .unwrap_or_else(|| slide_size(deck))
    }

    /// The picture of the slide at `index` of `deck` at `scale` device pixels a slide px, if
    /// it is drawn; else asks for it as `need` this frame and answers what stands in for it.
    /// `keep` keeps the slide's drawing beside its picture when it lands, for a canvas that
    /// answers the pointer from it. Draws nothing: [`SlideCache::pump`] does.
    pub fn picture_ahead(
        &mut self,
        ctx: &Context,
        deck: &Deck,
        index: usize,
        scale: f64,
        need: Need,
        keep: bool,
    ) -> Ahead {
        self.pages
            .picture_ahead_by(ctx, &SlideSurface::new(deck), index, scale, need, keep)
    }

    /// Hands what this frame asked for ([`SlideCache::picture_ahead`]) to the drawing threads,
    /// as many as are free, most needed first, and uploads what they drew. Without a source
    /// ([`SlideCache::set_source`]), or where no thread can run, draws the most needed one
    /// here from `deck` with `options` when `still` (nothing on the screen moves), so a frame
    /// that scrolls never draws. Asks `ctx` for another frame while requests wait.
    pub fn pump(&mut self, ctx: &Context, deck: &Deck, options: &RenderOptions<'_>, still: bool) {
        self.pages.pump_by(
            ctx,
            &SlideDrawer::new(deck, options),
            drawn_for(options),
            still,
        );
    }

    /// What the text of each slide of `deck` drawn since it last changed was drawn in, by the
    /// slide's index, in key order. A slide not drawn yet, or drawn at another index, is not
    /// among them.
    pub fn fonts<'a>(&'a self, deck: &'a Deck) -> impl Iterator<Item = (usize, &'a DrawingFonts)> {
        self.pages.fonts_by(SlideSurface::new(deck))
    }

    /// The slides of `deck` that were not drawn because their text waits for groups of the app
    /// font set that have not arrived, by index, each with those groups (`RenderError::Waiting`).
    /// A slide not asked for since it last changed, or retried since
    /// ([`PageCache::retry_failed`]), is not among them.
    pub fn waiting<'a>(&'a self, deck: &'a Deck) -> impl Iterator<Item = (usize, &'a [String])> {
        self.pages.waiting_by(SlideSurface::new(deck))
    }

    /// Whether the drawing of slide `index` of `deck` that `options` ask for is kept, so
    /// [`SlideCache::drawn`] answers it without laying the slide out.
    #[must_use]
    pub fn holds(&self, deck: &Deck, index: usize, options: &RenderOptions<'_>) -> bool {
        self.pages
            .holds_by(&SlideSurface::new(deck), index, drawn_for(options))
    }

    /// Asks for the pixels of the slide at `index` of `deck`, `width` pixels wide (its height
    /// follows the slide's), for a host that draws them itself ([`PageCache::want_pixels_by`]).
    ///
    /// # Errors
    ///
    /// [`CanvasError`] as [`PageCache::want_pixels_by`] answers.
    pub fn want_pixels(
        &mut self,
        deck: &Deck,
        index: usize,
        width: usize,
        priority: i32,
        token: u64,
    ) -> Result<(), CanvasError> {
        self.pages
            .want_pixels_by(&SlideSurface::new(deck), index, width, priority, token)
    }
}

impl PageStore for SlideCache {
    type Drawing = DrawnSlide;
}

impl Deref for SlideCache {
    type Target = PageCache<DrawnSlide>;

    fn deref(&self) -> &PageCache<DrawnSlide> {
        &self.pages
    }
}

impl DerefMut for SlideCache {
    fn deref_mut(&mut self) -> &mut PageCache<DrawnSlide> {
        &mut self.pages
    }
}
