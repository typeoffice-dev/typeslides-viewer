//! What a host reads of a frameless viewer: a snapshot of the values its own bars draw, taken
//! at the end of each frame and compared with the one before it, so a `state` event names the
//! fields that changed.

use std::collections::BTreeSet;

use typecore_canvas::{ZOOM_STEPS, Zoom};
use typeslides_playback::{MediaKind, PlayerId, Position};

use typecore_model::ink::InkEffect;
use typeslides_panels::show::strokes::{Blank, Tool};

use super::InkState;
use crate::commands::Command;
use crate::commands::ViewerCommand;
use crate::{View, Viewer};
use typecore_app::dispatch::DispatchCore;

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

/// The screen that covers the show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowScreen {
    Black,
    White,
}

impl ShowScreen {
    /// The screen's name in a state.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            ShowScreen::Black => "black",
            ShowScreen::White => "white",
        }
    }
}

/// A media object of the slide the show stands on that plays or is paused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowMedia {
    /// The player's name: `media/<slide>/<shape id>`, `transition/<slide>` or
    /// `link/<slide>/<shape id>`.
    pub id: String,
    /// `"video"` or `"audio"`.
    pub kind: &'static str,
    pub paused: bool,
    pub muted: bool,
}

/// Where the show stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowState {
    /// The slide the show stands on or comes into; `None` on its end screen.
    pub slide: Option<usize>,
    /// The step on that slide.
    pub step: usize,
    /// How many steps the slide has (step 0 and one per click); 0 on the end screen.
    pub steps: usize,
    /// Whether a transition into the slide runs.
    pub transition: bool,
    /// The blank screen over the show.
    pub screen: Option<ShowScreen>,
    /// The tool the pointer works with: `"arrow"`, `"pen"`, `"pencil"`, `"highlighter"`,
    /// `"eraser"`, `"part-eraser"`, `"segment-eraser"`, `"ink-select"`, `"laser"` or `"zoom"`.
    pub tool: &'static str,
    /// Whether the grid of all slides covers the show.
    pub grid: bool,
    /// Whether the slide is magnified.
    pub zoomed: bool,
    /// The slide number typed before Return; empty for none.
    pub digits: String,
    /// Whether the pointer has rested so long that the viewer's own show would hide its bars
    /// and the pointer.
    pub idle: bool,
    /// The media playing or paused.
    pub media: Vec<ShowMedia>,
}

/// What a presenter's pane reads of a show, at the time it asks.
#[derive(Clone, Debug, PartialEq)]
pub struct PresenterData {
    pub slide: Option<usize>,
    pub step: usize,
    pub steps: usize,
    /// The slide and step the next press shows; `None` after the last.
    pub next: Option<(usize, usize)>,
    /// The notes of the slide shown, a paragraph each.
    pub notes: Vec<String>,
    /// How long the show has run, and how long the slide has been shown, in ms.
    pub elapsed_ms: u64,
    pub slide_ms: u64,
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
    /// Whether the rest of the deck is still being built after the slide a host asked for was
    /// shown: until it is, no command runs and the slides but that one are empty.
    pub building: bool,
    /// Whether the order tags of the animations show on the slide.
    pub animation_tags: bool,
    /// Whether the slide's effects are playing on the canvas.
    pub effects_playing: bool,
}

impl FrameState {
    /// The names of all the fields, in the order a state lists them.
    pub const FIELDS: [&'static str; 18] = [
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
        "building",
        "animationTags",
        "effectsPlaying",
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
        note(self.building != before.building, "building");
        note(
            self.animation_tags != before.animation_tags,
            "animationTags",
        );
        note(
            self.effects_playing != before.effects_playing,
            "effectsPlaying",
        );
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
        let scale = match self.slides.deck_view.canvas.zoom {
            Zoom::Scale(scale) => Some(scale),
            Zoom::Fit => self.slides.fitted,
        };
        let first = ZOOM_STEPS.first().copied().unwrap_or(0.1);
        let last = ZOOM_STEPS.last().copied().unwrap_or(4.0);
        FrameState {
            slides: self.slide_count(),
            hidden: self.slides.frame.skipped.list(),
            slide: self.slides.deck_view.slide,
            mode: match self.slides.view {
                View::Normal => FrameMode::Normal,
                View::Sorter => FrameMode::Sorter,
                View::Reading => FrameMode::Reading,
                View::Show | View::Presenter => FrameMode::Show,
            },
            zoom: ZoomState {
                fit: self.slides.deck_view.canvas.zoom == Zoom::Fit,
                scale,
                min: first,
                max: last,
            },
            selection: self
                .slides
                .deck_view
                .canvas
                .edit
                .selected_one()
                .map(|key| key.as_str().to_owned()),
            find: (!self.slides.deck_view.find.query.is_empty()).then(|| FindState {
                query: self.slides.deck_view.find.query.clone(),
                count: self.slides.deck_view.find.hits().len(),
                index: self.slides.deck_view.find.hit,
            }),
            show: self.show_state(),
            show_hidden: self.slides.settings.show_hidden,
            drawing: self.slides.frameless.drawing,
            problems: self.app.shown().map_or(0, |s| s.errors().len()),
            ink: self.ink_state(),
            dirty: self.package_changed(),
            can_undo: self.enabled(Command::Product(ViewerCommand::UndoInk)),
            can_redo: self.enabled(Command::Product(ViewerCommand::RedoInk)),
            building: self.is_building(),
            animation_tags: self.animations_open(),
            effects_playing: self.animations_playing(),
        }
    }
}

/// The name of a player in a state and in the events about it.
pub fn player_name(id: &PlayerId) -> String {
    match id {
        PlayerId::Media { slide, spid } => format!("media/{slide}/{spid}"),
        PlayerId::Transition { slide } => format!("transition/{slide}"),
        PlayerId::Link { slide, spid } => format!("link/{slide}/{spid}"),
        PlayerId::Effect { slide, sound, play } => format!("effect/{slide}/{sound}/{play}"),
    }
}

impl Viewer {
    /// Where the show stands and what its tools hold, `None` with no show.
    fn show_state(&self) -> Option<ShowState> {
        let position = self.show_position()?;
        let (slide, step, transition) = match position {
            Position::Step { slide, step, .. } => (Some(*slide), *step, false),
            Position::Transition { slide, .. } => (Some(*slide), 0, true),
            Position::End => (None, 0, false),
        };
        let tools = self.show_ink();
        let tool = tools.map_or("arrow", |t| match t.tool {
            Tool::Arrow => "arrow",
            Tool::Pen if t.effect == Some(InkEffect::Pencil) => "pencil",
            Tool::Pen => "pen",
            Tool::Highlighter => "highlighter",
            Tool::Eraser => "eraser",
            Tool::PartEraser => "part-eraser",
            Tool::SegmentEraser => "segment-eraser",
            Tool::Select => "ink-select",
            Tool::Laser => "laser",
            Tool::Zoom => "zoom",
        });
        let media = self
            .show_media()
            .into_iter()
            .map(|m| ShowMedia {
                id: player_name(&m.id),
                kind: match m.kind {
                    MediaKind::Video => "video",
                    MediaKind::Audio => "audio",
                },
                paused: m.paused,
                muted: m.mute,
            })
            .collect();
        Some(ShowState {
            slide,
            step,
            steps: self.slides.frameless.steps,
            transition,
            screen: tools.and_then(|t| t.blank).map(|b| match b {
                Blank::Black => ShowScreen::Black,
                Blank::White => ShowScreen::White,
            }),
            tool,
            grid: tools.is_some_and(|t| t.grid),
            zoomed: tools.is_some_and(|t| t.zoom.is_some()),
            digits: tools.map_or_else(String::new, |t| t.digits.text().to_owned()),
            idle: self.slides.frameless.idle,
            media,
        })
    }
}
