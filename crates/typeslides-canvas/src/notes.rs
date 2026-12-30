//! The speaker notes of a slide as the notes pane shows them, on the shared canvas: each
//! slide's notes drawn by `typeslides_render::render_notes_pane` at the pane's width
//! ([`NotesPaneDrawer`]), searched through the same `SlideText` a slide is, and kept in the
//! canvas's picture cache ([`NotesCache`]). Words mode's caret, selection and input method over
//! the notes' body are the canvas's own, as over a slide's words; the words not built yet are
//! drawn by `typeslides_render::render_notes_pane_composing`.
//!
//! One edit: a slide a build changed loses its notes drawing alone (the cache keeps them by
//! their slide's key, `PageCache::invalidate`); a pane set otherwise (another width or ink), a
//! notes master other than the one the notes were drawn under or a file it names given other
//! contents drops every drawing ([`NotesCache::follow`]). The pane options are compared at each
//! drawing, the notes master and its files once a build, whatever the deck's length. A letter
//! typed into the pane draws the notes' body alone with the letter until its build lands, and
//! the pane is as tall as the body with it (`PageDrawer::compose_page`).
//!
//! Bound: the picture cache's (`typecore_canvas::drawn::DRAWN_LIMIT` drawings, its picture
//! budget).

use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Weak};

use egui::{Context, TextureId};
use typecore_canvas::canvas::{Canvas, PageState};
use typecore_canvas::drawn::{PageCache, PageStore};
use typecore_canvas::error::CanvasError;
use typecore_canvas::page::{DrawnFor, PageDrawer};
use typecore_canvas::reading::Reading;
use typecore_canvas::surface::Surface;
use typecore_canvas::transform::{Arrangement, PageBox};
use typecore_registry::part::PartChanges;
use typecore_render::boxes::text::SlideText;
use typecore_render::element_style::Composing;
use typeslides_model::deck::Deck;
use typeslides_render::{
    NotesPaneOptions, RenderOptions, Rendered, notes_text, render_notes_pane,
    render_notes_pane_composing,
};

use crate::page_master::NotesMasterDrawn;
use crate::slide_drawn::{DrawnSlide, composed_as, drawn_for, drawn_page};

/// The notes pane over the notes a [`NotesPaneDrawer`] draws, kept in a [`NotesCache`].
pub type NotesCanvas<'a> = Canvas<'a, NotesPaneDrawer<'a>, NotesCache>;

/// The notes pane's own state: its edit state and its drawings.
pub type NotesState = PageState<NotesCache>;

/// A slide's notes drawn for the pane.
#[derive(Debug)]
pub struct DrawnNotes {
    /// The notes drawn: a list as wide as the pane and as tall as the text.
    pub drawn: Arc<DrawnSlide>,
    /// Whether the slide has notes text.
    pub has_text: bool,
}

impl DrawnNotes {
    /// The size in px of the notes drawn.
    #[must_use]
    pub fn size(&self) -> (f64, f64) {
        let b = self.drawn.rendered.list.bounds();
        (b.width, b.height)
    }

    /// The notes' words, to search them.
    #[must_use]
    pub fn text(&self) -> SlideText<'_> {
        SlideText::new(&self.drawn.rendered.list, &self.drawn.rendered.text)
    }
}

/// The notes of a deck as the notes pane sets them, with `options` and what each drawing is
/// asked to record: a drawing for each slide, keyed by the slide's key.
#[derive(Clone, Copy)]
pub struct NotesPaneDrawer<'a> {
    deck: &'a Deck,
    options: &'a RenderOptions<'a>,
    pane: &'a NotesPaneOptions,
}

impl<'a> NotesPaneDrawer<'a> {
    #[must_use]
    pub fn new(deck: &'a Deck, options: &'a RenderOptions<'a>, pane: &'a NotesPaneOptions) -> Self {
        NotesPaneDrawer {
            deck,
            options,
            pane,
        }
    }

    /// The options the notes are drawn with when they record what `asked` asks.
    fn options(&self, asked: DrawnFor) -> RenderOptions<'a> {
        RenderOptions {
            edit_geometry: asked.edit,
            text_ranges: asked.ranges,
            text_units: asked.units,
            graphic_parts: asked.parts,
            ..*self.options
        }
    }
}

impl Surface for NotesPaneDrawer<'_> {
    fn page_count(&self) -> usize {
        self.deck.slides.len()
    }

    /// No size before the notes are drawn: they are as tall as their lines.
    fn page_box(&self, _: usize) -> Option<PageBox> {
        None
    }

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn arrangement(&self) -> Arrangement {
        Arrangement::Single
    }

    /// The note's words, read as one entry; nothing for a slide with no note.
    fn reading(&self, page: usize) -> Vec<Reading> {
        self.deck
            .slides
            .get(page)
            .and_then(|s| s.notes.as_ref())
            .and_then(|n| notes_text(&n.notes))
            .map(|text| Reading {
                alt: None,
                text: Some(text),
                name: None,
            })
            .into_iter()
            .collect()
    }
}

impl PageDrawer for NotesPaneDrawer<'_> {
    type Drawing = DrawnSlide;

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn draw(&self, page: usize, asked: DrawnFor) -> Result<DrawnSlide, CanvasError> {
        let pane = self.pane;
        drawn_page(
            self.deck,
            page,
            &self.options(asked),
            |deck, index, options| render_notes_pane(deck, index, pane, options),
        )
    }

    fn compose(
        &self,
        page: usize,
        composing: &Composing<'_>,
        asked: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError> {
        let options = RenderOptions {
            text_geometry: true,
            ..self.options(asked)
        };
        render_notes_pane_composing(self.deck, page, self.pane, composing, &options)
            .map_err(CanvasError::Render)
    }

    /// The pane is its one body on no ground: a line more makes it taller.
    fn compose_page(
        &self,
        page: usize,
        composing: &[Composing<'_>],
        asked: DrawnFor,
    ) -> Result<Option<DrawnSlide>, CanvasError> {
        let slide = self
            .deck
            .slides
            .get(page)
            .ok_or(CanvasError::NoPage(page))?;
        for body in composing {
            let drawn = composed_as(slide.key.clone(), page, &self.options(asked), |options| {
                render_notes_pane_composing(self.deck, page, self.pane, body, options)
            })?;
            if drawn.is_some() {
                return Ok(drawn);
            }
        }
        Ok(None)
    }
}

/// What the notes pane keeps between frames, in the canvas's picture cache, with the pane
/// options and the notes master its drawings were made under, and the build that master was last
/// compared with, held weakly. It reads as the picture cache through `Deref`.
#[derive(Default)]
pub struct NotesCache {
    pages: PageCache<DrawnSlide>,
    pane: Option<NotesPaneOptions>,
    master: NotesMasterDrawn,
    followed: Weak<Deck>,
}

impl NotesCache {
    /// Drops every drawing when the pane is set otherwise than `pane`, or `deck`'s notes master
    /// or the contents of a file it names is not the one the drawings were made under; the pane
    /// calls it before it draws. The masters are compared, each as large as its part, when `deck`
    /// is another build than the one followed last: a build's deck never changes while it is
    /// held, and the weak hold keeps its place from a later build.
    pub fn follow(&mut self, deck: &Arc<Deck>, pane: &NotesPaneOptions) {
        let built = Arc::downgrade(deck);
        let other_master = !Weak::ptr_eq(&self.followed, &built) && self.master.follow(deck);
        self.followed = built;
        if self.pane.as_ref() != Some(pane) || other_master {
            self.pages.invalidate(&PartChanges::everything());
            self.pane = Some(pane.clone());
        }
    }

    /// The notes of the slide at `index` set as `pane` asks: the drawing kept, or a new one
    /// drawn with `options`.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide is not in the deck or its notes cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Arc<Deck>,
        index: usize,
        pane: &NotesPaneOptions,
        options: &RenderOptions<'_>,
    ) -> Result<DrawnNotes, CanvasError> {
        self.follow(deck, pane);
        let slide = deck.slides.get(index).ok_or(CanvasError::NoPage(index))?;
        let drawn = self.pages.drawn_by(
            &NotesPaneDrawer::new(deck, options, pane),
            index,
            drawn_for(options),
        )?;
        let has_text = slide
            .notes
            .as_ref()
            .and_then(|n| notes_text(&n.notes))
            .is_some_and(|t| !t.trim().is_empty());
        Ok(DrawnNotes { drawn, has_text })
    }

    /// The notes of the slide at `index` rasterised at `scale` pixels a px and uploaded to
    /// `ctx`, with their size in pixels: the picture cache's picture of them.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the notes cannot be drawn or rasterised.
    pub fn picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        index: usize,
        pane: &NotesPaneOptions,
        options: &RenderOptions<'_>,
        scale: f64,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        self.follow(deck, pane);
        self.pages.picture_by(
            ctx,
            &NotesPaneDrawer::new(deck, options, pane),
            index,
            drawn_for(options),
            scale,
        )
    }

    /// How many notes drawings the cache made since it was created.
    #[must_use]
    pub fn work(&self) -> u64 {
        self.pages.work().drawn
    }
}

impl PageStore for NotesCache {
    type Drawing = DrawnSlide;
}

impl Deref for NotesCache {
    type Target = PageCache<DrawnSlide>;

    fn deref(&self) -> &PageCache<DrawnSlide> {
        &self.pages
    }
}

impl DerefMut for NotesCache {
    fn deref_mut(&mut self) -> &mut PageCache<DrawnSlide> {
        &mut self.pages
    }
}
