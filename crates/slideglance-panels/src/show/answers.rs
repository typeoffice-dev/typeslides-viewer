//! What the show answers its app ([`ShowAnswer`]) and the little it asks of it while it draws
//! ([`ShowHost`]).

use egui::{Pos2, Rect, Ui};
use slideglance_canvas::Skipped;
use slideglance_draw::{Link, NodeKey};
use slideglance_model::deck::Deck;
use slideglance_playback::{CaptionTrack, MediaSource};
use typecore_canvas::CanvasError;
use typecore_l10n::Message;

use super::ink::select::Dragging;
use super::media_frame::{Caption, MediaFile};
use super::strokes::{Stroke, Width};

/// What the show leaves to the app, in the order it happened, once the call that drew or moved
/// it returns.
#[derive(Clone, Debug)]
pub enum ShowAnswer<R> {
    /// A command pressed on the show's bars or menus, typed, or given by a press or a gesture:
    /// the app runs it through its command table.
    Run(R),
    /// A link to somewhere outside the presentation (a web page, a file, another
    /// presentation, a program): the app asks or opens it. A link within the presentation the
    /// show follows itself.
    Link(Link),
    /// The show asks to end and drew ink: the app asks whether to keep it and ends the show
    /// with [`super::ShowCx::finish_show`] after it keeps or drops the ink.
    KeepInk,
    /// The show ended and the view it started from is back.
    Ended(ShowEndCause),
    /// An edit of the presentation's own ink, which the show's erasers and its ink select made
    /// on a slide's saved strokes: the app writes it at once.
    SavedInk(SavedInkEdit),
    /// The normal view's strokes of the slide `slide` (key `key`) grew past `before`: the app
    /// takes the new ones on their way to the presentation.
    Strokes {
        slide: usize,
        key: String,
        before: usize,
    },
    /// A sentence for the status line.
    Notice(Message),
    /// The normal view's drawing tool turns off: its ink tools bar closed.
    DrawOff,
    /// What an embedding host is told (a frameless viewer).
    Frameless(FramelessEvent),
}

/// Why a show ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowEndCause {
    /// It stepped past its end screen, or its end screen was left with 「검은 화면으로 끝내기」
    /// off.
    End,
    /// It was ended (Escape, 「쇼 마침」, another view, a call of the app).
    Ended,
}

/// An edit of the presentation's saved ink the show made.
#[derive(Clone, Debug, PartialEq)]
pub enum SavedInkEdit {
    /// The eraser's drag on the slide `slide` touched these strokes (each a part's file and the
    /// stroke's place in it): they go whole.
    EraseStrokes {
        slide: usize,
        picks: Vec<(String, usize)>,
    },
    /// The part eraser passed along `path` (slide pixels) reaching `reach`.
    ErasePart {
        slide: usize,
        path: Vec<Pos2>,
        reach: f32,
    },
    /// The segment eraser passed along `path` (slide pixels) reaching `reach`.
    EraseSegments {
        slide: usize,
        path: Vec<Pos2>,
        reach: f32,
    },
    /// The strokes picked moved or were sized: each point (slide pixels) through the drag's
    /// map, given as the screen's place of the slide (`slide_min`, points per slide pixel
    /// `per`) and the drag.
    Transform {
        slide_min: Pos2,
        per: f32,
        drag: Dragging,
    },
    /// The ink menu's 「잉크 복사」.
    Copy,
    /// The ink menu's 「잉크 붙여넣기」.
    Paste,
    /// The ink menu's colour `index` for the strokes picked.
    Recolour(usize),
    /// The ink menu's width for the strokes picked.
    Rewidth(Width),
}

/// The show's strokes the app keeps when the show ends ([`super::ShowCx::finish_show`]): for each
/// slide that holds some, its key and its strokes in slide heights.
pub type KeptInk = Vec<(String, Vec<Stroke>)>;

/// What a frameless viewer's host is told of the show.
#[derive(Clone, Debug, PartialEq)]
pub enum FramelessEvent {
    /// Whether the pointer rested so long the show hides its bars.
    Idle(bool),
    /// A secondary press asked for the menu of more options at `(x, y)`.
    Menu { x: f32, y: f32 },
    /// A press on the show did `action` (`link`, `trigger`, `media`, `next`) on `key`.
    Clicked {
        action: &'static str,
        key: Option<String>,
    },
    /// The slide `slide` at `step` was drawn: still `drawing` or not, `ok` whole, and whether it
    /// waits for fonts the user is asked about.
    Drawn {
        slide: usize,
        step: Option<usize>,
        drawing: bool,
        ok: bool,
        fonts: bool,
    },
}

/// What a notice of the show is about.
pub type ShowNotice = Message;

/// What the show asks of its app while it draws: the app's records of how a slide was drawn,
/// the card and the sentence for a slide that could not be, and the files a medium names.
pub trait ShowHost {
    /// Notes that the slide `slide` was drawn, or why not.
    fn drew(&mut self, slide: usize, error: Option<&CanvasError>);

    /// Notes that the slide `slide` (key `key`) was drawn without the elements `skipped` names.
    fn drew_without(&mut self, slide: usize, key: &str, skipped: &[Skipped]);

    /// Whether `error` is a slide waiting for font groups the user is asked to fetch.
    fn asks_for_fonts(&self, error: Option<&CanvasError>) -> bool;

    /// Draws the card in the place of the slide `slide` at `rect`, which waits for the font
    /// groups `groups`.
    fn waiting_card(&mut self, ui: &mut Ui, rect: Rect, slide: usize, groups: &[String]);

    /// The sentence that says why a slide could not be drawn.
    fn failed_reason(&self, error: &CanvasError) -> Message;

    /// The file the medium `source` of `deck` names, or the sentence saying why it does not
    /// play.
    ///
    /// # Errors
    ///
    /// The sentence for the status line when the source is missing or refused.
    fn media_file(&self, deck: &Deck, source: &MediaSource) -> Result<MediaFile, Message>;

    /// The caption tracks of `tracks` the media host can load, in order.
    fn captions(&self, deck: &Deck, tracks: &[CaptionTrack]) -> Vec<Caption>;
}

/// A key the show answers it pressed, for [`FramelessEvent::Clicked`].
pub(crate) fn key_text(key: Option<&NodeKey>) -> Option<String> {
    key.map(|k| k.as_str().to_owned())
}
