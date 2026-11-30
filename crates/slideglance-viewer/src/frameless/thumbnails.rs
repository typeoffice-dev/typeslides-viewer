//! The thumbnails a host draws in its own list or strip: the pixels of a slide at a width, asked
//! for by number and answered later ([`Viewer::request_thumbnail`], [`Viewer::take_thumbnails`]).
//!
//! The slide is drawn the way the grid of all slides draws its previews: the canvas's cache
//! rasters it with the same raster call and the same decoded pictures, within the same picture
//! budget ([`slideglance_canvas::SlideCache::want_pixels`]). A request waits for a frame that is
//! still ([`Viewer::draw_ahead`]) and is drawn one a frame, the lowest priority number first. A
//! build that changes a slide drops its pixels and draws a waiting request from the new build;
//! opening another presentation ends every request that waits.
//!
//! Bound: the requests not yet answered, and the answers not yet taken, one for each request.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_canvas::{CanvasError, MAX_PIXEL_REQUESTS, MAX_PIXELS_SIDE, Pixels};

use crate::Viewer;

/// The widest a thumbnail is asked for, in pixels: the canvas's longest side of a raster for a
/// host. The raster is also kept within the canvas's area ([`typecore_canvas::MAX_PIXELS_AREA`]),
/// so a slide of an extreme ratio is drawn smaller, its ratio kept.
pub const MAX_THUMBNAIL_WIDTH: usize = MAX_PIXELS_SIDE;

/// A slide drawn at a width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumbnail {
    /// The slide's number, from 0.
    pub index: usize,
    /// The slide's key in the deck.
    pub key: String,
    pub pixels: Arc<Pixels>,
}

/// Why a thumbnail was not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThumbnailError {
    /// No presentation is open, or its build has not finished.
    NoDeck,
    /// The deck has no slide with this number.
    NoSlide(usize),
    /// The width is 0 or past [`MAX_THUMBNAIL_WIDTH`].
    BadWidth(usize),
    /// Too many requests wait: ask again when some are answered.
    Busy,
    /// The request was dropped.
    Cancelled,
    /// Another presentation was opened while the request waited.
    Superseded,
    /// The slide could not be drawn; the reason in English.
    CannotDraw(String),
}

impl ThumbnailError {
    /// The code a host tests.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            ThumbnailError::NoDeck => "no-deck",
            ThumbnailError::NoSlide(_) => "no-slide",
            ThumbnailError::BadWidth(_) => "bad-arguments",
            ThumbnailError::Busy => "busy",
            ThumbnailError::Cancelled => "cancelled",
            ThumbnailError::Superseded => "superseded",
            ThumbnailError::CannotDraw(_) => "cannot-draw",
        }
    }
}

impl std::fmt::Display for ThumbnailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThumbnailError::NoDeck => write!(f, "no presentation is built"),
            ThumbnailError::NoSlide(i) => write!(f, "the deck has no slide {}", i + 1),
            ThumbnailError::BadWidth(w) => {
                write!(f, "a width is 1 to {MAX_THUMBNAIL_WIDTH} pixels, not {w}")
            }
            ThumbnailError::Busy => write!(f, "too many requests wait to be drawn"),
            ThumbnailError::Cancelled => write!(f, "the request was cancelled"),
            ThumbnailError::Superseded => write!(f, "another presentation was opened"),
            ThumbnailError::CannotDraw(why) => write!(f, "{why}"),
        }
    }
}

/// What the viewer keeps of the requests of a host.
#[derive(Default)]
pub(crate) struct Thumbnails {
    pub(super) next: u64,
    /// The requests the cache has not answered, with the slide each asks for.
    pub(super) waiting: BTreeMap<u64, usize>,
    /// The answers not yet taken.
    pub(super) ready: Vec<(u64, Result<Thumbnail, ThumbnailError>)>,
}

impl Viewer {
    /// Asks for the slide at `index` drawn `width` pixels wide; answers the number of the request
    /// its answer carries ([`Viewer::take_thumbnails`]). The lower `priority` is drawn first.
    ///
    /// # Errors
    ///
    /// [`ThumbnailError::NoDeck`] before a deck is built, [`ThumbnailError::NoSlide`] for a number
    /// the deck does not have, [`ThumbnailError::BadWidth`] for a width of 0 or past
    /// [`MAX_THUMBNAIL_WIDTH`].
    pub fn request_thumbnail(
        &mut self,
        index: usize,
        width: usize,
        priority: i32,
    ) -> Result<u64, ThumbnailError> {
        if width == 0 || width > MAX_THUMBNAIL_WIDTH {
            return Err(ThumbnailError::BadWidth(width));
        }
        let deck = self.deck_arc().ok_or(ThumbnailError::NoDeck)?;
        // Answers the host has not taken hold their pixels like requests that wait do.
        if self.slides.frame.thumbnails.waiting.len() + self.slides.frame.thumbnails.ready.len()
            >= MAX_PIXEL_REQUESTS
        {
            return Err(ThumbnailError::Busy);
        }
        let token = self.slides.frame.thumbnails.next;
        self.slides
            .deck_view
            .canvas
            .cache_mut()
            .want_pixels(&deck, index, width, priority, token)
            .map_err(refused)?;
        self.slides.frame.thumbnails.next += 1;
        self.slides.frame.thumbnails.waiting.insert(token, index);
        // The cache answers a slide it holds at once; a frame takes the answers.
        self.collect_thumbnails();
        Ok(token)
    }

    /// Drops the request `token` that has not been answered; its answer is
    /// [`ThumbnailError::Cancelled`]. Whether there was such a request.
    pub fn cancel_thumbnail(&mut self, token: u64) -> bool {
        if self
            .slides
            .frame
            .thumbnails
            .waiting
            .remove(&token)
            .is_none()
        {
            return false;
        }
        self.slides
            .deck_view
            .canvas
            .cache_mut()
            .cancel_pixels(token);
        self.slides
            .frame
            .thumbnails
            .ready
            .push((token, Err(ThumbnailError::Cancelled)));
        true
    }

    /// Takes the answers made since the last call, each with the number of its request.
    pub fn take_thumbnails(&mut self) -> Vec<(u64, Result<Thumbnail, ThumbnailError>)> {
        self.collect_thumbnails();
        std::mem::take(&mut self.slides.frame.thumbnails.ready)
    }

    /// How many requests have not been answered.
    #[must_use]
    pub fn thumbnails_waiting(&self) -> usize {
        self.slides.frame.thumbnails.waiting.len()
    }

    /// Moves what the cache drew since the last call to the answers.
    pub(crate) fn collect_thumbnails(&mut self) {
        let Some(deck) = self.deck_arc() else {
            return;
        };
        for (token, answer) in self.slides.deck_view.canvas.cache_mut().take_pixels() {
            let Some(index) = self.slides.frame.thumbnails.waiting.remove(&token) else {
                continue;
            };
            let result = match answer {
                Ok(pixels) => Ok(Thumbnail {
                    index,
                    key: deck
                        .slides
                        .get(index)
                        .map(|s| s.key.clone())
                        .unwrap_or_default(),
                    pixels,
                }),
                Err(other) => Err(refused(other)),
            };
            self.slides.frame.thumbnails.ready.push((token, result));
        }
    }

    /// Ends every request that waits, as another presentation replaced the deck.
    pub(crate) fn supersede_thumbnails(&mut self) {
        let waiting = std::mem::take(&mut self.slides.frame.thumbnails.waiting);
        for token in waiting.into_keys() {
            self.slides
                .deck_view
                .canvas
                .cache_mut()
                .cancel_pixels(token);
            self.slides
                .frame
                .thumbnails
                .ready
                .push((token, Err(ThumbnailError::Superseded)));
        }
    }
}

/// What a canvas error is to a host.
fn refused(error: CanvasError) -> ThumbnailError {
    match error {
        CanvasError::NoSlide(i) => ThumbnailError::NoSlide(i),
        CanvasError::BadWidth(w) => ThumbnailError::BadWidth(w),
        CanvasError::Busy => ThumbnailError::Busy,
        other => ThumbnailError::CannotDraw(other.to_string()),
    }
}
