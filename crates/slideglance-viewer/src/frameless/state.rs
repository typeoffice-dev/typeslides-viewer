//! What a host reads of a frameless viewer: a snapshot of the values its own bars draw, taken
//! at the end of each frame and compared with the one before it, so a `state` event names the
//! fields that changed.

use std::collections::BTreeSet;

use slideglance_canvas::{ZOOM_STEPS, Zoom};
use slideglance_playback::Position;

use super::InkState;
use crate::commands::Command;
use crate::{View, Viewer};

/// How the slide area shows the deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameMode {
    /// The slide, zoomed and scrolled as the normal view does.
    Normal,
    /// Every slide as a picture in a grid.
    Sorter,
    /// The slides one by one, fitted to the area, stepped through as a show.
    Reading,
    /// The slide show.
    Show,
}

impl FrameMode {
    /// The mode's name in a state.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            FrameMode::Normal => "normal",
            FrameMode::Sorter => "sorter",
            FrameMode::Reading => "reading",
            FrameMode::Show => "show",
        }
    }
}

/// The zoom of the normal view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomState {
    /// Whether the slide is fitted to the area.
    pub fit: bool,
    /// Screen points per slide pixel, as shown (the fitted one while fitted); `None` before the
    /// slide was first drawn fitted.
    pub scale: Option<f32>,
    pub min: f32,
    pub max: f32,
}

/// The find the viewer runs.
#[derive(Clone, Debug, PartialEq)]
pub struct FindState {
    pub query: String,
    /// How many places the query was found in.
    pub count: usize,
    /// The result shown, from 0.
    pub index: Option<usize>,
}

/// Where the show stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShowState {
    /// The slide the show stands on or comes into; `None` on its end screen.
    pub slide: Option<usize>,
    /// The step on that slide.
    pub step: usize,
    /// Whether a transition into the slide runs.
    pub transition: bool,
}

/// The values a host reads.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameState {
    /// The slides of the deck.
    pub slides: usize,
    /// The slides the show skips, in order.
    pub hidden: Vec<usize>,
    /// The slide shown, from 0.
    pub slide: usize,
    pub mode: FrameMode,
    pub zoom: ZoomState,
    /// The key of the one element selected.
    pub selection: Option<String>,
    pub find: Option<FindState>,
    pub show: Option<ShowState>,
    /// Whether the settings show the slides the deck hides.
    pub show_hidden: bool,
    /// Whether the slide shown is still being drawn.
    pub drawing: bool,
    /// How many errors the deck's build reported.
    pub problems: usize,
    /// The ink tool that is on, `None` when none is.
    pub ink: Option<InkState>,
    /// Whether the ink or the hidden slides changed since the package was opened or exported
    /// (`exportPptx`): false for a presentation that holds no package from memory.
    pub dirty: bool,
    /// Whether `undo-ink` and `redo-ink` run.
    pub can_undo: bool,
    pub can_redo: bool,
}

impl FrameState {
    /// The names of all the fields, in the order a state lists them.
    pub const FIELDS: [&'static str; 15] = [
        "slides",
        "hidden",
        "slide",
        "mode",
        "zoom",
        "selection",
        "find",
        "show",
        "showHidden",
        "drawing",
        "problems",
        "ink",
        "dirty",
        "canUndo",
        "canRedo",
    ];

    /// The names of the fields that differ from `before`.
    #[must_use]
    pub fn changed(&self, before: &FrameState) -> Vec<&'static str> {
        let mut changed = Vec::new();
        let mut note = |differs: bool, name: &'static str| {
            if differs {
                changed.push(name);
            }
        };
        note(self.slides != before.slides, "slides");
        note(self.hidden != before.hidden, "hidden");
        note(self.slide != before.slide, "slide");
        note(self.mode != before.mode, "mode");
        note(self.zoom != before.zoom, "zoom");
        note(self.selection != before.selection, "selection");
        note(self.find != before.find, "find");
        note(self.show != before.show, "show");
        note(self.show_hidden != before.show_hidden, "showHidden");
        note(self.drawing != before.drawing, "drawing");
        note(self.problems != before.problems, "problems");
        note(self.ink != before.ink, "ink");
        note(self.dirty != before.dirty, "dirty");
        note(self.can_undo != before.can_undo, "canUndo");
        note(self.can_redo != before.can_redo, "canRedo");
        changed
    }
}

/// The slides of the deck that the show skips, kept up to date a build at a time: a build
/// changes the entries of the slides it changed and no others.
#[derive(Clone, Debug, Default)]
pub(crate) struct Skipped {
    set: BTreeSet<usize>,
}

impl Skipped {
    /// Reads the entries of `changed` again from `hidden` (whether each slide of the deck is
    /// hidden), and drops the entries past the `count` slides the deck has.
    pub(crate) fn rebuilt(&mut self, count: usize, changed: impl Iterator<Item = (usize, bool)>) {
        self.set.retain(|&i| i < count);
        for (index, hidden) in changed {
            match hidden {
                true => self.set.insert(index),
                false => self.set.remove(&index),
            };
        }
    }

    pub(crate) fn list(&self) -> Vec<usize> {
        self.set.iter().copied().collect()
    }
}

impl Viewer {
    /// The values a host reads now. The work does not grow with the deck: the slide count and
    /// the hidden slides are kept per build, and the rest are single fields.
    #[must_use]
    pub fn frame_state(&self) -> FrameState {
        let scale = match self.canvas.zoom {
            Zoom::Scale(scale) => Some(scale),
            Zoom::Fit => self.fitted,
        };
        let first = ZOOM_STEPS.first().copied().unwrap_or(0.1);
        let last = ZOOM_STEPS.last().copied().unwrap_or(4.0);
        FrameState {
            slides: self.slide_count(),
            hidden: self.frame.skipped.list(),
            slide: self.slide,
            mode: match self.view {
                View::Normal => FrameMode::Normal,
                View::Sorter => FrameMode::Sorter,
                View::Reading => FrameMode::Reading,
                View::Show | View::Presenter => FrameMode::Show,
            },
            zoom: ZoomState {
                fit: self.canvas.zoom == Zoom::Fit,
                scale,
                min: first,
                max: last,
            },
            selection: self
                .canvas
                .edit
                .selected_one()
                .map(|key| key.as_str().to_owned()),
            find: (!self.query.is_empty()).then(|| FindState {
                query: self.query.clone(),
                count: self.hits.len(),
                index: self.hit,
            }),
            show: self.show_position().map(|position| match position {
                Position::Step { slide, step, .. } => ShowState {
                    slide: Some(*slide),
                    step: *step,
                    transition: false,
                },
                Position::Transition { slide, .. } => ShowState {
                    slide: Some(*slide),
                    step: 0,
                    transition: true,
                },
                Position::End => ShowState {
                    slide: None,
                    step: 0,
                    transition: false,
                },
            }),
            show_hidden: self.settings.show_hidden,
            drawing: self.frame.drawing,
            problems: self.shown.as_ref().map_or(0, |s| s.errors().len()),
            ink: self.ink_state(),
            dirty: self.package_changed(),
            can_undo: self.enabled(Command::UndoInk),
            can_redo: self.enabled(Command::RedoInk),
        }
    }
}
