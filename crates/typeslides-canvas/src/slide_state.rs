//! What a presentation's canvas keeps between frames ([`CanvasState`]): the canvas's own state
//! ([`PageState`]), the notes of the slides as the notes pane shows them, their notes pages as
//! the notes page view shows them, and the show's played slides, dropped together when a build
//! changes a slide.

use std::ops::{Deref, DerefMut};

use typecore_registry::part::PartChanges;

use crate::notes::NotesState;
use crate::notes_page::NotesPageState;
use crate::played::PlayedCache;
use crate::slide_cache::SlideCache;
use typecore_canvas::canvas::PageState;

/// The canvas's state with the notes and the show's played slides a presentation keeps beside
/// it. It reads as the canvas's state ([`PageState`]) through `Deref`.
#[derive(Default)]
pub struct CanvasState {
    page: PageState<SlideCache>,
    /// The notes pane's state: its edit state, and the notes of the slides as it shows them.
    pub notes: NotesState,
    /// The notes page view's state: its zoom, scroll and edit state, and the notes pages of
    /// the slides as it shows them.
    pub notes_page: NotesPageState,
    played: PlayedCache,
}

impl CanvasState {
    /// Drops what the canvas, the notes and the show keep of the slides a build changed, or of
    /// every slide.
    pub fn invalidate(&mut self, changes: &PartChanges) {
        self.page.invalidate(changes);
        self.played.invalidate(changes);
        self.notes.invalidate(changes);
        self.notes_page.invalidate(changes);
    }

    /// Lets go of what a show held and no other view needs: the played slides and the pictures
    /// larger than a slide list's, which the normal view draws again at its own size. Pictures
    /// of the slide `keep` stay, to stand in for its picture at the size now drawn.
    pub fn release_show(&mut self, keep: &str) {
        self.played.invalidate(&PartChanges::everything());
        self.page.release_larger(keep);
    }

    /// The played slides kept ([`crate::PlayedScene`]).
    #[must_use]
    pub fn played(&self) -> &PlayedCache {
        &self.played
    }

    /// The cache of the show's played slides, to set the time its animated GIFs stand at.
    pub fn played_mut(&mut self) -> &mut PlayedCache {
        &mut self.played
    }

    /// The canvas's state and the show's played slides apart: a show's canvas draws through
    /// the one with a scene over the other ([`crate::PlayedScene::new`]).
    pub fn split(&mut self) -> (&mut PageState<SlideCache>, &mut PlayedCache) {
        (&mut self.page, &mut self.played)
    }
}

impl Deref for CanvasState {
    type Target = PageState<SlideCache>;

    fn deref(&self) -> &PageState<SlideCache> {
        &self.page
    }
}

impl DerefMut for CanvasState {
    fn deref_mut(&mut self) -> &mut PageState<SlideCache> {
        &mut self.page
    }
}
