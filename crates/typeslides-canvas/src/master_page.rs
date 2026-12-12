//! The slide master view on the shared canvas: each slide master and each of its slide layouts
//! drawn as a page of its own (`typeslides_render::render_master_page`, [`MasterPageDrawer`]),
//! kept in the canvas's picture cache ([`MasterPageCache`]) with the small pictures the view's
//! list shows of the same pages. The pages run in the order of
//! `typeslides_render::MasterPage::at`: each master, then its layouts.
//!
//! One edit: entering the view draws the page shown and nothing else; a build that changed a
//! slide keeps every page and every list picture, one that changed a layout drops that layout's
//! page and pictures alone, one that changed a master drops its own and its layouts'
//! ([`MasterPageCache::follow`], one comparison of the masters and layouts per build, whatever
//! the number of slides). The list's pictures are drawn one at a time as the list asks for them
//! ([`MasterPageCache::kept_list_picture`] never draws).

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use egui::{Context, TextureId};
use typecore_canvas::canvas::{Canvas, PageState};
use typecore_canvas::drawn::{PageCache, PageStore};
use typecore_canvas::error::CanvasError;
use typecore_canvas::page::{DrawnFor, PageDrawer};
use typecore_canvas::reading::Reading;
use typecore_canvas::surface::Surface;
use typecore_canvas::transform::{Arrangement, PageBox};
use typecore_registry::part::PartChanges;
use typecore_render::element_style::Composing;
use typeslides_model::deck::Deck;
use typeslides_registry::kinds::SLIDE;
use typeslides_render::{
    MasterPage, RenderOptions, Rendered, master_page_count, master_page_key,
    render_master_composing, render_master_page, slide_size,
};

use crate::slide_drawn::{DrawnSlide, drawn_as, drawn_for};
use crate::slide_error::SlideError;
use crate::template_parts::{Template, TemplatePictures, changed_templates};

/// The slide master view over the pages a [`MasterPageDrawer`] draws, kept in a
/// [`MasterPageCache`].
pub type MasterPageCanvas<'a> = Canvas<'a, MasterPageDrawer<'a>, MasterPageCache>;

/// The slide master view's own state: its zoom, its scroll, its edit state and its pages.
pub type MasterPageState = PageState<MasterPageCache>;

/// The pages of a deck's slide masters and slide layouts as the canvas's cache draws them, with
/// `options` and what each drawing is asked to record: a page for each master and each layout,
/// keyed by its part's key.
#[derive(Clone, Copy)]
pub struct MasterPageDrawer<'a> {
    deck: &'a Deck,
    options: &'a RenderOptions<'a>,
}

impl<'a> MasterPageDrawer<'a> {
    #[must_use]
    pub fn new(deck: &'a Deck, options: &'a RenderOptions<'a>) -> Self {
        MasterPageDrawer { deck, options }
    }

    /// The options a page is drawn with when it records what `asked` asks.
    fn options(&self, asked: DrawnFor) -> RenderOptions<'a> {
        RenderOptions {
            edit_geometry: asked.edit,
            text_ranges: asked.ranges,
            text_units: asked.units,
            graphic_parts: asked.parts,
            ..*self.options
        }
    }

    fn key(&self, page: usize) -> Option<&str> {
        MasterPage::at(self.deck, page).and_then(|at| master_page_key(self.deck, at))
    }
}

impl Surface for MasterPageDrawer<'_> {
    fn page_count(&self) -> usize {
        master_page_count(self.deck)
    }

    fn page_box(&self, page: usize) -> Option<PageBox> {
        MasterPage::at(self.deck, page).map(|_| PageBox::from(slide_size(self.deck)))
    }

    fn page_key(&self, page: usize) -> Option<&str> {
        self.key(page)
    }

    fn arrangement(&self) -> Arrangement {
        Arrangement::Single
    }

    /// Nothing: a master's and a layout's texts are templates, read on the slides that use them.
    fn reading(&self, _page: usize) -> Vec<Reading> {
        Vec::new()
    }
}

impl PageDrawer for MasterPageDrawer<'_> {
    type Drawing = DrawnSlide;

    fn page_key(&self, page: usize) -> Option<&str> {
        self.key(page)
    }

    fn draw(&self, page: usize, asked: DrawnFor) -> Result<DrawnSlide, CanvasError> {
        let at = MasterPage::at(self.deck, page).ok_or(CanvasError::NoPage(page))?;
        let key = master_page_key(self.deck, at).ok_or(CanvasError::NoPage(page))?;
        drawn_as(key.to_owned(), page, &self.options(asked), |options| {
            render_master_page(self.deck, at, options)
        })
    }

    /// The element of the master or the layout shown whose words are being typed, drawn alone
    /// with them (`typeslides_render::render_master_composing`).
    fn compose(
        &self,
        page: usize,
        composing: &Composing<'_>,
        asked: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError> {
        let at = MasterPage::at(self.deck, page).ok_or(CanvasError::NoPage(page))?;
        let options = RenderOptions {
            text_geometry: true,
            ..self.options(asked)
        };
        render_master_composing(self.deck, at, composing, &options).map_err(CanvasError::Render)
    }
}

/// What [`MasterPageCache`] has drawn for the view's list since it was made, counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MasterListWork {
    pub drawn: u64,
}

/// The pages the slide master view keeps between frames, in the canvas's picture cache, the
/// build they were drawn under, and the pictures of the view's list. It reads as the picture
/// cache through `Deref`.
#[derive(Default)]
pub struct MasterPageCache {
    pages: PageCache<DrawnSlide>,
    /// The build the kept pages were last held to.
    under: Option<Arc<Deck>>,
    list: TemplatePictures,
}

/// The master of `page` in `deck`, with its layout for a layout's page.
fn template(deck: &Deck, page: MasterPage) -> Result<Template<'_>, SlideError> {
    let master = deck
        .masters
        .get(page.master())
        .ok_or(SlideError::NoMaster(page.master()))?;
    let layout = match page {
        MasterPage::Master(_) => None,
        MasterPage::Layout(m, l) => Some(master.layouts.get(l).ok_or(SlideError::NoLayout(m, l))?),
    };
    Ok(Template {
        deck,
        master,
        layout,
    })
}

impl MasterPageCache {
    /// Holds the kept pages to the build `deck`, once per build: the page of a master or a
    /// layout whose parts changed, or that the build no longer holds, is dropped, and every
    /// other page stays. The view calls it before it draws.
    pub fn follow(&mut self, deck: &Arc<Deck>) {
        let Some(under) = &self.under else {
            self.under = Some(Arc::clone(deck));
            return;
        };
        if Arc::ptr_eq(under, deck) {
            return;
        }
        let changed = changed_templates(under, deck);
        if !changed.is_empty() {
            self.pages
                .invalidate(&PartChanges::of(SLIDE, changed.iter().map(String::as_str)));
        }
        self.under = Some(Arc::clone(deck));
    }

    /// The page at `index` of the view's list of `deck`: the drawing kept, or drawn now with
    /// `options` and the character boxes of its words.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the list has no such page or the page cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Arc<Deck>,
        index: usize,
        options: &RenderOptions<'_>,
    ) -> Result<Arc<DrawnSlide>, CanvasError> {
        self.follow(deck);
        self.pages.drawn_by(
            &MasterPageDrawer::new(deck, options),
            index,
            drawn_for(options),
        )
    }

    /// The picture the view's list shows of `page` of `deck`, `width` pixels wide (and at most
    /// as wide as the screen's largest texture), uploaded to `ctx`, and its size in pixels: the
    /// kept one, or drawn now with `options` and the cache's decoded pictures.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page is not in the deck, or cannot be drawn (its fonts still on
    /// the way among the failures) or rasterised.
    pub fn list_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        page: MasterPage,
        width: usize,
        options: &RenderOptions<'_>,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        let of = template(deck, page)?;
        self.list
            .picture(ctx, deck, of, width, self.pages.images(), || {
                render_master_page(deck, page, options)
            })
    }

    /// The kept picture of `page` of `deck` for the view's list, `width` pixels wide, and its
    /// size in pixels, or none when it is not drawn at that size: never draws, so the list
    /// spreads the drawing of its pictures over frames.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page is not in the deck.
    pub fn kept_list_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        page: MasterPage,
        width: usize,
    ) -> Result<Option<(TextureId, [usize; 2])>, CanvasError> {
        let of = template(deck, page)?;
        Ok(self.list.kept_picture(ctx, deck, of, width))
    }

    /// Drops the pages, the list's pictures and the build they were held to: the view closed.
    pub fn release(&mut self) {
        self.pages.invalidate(&PartChanges::everything());
        self.list.release();
        self.under = None;
    }

    /// How many pictures of the list are kept.
    #[must_use]
    pub fn list_kept(&self) -> usize {
        self.list.kept()
    }

    /// What it has drawn for the list.
    #[must_use]
    pub fn list_work(&self) -> MasterListWork {
        MasterListWork {
            drawn: self.list.drawn(),
        }
    }
}

impl PageStore for MasterPageCache {
    type Drawing = DrawnSlide;
}

impl Deref for MasterPageCache {
    type Target = PageCache<DrawnSlide>;

    fn deref(&self) -> &PageCache<DrawnSlide> {
        &self.pages
    }
}

impl DerefMut for MasterPageCache {
    fn deref_mut(&mut self) -> &mut PageCache<DrawnSlide> {
        &mut self.pages
    }
}
