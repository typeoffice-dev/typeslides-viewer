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

/// The slides picked with ⇧, from the slide the pick began at to the one it was last taken to.
struct Run {
    from: usize,
    to: usize,
    /// The slides picked by it. Any others picked now were picked otherwise, and the run is over.
    picked: BTreeSet<usize>,
}

/// What the panels of one window share while a presentation is open.
#[derive(Default)]
pub struct DeckView {
    /// The slide shown, from 0. In a show, the slide the show stands on, or the last one it
    /// showed while it shows its end.
    pub slide: usize,
    /// The slides picked in the slide list or in the sorter besides the one shown.
    pub picked: BTreeSet<usize>,
    /// How ⇧ picked them, while it did.
    run: Option<Run>,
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
        let comments = DeckComments::of(shown, &self.time_zone);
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
    /// slides or takes it out (⌘), or adds the slides to it from the one the pick began at, the
    /// one shown (⇧), and answers the first of those picked as the slide to show; a plain press
    /// picks it alone, and answers it (PowerPoint 16.114, measured in its slide list).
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
            let run = self.run.take().filter(|run| self.holds(run));
            let (from, mut picked) = match run {
                Some(run) => (run.from, run.picked),
                None => (self.slide, BTreeSet::new()),
            };
            picked.extend(from.min(index)..=from.max(index));
            self.pick_run(from, index, picked)
        } else {
            self.picked.clear();
            Some(index)
        }
    }

    /// Whether the slides picked are those of `run`, the first of them shown.
    fn holds(&self, run: &Run) -> bool {
        run.picked == self.picked && run.picked.first() == Some(&self.slide)
    }

    /// The slide the keys go on from: the one the slides picked with ⇧ were picked from, else
    /// the one shown.
    #[must_use]
    pub fn pick_start(&self) -> usize {
        match &self.run {
            Some(run) if self.holds(run) => run.from,
            _ => self.slide,
        }
    }

    /// ⇧ with an arrow key in the slide list of a deck of `count` slides: takes the end of the
    /// slides picked to the `next` slide or to the one before, over the slide the pick began at
    /// too, and answers the first of them as the slide to show (PowerPoint 16.114, measured).
    pub fn step_pick(&mut self, next: bool, count: usize) -> Option<usize> {
        let (from, to) = match &self.run {
            Some(run) if self.holds(run) => (run.from, run.to),
            _ => (self.slide, self.slide),
        };
        let to = match next {
            true => (to + 1).min(count.saturating_sub(1)),
            false => to.saturating_sub(1),
        };
        self.pick_run(from, to, (from.min(to)..=from.max(to)).collect())
    }

    /// Picks the slides `picked`, those from `from` to `to` among them; the first of them where
    /// it is not the one shown. One slide alone is shown and not picked.
    fn pick_run(&mut self, from: usize, to: usize, picked: BTreeSet<usize>) -> Option<usize> {
        let first = picked.first().copied().unwrap_or(from);
        match picked.len() {
            0 | 1 => {
                self.picked.clear();
                self.run = None;
            }
            _ => {
                self.picked.clone_from(&picked);
                self.run = Some(Run { from, to, picked });
            }
        }
        (first != self.slide).then_some(first)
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

#[cfg(test)]
mod tests {
    use super::DeckView;
    use egui::Modifiers;

    /// A deck of five slides with the third shown.
    const COUNT: usize = 5;

    /// What the acts of one test leave: the slides picked and the one shown.
    struct Picks(DeckView);

    impl Picks {
        fn new() -> Self {
            Picks(DeckView {
                slide: 2,
                ..DeckView::default()
            })
        }

        fn told(&mut self, show: Option<usize>) -> (Vec<usize>, usize) {
            if let Some(slide) = show {
                self.0.slide = slide;
            }
            (self.0.picked.iter().copied().collect(), self.0.slide)
        }

        fn step(&mut self, next: bool) -> (Vec<usize>, usize) {
            let show = self.0.step_pick(next, COUNT);
            self.told(show)
        }

        fn press(&mut self, slide: usize, modifiers: Modifiers) -> (Vec<usize>, usize) {
            let show = self.0.pick(slide, modifiers);
            self.told(show)
        }
    }

    /// PowerPoint 16.114, measured: from the third of five slides, up, back over it and down.
    #[test]
    fn the_steps_with_shift_move_the_end_of_the_slides_picked() {
        let mut p = Picks::new();
        assert_eq!(p.step(false), (vec![1, 2], 1));
        assert_eq!(p.step(false), (vec![0, 1, 2], 0));
        assert_eq!(p.step(false), (vec![0, 1, 2], 0));
        assert_eq!(p.0.pick_start(), 2);
        assert_eq!(p.step(true), (vec![1, 2], 1));
        assert_eq!(p.step(true), (vec![], 2));
        assert_eq!(p.step(true), (vec![2, 3], 2));
        assert_eq!(p.step(true), (vec![2, 3, 4], 2));
        assert_eq!(p.step(false), (vec![2, 3], 2));
    }

    /// PowerPoint 16.114, measured: a press with ⇧, Home and End add slides and take none away.
    #[test]
    fn a_press_with_shift_adds_the_slides_from_the_start() {
        let mut p = Picks::new();
        assert_eq!(p.step(false), (vec![1, 2], 1));
        assert_eq!(p.press(4, Modifiers::SHIFT), (vec![1, 2, 3, 4], 1));
        let mut p = Picks::new();
        assert_eq!(p.press(0, Modifiers::SHIFT), (vec![0, 1, 2], 0));
        assert_eq!(p.press(4, Modifiers::SHIFT), (vec![0, 1, 2, 3, 4], 0));
        let mut p = Picks::new();
        assert_eq!(p.press(0, Modifiers::SHIFT), (vec![0, 1, 2], 0));
        assert_eq!(p.step(true), (vec![1, 2], 1));
        assert_eq!(p.press(3, Modifiers::NONE), (vec![], 3));
        assert_eq!(p.0.pick_start(), 3);
    }

    /// Slides picked otherwise end the run: ⇧ then picks from the slide shown.
    #[test]
    fn slides_picked_otherwise_end_the_run() {
        let mut p = Picks::new();
        assert_eq!(p.step(false), (vec![1, 2], 1));
        assert_eq!(p.press(4, Modifiers::COMMAND), (vec![1, 2, 4], 1));
        assert_eq!(p.0.pick_start(), 1);
        assert_eq!(p.press(3, Modifiers::SHIFT), (vec![1, 2, 3], 1));
        assert_eq!(p.step(true), (vec![1, 2, 3, 4], 1));
    }
}
