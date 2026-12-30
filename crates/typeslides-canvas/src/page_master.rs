//! The notes master view and the handout master view on the shared canvas: the page master drawn
//! as one page of the notes size by `typeslides_render::render_page_master`
//! ([`PageMasterDrawer`]) and kept in the canvas's picture cache ([`PageMasterCache`]). Edit
//! mode's selection, caret and input method over the page's elements are the canvas's own, as
//! over a slide's; the words not built yet are drawn by
//! `typeslides_render::render_page_master_composing`.
//!
//! One edit: a build that leaves the page master as it was keeps its page; one that changes it
//! drops the page ([`PageMasterCache::follow`]), and so does one that changes what else the page
//! shows: the slide size, the notes size and the first slide master, whose page the slide image
//! of the notes master shows and whose theme a page master no source states takes. That is one
//! comparison of the two page masters and of the first slide master per build, in place, whatever
//! the number of slides. A letter typed into a placeholder draws that placeholder alone with the
//! letter until its build lands.

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use typecore_canvas::canvas::{Canvas, PageState};
use typecore_canvas::drawn::{PageCache, PageStore};
use typecore_canvas::error::CanvasError;
use typecore_canvas::page::{DrawnFor, PageDrawer};
use typecore_canvas::reading::Reading;
use typecore_canvas::surface::Surface;
use typecore_canvas::transform::{Arrangement, PageBox};
use typecore_model::assets::AssetId;
use typecore_model::relationship::Relationship;
use typecore_registry::part::PartChanges;
use typecore_render::element_style::Composing;
use typeslides_model::deck::{Deck, NotesMaster};
use typeslides_registry::kinds::{PageMaster, SLIDE};
use typeslides_render::{
    RenderOptions, Rendered, notes_size, render_page_master, render_page_master_composing,
};

use crate::slide_drawn::{DrawnSlide, drawn_as, drawn_for};
use crate::template_parts::{Template, contents};

/// The notes master view or the handout master view over the page a [`PageMasterDrawer`] draws,
/// kept in a [`PageMasterCache`].
pub type PageMasterCanvas<'a> = Canvas<'a, PageMasterDrawer<'a>, PageMasterCache>;

/// The view's own state: its zoom, its scroll, its edit state and its page.
pub type PageMasterState = PageState<PageMasterCache>;

/// The page of a deck's notes master or handout master as the canvas's cache draws it, with
/// `options` and what the drawing is asked to record: one page, keyed by the page master's key.
#[derive(Clone, Copy)]
pub struct PageMasterDrawer<'a> {
    deck: &'a Deck,
    master: PageMaster,
    options: &'a RenderOptions<'a>,
}

impl<'a> PageMasterDrawer<'a> {
    #[must_use]
    pub fn new(deck: &'a Deck, master: PageMaster, options: &'a RenderOptions<'a>) -> Self {
        PageMasterDrawer {
            deck,
            master,
            options,
        }
    }

    /// The options the page is drawn with when it records what `asked` asks.
    fn options(&self, asked: DrawnFor) -> RenderOptions<'a> {
        RenderOptions {
            edit_geometry: asked.edit,
            text_ranges: asked.ranges,
            text_units: asked.units,
            graphic_parts: asked.parts,
            ..*self.options
        }
    }

    /// The page's key, for the one page there is.
    fn key(&self, page: usize) -> Option<&'static str> {
        (page == 0).then_some(self.master.key())
    }
}

impl Surface for PageMasterDrawer<'_> {
    fn page_count(&self) -> usize {
        1
    }

    fn page_box(&self, page: usize) -> Option<PageBox> {
        self.key(page).map(|_| PageBox::from(notes_size(self.deck)))
    }

    fn page_key(&self, page: usize) -> Option<&str> {
        self.key(page)
    }

    fn arrangement(&self) -> Arrangement {
        Arrangement::Single
    }

    /// Nothing: the page master's texts are templates, read on the pages that use them.
    fn reading(&self, _page: usize) -> Vec<Reading> {
        Vec::new()
    }
}

impl PageDrawer for PageMasterDrawer<'_> {
    type Drawing = DrawnSlide;

    fn page_key(&self, page: usize) -> Option<&str> {
        self.key(page)
    }

    fn draw(&self, page: usize, asked: DrawnFor) -> Result<DrawnSlide, CanvasError> {
        let key = self.key(page).ok_or(CanvasError::NoPage(page))?;
        drawn_as(key.to_owned(), page, &self.options(asked), |options| {
            render_page_master(self.deck, self.master, options)
        })
    }

    /// The placeholder whose words are being typed, drawn alone with them.
    fn compose(
        &self,
        page: usize,
        composing: &Composing<'_>,
        asked: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError> {
        self.key(page).ok_or(CanvasError::NoPage(page))?;
        let options = RenderOptions {
            text_geometry: true,
            ..self.options(asked)
        };
        render_page_master_composing(self.deck, self.master, composing, &options)
            .map_err(CanvasError::Render)
    }
}

/// The relations of the page master `master` of `deck` and of its theme.
fn relations(deck: &Deck, master: PageMaster) -> Option<(&[Relationship], &[Relationship])> {
    match master {
        PageMaster::Notes => deck
            .notes_master
            .as_ref()
            .map(|m| (&m.rels[..], &m.theme_rels[..])),
        PageMaster::Handout => deck
            .handout_master
            .as_ref()
            .map(|m| (&m.rels[..], &m.theme_rels[..])),
    }
}

/// The notes master the drawings of slides' notes were made under, with the contents of the
/// files it and its theme name.
#[derive(Default)]
pub(crate) struct NotesMasterDrawn {
    master: Option<NotesMaster>,
    files: Vec<Option<AssetId>>,
}

impl NotesMasterDrawn {
    /// Takes the notes master of `deck` in place of the one held, and says whether it is
    /// another or names other contents: the master is compared as a whole and each file it
    /// names looked up, whatever the deck's length.
    pub(crate) fn follow(&mut self, deck: &Deck) -> bool {
        let files = relations(deck, PageMaster::Notes)
            .map(|(own, theme)| contents(deck, own.iter().chain(theme)))
            .unwrap_or_default();
        if self.master == deck.notes_master && self.files == files {
            return false;
        }
        self.master.clone_from(&deck.notes_master);
        self.files = files;
        true
    }
}

/// Whether the page of `master` in `new` is drawn as that in `old`: the same page master naming
/// the same contents, the same sizes and default text style of the presentation, and the same
/// first slide master wherever the page takes something of it. Compared in place, nothing copied.
fn same_page(master: PageMaster, old: &Deck, new: &Deck) -> bool {
    let stated = match master {
        PageMaster::Notes => old.notes_master == new.notes_master,
        PageMaster::Handout => old.handout_master == new.handout_master,
    };
    let files = |deck: &Deck| {
        relations(deck, master).map(|(own, theme)| contents(deck, own.iter().chain(theme)))
    };
    // The handout master a source states takes nothing of a slide master.
    let borrows = master == PageMaster::Notes || new.handout_master.is_none();
    let presentation = |deck: &Deck| {
        let p = &deck.presentation;
        (p.sld_sz.clone(), p.notes_sz.clone())
    };
    stated
        && files(old) == files(new)
        && presentation(old) == presentation(new)
        && old.presentation.default_text_style == new.presentation.default_text_style
        && (!borrows || same_first_master(old, new))
}

/// Whether the page of the first slide master of `new` is drawn as that of `old`.
fn same_first_master(old: &Deck, new: &Deck) -> bool {
    fn first(deck: &Deck) -> Option<Template<'_>> {
        deck.masters.first().map(|master| Template {
            deck,
            master,
            layout: None,
        })
    }
    match (first(old), first(new)) {
        (Some(before), Some(now)) => before.same_as(now),
        (None, None) => true,
        _ => false,
    }
}

/// The page a page master view keeps between frames, in the canvas's picture cache, and the
/// build it was drawn under. It reads as the picture cache through `Deref`.
///
/// Bound: one page a page master, two at most, dropped by the build that changes them and
/// released when the view closes.
#[derive(Default)]
pub struct PageMasterCache {
    pages: PageCache<DrawnSlide>,
    /// The build the kept pages were last held to.
    under: Option<Arc<Deck>>,
}

impl PageMasterCache {
    /// Holds the kept pages to the build `deck`, once per build: a page is dropped when the
    /// build draws it otherwise ([`same_page`]). The view calls it before it draws.
    pub fn follow(&mut self, deck: &Arc<Deck>) {
        let Some(under) = &self.under else {
            self.under = Some(Arc::clone(deck));
            return;
        };
        if Arc::ptr_eq(under, deck) {
            return;
        }
        let changed: Vec<&str> = PageMaster::ALL
            .into_iter()
            .filter(|master| !same_page(*master, under, deck))
            .map(PageMaster::key)
            .collect();
        if !changed.is_empty() {
            self.pages.invalidate(&PartChanges::of(SLIDE, changed));
        }
        self.under = Some(Arc::clone(deck));
    }

    /// The page of the page master `master` of `deck`: the drawing kept, or drawn now with
    /// `options` and the character boxes of its words.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Arc<Deck>,
        master: PageMaster,
        options: &RenderOptions<'_>,
    ) -> Result<Arc<DrawnSlide>, CanvasError> {
        self.follow(deck);
        self.pages.drawn_by(
            &PageMasterDrawer::new(deck, master, options),
            0,
            drawn_for(options),
        )
    }

    /// Drops the pages and the build they were held to: the view closed.
    pub fn release(&mut self) {
        self.pages.invalidate(&PartChanges::everything());
        self.under = None;
    }
}

impl PageStore for PageMasterCache {
    type Drawing = DrawnSlide;
}

impl Deref for PageMasterCache {
    type Target = PageCache<DrawnSlide>;

    fn deref(&self) -> &PageCache<DrawnSlide> {
        &self.pages
    }
}

impl DerefMut for PageMasterCache {
    fn deref_mut(&mut self) -> &mut PageCache<DrawnSlide> {
        &mut self.pages
    }
}
