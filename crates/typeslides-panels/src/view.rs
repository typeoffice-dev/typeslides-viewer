//! The view state the panels of one window share (viewer.md 「공용 패널」 `DeckView`): the slide
//! shown, the slides picked, the sections folded, what the slide list and the sorter keep, the
//! slides marked 「방금 바뀜」, the find and its hits, the notes pane's size, the comment threads,
//! and the window's one canvas state, whose slide pictures the centre
//! slide, the previews and the notes are drawn from. It holds no session.
//!
//! One build reaches it once ([`DeckView::rebuilt`]): the canvas drops the slides the build
//! changed and the picks keep to the slides the deck still has; nothing else is made again.
//!
//! Bound: the canvas state's ([`typeslides_canvas::SlideCache`], the notes and played caches),
//! the picked slides (at most the deck's slide count), the folded sections (at most the deck's
//! sections), the marks [`ChangedMarks`] bounds, the hits of one search ([`Find`]) and one
//! generation for each [`Panel`].

use std::collections::{BTreeMap, BTreeSet};

use egui::Modifiers;
use typecore_registry::part::PartChanges;
use typeslides_canvas::CanvasState;

use crate::SlidesShownOf;
use crate::comments::{DeckComments, ShownZone};
use crate::find::{Find, SearchFailure, TemplateFind};
use crate::list::{ListState, SorterState, targets_of};
use crate::notes::NotesPane;
use crate::show::ShowState;
use typecore_panels::changed::ChangedMarks;
use typecore_panels::comments::{CommentSource, CommentsPane};
use typecore_panels::shown::Shown;

/// What draws from the build shown in a window: the shared panels and the app's centre slide,
/// each noting the generation of [`Shown`] it drew ([`DeckView::drew`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Panel {
    SlideList,
    Notes,
    Comments,
    StatusBar,
    Sorter,
    /// The app's centre slide (the viewer's normal view, the editor's edit canvas).
    Canvas,
}

/// What [`DeckView::rebuilt`] did with a build.
#[derive(Debug)]
pub struct Rebuilt {
    /// Whether the build changed a slide.
    pub changed: bool,
    /// The slides the find could not draw to search again.
    pub failures: Vec<SearchFailure>,
}

/// What the panels of one window share while a presentation is open.
#[derive(Default)]
pub struct DeckView {
    /// The slide shown, from 0. In a show, the slide the show stands on, or the last one it
    /// showed while it shows its end.
    pub slide: usize,
    /// The slides picked in the slide list or in the sorter besides the one shown.
    pub picked: BTreeSet<usize>,
    /// The names of the deck's sections folded under their headers in the slide list and the
    /// sorter alike.
    pub folded: Vec<String>,
    /// What the slide list keeps between frames.
    pub list: ListState,
    /// What the sorter keeps between frames.
    pub sorter: SorterState,
    /// The slides that just changed from outside.
    pub changed: ChangedMarks,
    /// The find: the words searched for and the hits.
    pub find: Find,
    /// The master view's pages, which its canvas and the find share, and whether the find
    /// searches the masters' and layouts' own words: in an app with a master view (the editor),
    /// not in the viewer.
    pub templates: TemplateFind,
    /// The speaker notes pane: open, its size and the notes' ink.
    pub notes: NotesPane,
    /// The comments pane: open, the threads of the build shown, the one shown and the element
    /// outlined for a moment.
    pub comments: CommentsPane,
    /// The time zone the comments pane shows a modern comment's time in.
    pub time_zone: ShownZone,
    /// The window's canvas: the slide pictures, the notes drawings and the played slides every
    /// view draws through, one bound and one invalidation for all of them.
    pub canvas: CanvasState,
    /// The reading view, the slide show or the presenter view in progress ([`crate::show`]).
    pub show: Option<ShowState>,
    /// The generation of the build shown each panel last drew, one entry per panel.
    drawn: BTreeMap<Panel, u64>,
    /// The time of the last frame something on the screen moved in ([`DeckView::end_frame`]).
    pub(crate) moved_at: Option<f64>,
}

impl DeckView {
    /// After a build of `shown` that changed `changes`: the canvas drops the slides it changed,
    /// which every view then draws again from the new build; the picks keep to the slides the
    /// deck still has; the comment threads and the find's hits of the slides it changed are read
    /// again and the others kept; the slide shown is kept within the deck; and the generations
    /// the panels drew are let go until they draw this build. What it did.
    pub fn rebuilt(&mut self, shown: &Shown, changes: &PartChanges) -> Rebuilt {
        let deck = shown.built().map(|b| b.deck.as_ref());
        let count = deck.map_or(0, |d| d.slides.len());
        self.picked.retain(|&i| i < count);
        self.slide = self.slide.min(count.saturating_sub(1));
        self.drawn.clear();
        let changed = !changes.is_empty();
        if changed {
            self.canvas.invalidate(changes);
            // A show reads the timing of the slides the build changed again and stays on its
            // step; nothing of the other slides is read.
            if let (Some(show), Some(deck)) = (self.show.as_mut(), deck)
                && let Some(i) = show.edited(deck, changes)
            {
                self.slide = i;
            }
        }
        let comments = deck.map(|deck| DeckComments {
            deck,
            zone: &self.time_zone.0,
        });
        self.comments
            .rebuilt(comments.as_ref().map(|c| c as &dyn CommentSource), changes);
        // A build that drew no slide again may still have changed a master's or a layout's own
        // words, which the find reads where an app has a master view.
        let failures = match changed || self.templates.searched {
            true => self.search_again(Some(shown), changes),
            false => Vec::new(),
        };
        Rebuilt { changed, failures }
    }

    /// Shows the slide `index` of `shown`, kept within the deck.
    pub fn go_to(&mut self, shown: Option<&Shown>, index: usize) {
        let count = shown
            .and_then(Shown::built)
            .map_or(0, |b| b.deck.slides.len());
        self.slide = index.min(count.saturating_sub(1));
    }

    /// Notes that `panel` drew the build of `shown`'s generation: every panel drawing in one
    /// frame draws the same one.
    pub fn drew(&mut self, panel: Panel, shown: &Shown) {
        self.drawn.insert(panel, shown.generation());
    }

    /// The generation of the build shown each panel last drew.
    #[must_use]
    pub fn drawn(&self) -> &BTreeMap<Panel, u64> {
        &self.drawn
    }

    /// A press on the slide `index` of a list, with `modifiers` held: adds it to the picked
    /// slides or takes it out (⌘), or picks the slides from the one shown to it (⇧); a plain
    /// press picks it alone, and answers it as the slide to show.
    pub fn pick(&mut self, index: usize, modifiers: Modifiers) -> Option<usize> {
        if modifiers.command {
            if self.picked.is_empty() {
                self.picked.insert(self.slide);
            }
            if !self.picked.remove(&index) {
                self.picked.insert(index);
            }
            if self.picked.len() == 1 && self.picked.contains(&self.slide) {
                self.picked.clear();
            }
            None
        } else if modifiers.shift {
            let (from, to) = (self.slide.min(index), self.slide.max(index));
            self.picked = (from..=to).collect();
            None
        } else {
            self.picked.clear();
            Some(index)
        }
    }

    /// Shows a field editing the name of the section `section` (by its place among the deck's
    /// sections) in place of its header in the slide list, starting from `name`; the list
    /// answers the name typed ([`crate::SlideListAnswer::RenameSection`]) when the field ends.
    pub fn rename_section(&mut self, section: usize, name: String) {
        self.list.renaming = Some(crate::list::SectionRename { section, name });
    }

    /// A list's slide menu opened on `slide`: the slide is picked alone unless it is one of the
    /// slides the menu acts on; the slide to show then.
    pub fn menu_opened(&mut self, slide: usize) -> Option<usize> {
        if targets_of(&self.picked, self.slide).contains(&slide) {
            return None;
        }
        self.picked.clear();
        Some(slide)
    }
}
