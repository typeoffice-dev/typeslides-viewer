//! The slide pictures a window draws ahead, one step a frame for every app (viewer.md
//! 「공용 패널」): the slide list, the sorter and the shows ask the canvas for pictures
//! ([`typeslides_canvas::SlideCache::picture_ahead`]); this step hands those requests to the
//! drawing threads and takes what they drew, and where no thread runs (the web) draws one in a
//! frame only while nothing on the screen moves. Each app calls [`DeckView::end_frame`] once a
//! frame after its panels drew and [`DeckView::share_build`] once a build.
//!
//! One edit: the build drops only the slides it changed ([`DeckView::rebuilt`]), so the next
//! frames ask for and draw only those slides' pictures again; a typed key counts as movement,
//! so on the web no picture is drawn in a frame between two keys of a run of typing.
//!
//! Bound: the time of the last movement; the requests and the threads are the canvas's.

use std::mem;
use std::sync::Arc;

use egui::{Context, Event, Vec2};
use typecore_canvas::ahead::Source;
use typeslides_canvas::{DeckFonts, DrawSource, DrawnSlide};
use typeslides_model::deck::Deck;

use crate::SlidesShownOf;
use crate::view::DeckView;
use typecore_panels::shown::Shown;

/// How long nothing on the screen moves before a page without drawing threads draws a slide
/// in a frame (the web): longer than the gap between two events of a scroll in progress or
/// between two keys of a run of typing.
pub const STILL_AFTER: f64 = 0.25;

/// What a canvas's drawing threads draw the slides of `shown` from
/// ([`Canvas::ahead_from`](typecore_canvas::Canvas::ahead_from)): `None`, the build they hold
/// already ([`DeckView::share_build`]), unless `shown` is another deck than the build's `built`, a
/// slide of it shown otherwise (without the ink replayed over it). Both decks and the faces are
/// shared, so nothing is copied.
#[must_use]
pub fn shown_source(
    shown: &Arc<Deck>,
    built: &Arc<Deck>,
    fonts: &DeckFonts,
) -> Option<Source<DrawnSlide>> {
    if Arc::ptr_eq(shown, built) {
        return None;
    }
    Some(Arc::new(DrawSource::new(Arc::clone(shown), fonts.clone())))
}

impl DeckView {
    /// Hands the pictures this frame asked for to the canvas's drawing threads and takes what
    /// they drew ([`typeslides_canvas::SlideCache::pump`]); where no thread draws, draws one
    /// in this frame only when nothing has moved for [`STILL_AFTER`]: no scroll, no press, no
    /// finger, no key, and the slide list or the sorter shown kept its rows, unless `urgent`
    /// (a host waits for a picture). A slide can take a few hundred milliseconds to draw in a
    /// browser, so a scroll or typing in progress is never held up by one. Called once a frame
    /// after the panels drew; whether `shown` had a build and faces to draw with.
    pub fn end_frame(&mut self, ctx: &Context, shown: &Shown, urgent: bool) -> bool {
        // The rows a list showed are compared in the frame it draws; a list not drawn in this
        // frame did not move.
        let moved =
            mem::take(&mut self.list.motion.moved) | mem::take(&mut self.sorter.motion.moved);
        let (Some(built), Some(Ok(fonts))) = (shown.built(), shown.deck_fonts()) else {
            return false;
        };
        let (now, moving) = ctx.input(|i| {
            let typed = i
                .events
                .iter()
                .any(|e| matches!(e, Event::Key { .. } | Event::Text(_) | Event::Ime(_)));
            let moving = i.smooth_scroll_delta != Vec2::ZERO
                || i.pointer.any_down()
                || i.any_touches()
                || typed;
            (i.time, moving)
        });
        if moved || moving {
            self.moved_at = Some(now);
        }
        let still = self.moved_at.is_none_or(|at| now - at >= STILL_AFTER);
        self.canvas
            .cache_mut()
            .pump(ctx, &built.deck, &fonts.options(), still || urgent);
        true
    }

    /// Gives the canvas's drawing threads the build `shown` shows: its deck and the faces its
    /// words are drawn in, both shared with the window, so nothing is copied; no deck stops
    /// them. A build that failed leaves the threads the deck before it, which the screens still
    /// show. Called after each build's drops ([`DeckView::rebuilt`]) that changed a slide or
    /// the faces, and when the threads have no deck yet. Where no thread runs (the web) the
    /// cache keeps no source ([`typeslides_canvas::SlideCache::set_source`]). Answers what the
    /// threads drew from before, for a window that frees no build itself.
    pub fn share_build(&mut self, shown: Option<&Shown>) -> Option<Source<DrawnSlide>> {
        let Some(shown) = shown else {
            return self.canvas.cache_mut().set_source(None);
        };
        let (Some(built), Some(Ok(fonts))) = (shown.built(), shown.deck_fonts()) else {
            return None;
        };
        let source = DrawSource::new(Arc::clone(&built.deck), fonts.clone());
        self.canvas.cache_mut().set_source(Some(source))
    }
}
