//! The pictures of a deck's slide layouts, as the galleries of 「새 슬라이드」 and 「레이아웃」 show
//! them (`typeslides_render::render_layout`): drawn once per layout and size, and kept while the
//! parts they are drawn from stay the same.
//!
//! A picture is held to the parts it was drawn from (its master's own part, theme and relations,
//! the layout, the slide size, the contents of the files they name), checked once per build the
//! deck comes from: a build that changed a
//! slide keeps every picture, one that changed a layout or its master drops that layout's
//! pictures alone, so an edit of the deck redraws no layout it did not touch.

use std::sync::Arc;

use egui::{Context, TextureId};
use typecore_canvas::error::CanvasError;
use typecore_raster::ImageCache;
use typeslides_model::deck::Deck;
use typeslides_render::{RenderOptions, render_layout};

use crate::slide_error::SlideError;
use crate::template_parts::{SIZES_KEPT, Template, TemplatePictures};

/// How many sizes of one layout's picture are kept: the gallery's own and the one it is moving
/// to while its window is resized. The size used longest ago goes first.
pub const LAYOUT_SIZES_KEPT: usize = SIZES_KEPT;

/// What [`LayoutPictures`] has done since it was made, counted: the layouts it drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutWork {
    pub drawn: u64,
}

/// The pictures of slide layouts, by master and layout key.
#[derive(Default)]
pub struct LayoutPictures {
    pictures: TemplatePictures,
}

/// The layout at `at.1` of the master at `at.0` of `deck`.
fn template(deck: &Deck, at: (usize, usize)) -> Result<Template<'_>, SlideError> {
    let (master, layout) = at;
    let m = deck
        .masters
        .get(master)
        .ok_or(SlideError::NoLayout(master, layout))?;
    let l = m
        .layouts
        .get(layout)
        .ok_or(SlideError::NoLayout(master, layout))?;
    Ok(Template {
        deck,
        master: m,
        layout: Some(l),
    })
}

impl LayoutPictures {
    /// The picture of the layout at `at.1` of the master at `at.0` of `deck`, `width`
    /// pixels wide (and at most as wide as the screen's largest texture), uploaded to `ctx`,
    /// and its size in pixels: the kept one, or drawn now with `options` and the pictures of
    /// `images`.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the master or the layout is not in the deck, or the layout cannot
    /// be drawn (its fonts still on the way among them) or rasterised.
    pub fn picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        at: (usize, usize),
        width: usize,
        options: &RenderOptions<'_>,
        images: &ImageCache,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        let of = template(deck, at)?;
        self.pictures.picture(ctx, deck, of, width, images, || {
            render_layout(deck, at.0, at.1, options)
        })
    }

    /// The kept picture of the layout at `at.1` of the master at `at.0` of `deck`, `width`
    /// pixels wide, and its size in pixels, or none when it is not drawn at that size: never
    /// draws, so a caller can spread the drawing of many layouts over frames.
    ///
    /// # Errors
    ///
    /// [`SlideError::NoLayout`] when the master or the layout is not in the deck.
    pub fn kept_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        at: (usize, usize),
        width: usize,
    ) -> Result<Option<(TextureId, [usize; 2])>, CanvasError> {
        let of = template(deck, at)?;
        Ok(self.pictures.kept_picture(ctx, deck, of, width))
    }

    /// Drops every picture: the galleries showing them closed.
    pub fn release(&mut self) {
        self.pictures.release();
    }

    /// How many pictures are kept.
    #[must_use]
    pub fn kept(&self) -> usize {
        self.pictures.kept()
    }

    /// What it has drawn.
    #[must_use]
    pub fn work(&self) -> LayoutWork {
        LayoutWork {
            drawn: self.pictures.drawn(),
        }
    }
}
