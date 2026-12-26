//! The viewer run without its frame (embedding.md 「프레임 없는 뷰어」): the same viewer, with
//! no menu, bar, pane, dialog or status line drawn. Only the slide area is drawn, in the view
//! the viewer is in; every other feature is a call, and what the frame would have drawn comes
//! out as data a host draws in its own interface.
//!
//! A host calls [`Viewer::run_by_id`] with a command's identifier in the viewer's command
//! table ([`crate::commands`]): the command runs if [`Viewer::enabled`] says it does, as it
//! does from a key or a bar's button. The table is the viewer's alone; commands that act on
//! the frame itself (menus, panes, bars, the settings and about pages, the presenter view,
//! the grid of all slides) are never enabled in a frameless viewer ([`is_frame_command`]).
//! What a command cannot carry (a number, a text) is an argument of the call ([`CallArgs`]).
//!
//! A frame ends with [`App::take_events`]: the changes of the values a host reads
//! ([`FrameState`], as one `state` event naming the fields that changed), the questions the
//! viewer's dialogs would ask ([`Prompt`], answered through the same call), the refusal of an
//! open, and a request to open ([`FrameEvent`]). One edit adds the comparison of a fixed number
//! of fields and, for the slides the build changed, their entry in the hidden list.
//!
//! Bound: the events not yet taken, [`MAX_EVENTS`], the oldest dropped first, and the hidden
//! list, one entry for each slide the deck hides.

mod args;
mod deck;
mod effects;
mod info;
mod ink;
mod prompts;
mod state;
mod thumbnails;

use std::collections::{BTreeSet, VecDeque};

pub use args::{ArgValue, CallArgs};
pub use deck::{
    DeckChanges, DeckInfo, NoteParagraph, NoteRun, OutlineEntry, SectionInfo, SlideInfo,
    TransitionInfo,
};
pub use effects::{EffectInfo, EffectsEnd, EffectsError};
use egui::{Context, Ui};
pub use info::{Problem, Properties};
pub use ink::{InkState, InkTarget, StrokeInfo};
pub use prompts::{Prompt, PromptKind, PromptReason};
pub use state::{
    FindState, FrameMode, FrameState, PresenterData, ShowMedia, ShowScreen, ShowState, ZoomState,
    player_name,
};
pub use thumbnails::{MAX_THUMBNAIL_WIDTH, Thumbnail, ThumbnailError};
use typecore_canvas::Ahead;
use typecore_canvas::CanvasError;
use typecore_canvas::Need;
use typecore_look::pace::ask_next_frame;
use typecore_render::RenderError;

pub(crate) use state::Skipped;

use crate::commands::{Command, Group, commands};
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::{View, Viewer};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::fonts_ui::FontsUiCore;
use typecore_app::refusal::OpenRefusal;
use typecore_commands::CoreCommand;
use typecore_commands::{Chord, Input};
use typeslides_panels::SlidesShownOf;

/// The most events kept until a host takes them.
pub const MAX_EVENTS: usize = 256;

/// Why a call was not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallError {
    /// No command has the identifier.
    UnknownCommand(String),
    /// The command is not enabled now, or acts on the frame the viewer does not draw.
    Disabled(String),
    /// A value the call must carry is missing or not of the kind the command takes.
    BadArguments { id: String, name: &'static str },
    /// The command was enabled and did not do anything.
    Declined(String),
    /// A reply to a question while no such question is asked.
    NoPrompt(Option<PromptKind>),
}

impl CallError {
    fn bad(id: &str, name: &'static str) -> Self {
        CallError::BadArguments {
            id: id.to_owned(),
            name,
        }
    }

    /// The code a host tests.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            CallError::UnknownCommand(_) => "unknown-command",
            CallError::Disabled(_) => "disabled",
            CallError::BadArguments { .. } => "bad-arguments",
            CallError::Declined(_) => "declined",
            CallError::NoPrompt(_) => "no-prompt",
        }
    }
}

/// An open the viewer refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The code a host tests (`not-a-presentation`, `unreadable-pptx`, ...).
    pub code: &'static str,
    /// The file or folder the open named, when it named one.
    pub name: Option<String>,
}

/// Something that happened in a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum FrameEvent {
    /// The values a host reads changed in `changed`.
    State {
        changed: Vec<&'static str>,
        state: Box<FrameState>,
    },
    /// The viewer asks a question; the answer is a call.
    Prompt(Prompt),
    /// An open was refused.
    Refused(Refused),
    /// A presentation was opened and is shown.
    Opened { slides: usize },
    /// The rest of a presentation opened with a slide first is built: `slides` is the slides it
    /// has, none when it could not be built.
    DeckReady { slides: usize },
    /// Builds changed these slides ([`Viewer::take_deck_changes`]): a host refreshes only those.
    Deck(DeckChanges),
    /// The viewer asks the host to let the user choose a presentation (`open`).
    OpenRequest,
    /// A slide, or a step of a slide in a show, was drawn whole on the canvas, with its fonts
    /// and at the size shown: the state's `drawing` went off for it.
    SlideDrawn(DrawnAt),
    /// A stroke was finished (embedding.md 「잉크」), whichever target it goes to.
    Ink(StrokeInfo),
    /// The session kept the ink edit of `slide`: `saved` says where (`memory`, `file` or
    /// `file-signature-dropped`) and `ticket` is the number it gave the edit.
    InkSaved {
        slide: Option<usize>,
        saved: &'static str,
        ticket: u64,
    },
    /// The ink edit of `slide` was refused or could not be written: `code` is a name a host
    /// tests and `message` an English sentence for a log.
    InkUnsaved {
        slide: Option<usize>,
        code: &'static str,
        message: String,
    },
    /// The show moved to a slide and step (not sent when only a tool, a screen or the media
    /// changed: those are in the `state` event).
    Show { slide: usize, step: usize },
    /// The show ended.
    ShowEnded(ShowEnd),
    /// A press on the show did something.
    ShowClicked(ShowClick),
    /// A secondary press on the show asks for the menu of more options, at the point
    /// `(x, y)` of the area, in points.
    ShowMenu { x: f32, y: f32 },
    /// A link was pressed that the viewer does not follow itself: the host decides.
    Link(LinkEvent),
    /// Something happened to the media a show plays.
    Media(MediaEvent),
    /// The page went into or left full screen, or the browser refused it.
    Fullscreen { on: bool, refused: bool },
    /// The selection on the slide shown moved to a shape with an effect (`index` is its first
    /// effect among the slide's rows and `shape` its id), or left every such shape (both none).
    EffectSelected {
        slide: usize,
        index: Option<usize>,
        shape: Option<String>,
    },
    /// The play of the slide's effects ended.
    EffectsEnded(EffectsEnd),
}

/// Why a show ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowEnd {
    /// Escape or another key or button of the show.
    Escape,
    /// The next step from the end screen.
    End,
    /// A call of the host.
    Api,
    /// The browser left full screen.
    Fullscreen,
}

impl ShowEnd {
    /// The reason's name in an event.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            ShowEnd::Escape => "escape",
            ShowEnd::End => "end",
            ShowEnd::Api => "api",
            ShowEnd::Fullscreen => "fullscreen",
        }
    }
}

/// What a press on the show did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowClick {
    /// `"next"`, `"link"`, `"trigger"` or `"media"`.
    pub action: &'static str,
    /// The key of the element pressed, when it was one.
    pub key: Option<String>,
}

/// A link the host decides on (the viewer follows no link outside the deck itself).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkEvent {
    /// `"url"`, `"mail"`, `"file"`, `"presentation"`, `"program"`, `"macro"` or `"verb"`.
    pub kind: &'static str,
    /// The address checked and written out again, or the name as the deck states it.
    pub target: String,
    /// The slide a link to a presentation names, from 1.
    pub slide: Option<u32>,
}

/// What happened to a show's media.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaEvent {
    /// `"blocked"` (the browser refused to play without a person's action), `"unplayable"`
    /// (a file the deck lacks or the browser cannot play) or `"error"`.
    pub phase: &'static str,
    /// The player's name, as in the state's media.
    pub id: String,
}

/// A command the host can run, as the command table lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandInfo {
    pub id: &'static str,
    /// The group of the table the command belongs to.
    pub group: &'static str,
    /// Whether the command runs now.
    pub enabled: bool,
    /// The default keys, each written `Mod+Alt+Shift+key` (`Mod` is ⌘ on macOS and Ctrl
    /// elsewhere, `key` the DOM `KeyboardEvent.key` name).
    pub keys: Vec<String>,
}

/// What a canvas drew whole: a slide of the normal view, or a slide and step of a show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawnAt {
    /// Whether it is the show's canvas.
    pub show: bool,
    /// The slide, from 0.
    pub slide: usize,
    /// The step of the show the slide stands at, from 0; none in the normal view.
    pub step: Option<usize>,
}

/// What a frameless viewer keeps beside the viewer's own state.
#[derive(Default)]
pub(crate) struct Frame {
    /// Whether the viewer is frameless.
    pub(crate) on: bool,
    /// The values the last `state` event gave.
    last: Option<FrameState>,
    events: VecDeque<FrameEvent>,
    /// How many passwords were given to the package waiting for one.
    pub(crate) password_tries: u32,
    /// Whether the slide shown was still being drawn at its last frame.
    pub(crate) drawing: bool,
    /// What the last frame drew whole, as `slideDrawn` told it; none while it draws.
    pub(crate) drawn: Option<DrawnAt>,
    /// Whether the slide shown waits for fonts that are not here (the viewer asks the user to
    /// fetch them or to draw without): the state's `drawing` stays on until it does not.
    pub(crate) fonts_waiting: bool,
    /// Whether a link to a web address is opened by the viewer (`links: "open"`) and not left
    /// to the host.
    pub(crate) links_open: bool,
    /// Whether the question before a PDF export was answered, so the host may export.
    pub(crate) pdf_ready: bool,
    /// The question announced, and which try of the password it asked for.
    announced: Option<(PromptKind, u32)>,
    /// How many presentations were opened, and how many of them were announced.
    pub(crate) opened: u64,
    opened_announced: u64,
    /// Whether the rest of a presentation was built since the last frame.
    pub(crate) completed: bool,
    /// How many steps the slide the show stands on has, as of the last frame.
    pub(crate) steps: usize,
    /// Whether the pointer has rested so long that the show would hide its bars.
    pub(crate) idle: bool,
    /// Whether the pointer stays visible while it rests.
    pub(crate) keep_pointer: bool,
    /// The slide and step the last `show` event told.
    shown: Option<(usize, usize)>,
    /// Whether a call of the host is being run.
    pub(crate) api: bool,
}

/// What a frameless viewer keeps of the presentation beside the frame's own state.
#[derive(Default)]
pub(crate) struct SlidesFrame {
    /// The slides the show skips.
    pub(crate) skipped: Skipped,
    /// The scale the canvas last drew the slide shown at, in device pixels per slide pixel, which
    /// [`Viewer::prepare_slide`] draws other slides at.
    pub(crate) shown_scale: Option<f64>,
    /// The slides [`Viewer::prepare_slide`] was asked for and are not drawn yet.
    pub(crate) preparing: BTreeSet<usize>,
    /// The slides the builds changed since a host last took them.
    pub(crate) changed: deck::Changed,
    /// Why the show is ending, when the ending was asked for.
    pub(crate) end_reason: Option<ShowEnd>,
    /// The requests of a host for thumbnails and their answers.
    pub(crate) thumbnails: thumbnails::Thumbnails,
    /// The slide and canvas selection the last `effectSelected` was decided for.
    pub(crate) effect_seen: Option<(usize, Vec<typecore_draw::NodeKey>)>,
    /// The shape the last `effectSelected` named; none after one that named none.
    pub(crate) effect_told: Option<String>,
}

impl SlidesFrame {
    /// Forgets which effect was told as selected: a new presentation starts a new telling.
    pub(crate) fn forget_effects(&mut self) {
        self.effect_seen = None;
        self.effect_told = None;
    }
}

impl Frame {
    /// Notes whether the canvas is drawing `at` (the state's `drawing`), and tells `slideDrawn`
    /// once for each time it was drawn whole: `ok` is false for a slide that failed to draw,
    /// which is no longer drawing and was not drawn.
    pub(crate) fn note_drawing(&mut self, at: DrawnAt, drawing: bool, ok: bool, fonts: bool) {
        self.drawing = drawing;
        self.fonts_waiting = fonts;
        if drawing {
            self.drawn = None;
        } else if ok && self.drawn != Some(at) {
            self.drawn = Some(at);
            if self.on {
                self.push(FrameEvent::SlideDrawn(at));
            }
        }
    }

    pub(crate) fn push(&mut self, event: FrameEvent) {
        if self.events.len() >= MAX_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}

/// What a frameless viewer does with a command of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    /// The command runs, as the viewer's own screens run it.
    Runs,
    /// The command acts on the frame the viewer does not draw (a menu, a pane, a bar, the
    /// presenter view); the host draws its own from the data it reads. Never runs; the reason
    /// says why.
    Frame(&'static str),
    /// What the command does is the host's decision (windows, pages, files, the calls of their
    /// own); the host does it itself. Never runs; the reason says where it goes.
    Host(&'static str),
}

/// What a frameless viewer does with `command`. Every command is classified here without a
/// wildcard, so a command added to the table has to be classified for this to compile.
#[must_use]
pub fn disposition(command: Command) -> Disposition {
    use Disposition::{Frame, Host, Runs};
    match command {
        // The viewer gives these shared commands no row: no input, menu or call issues them.
        Command::Core(
            CoreCommand::Undo
            | CoreCommand::Redo
            | CoreCommand::Cut
            | CoreCommand::Paste
            | CoreCommand::CommandSearch
            | CoreCommand::New
            | CoreCommand::Save
            | CoreCommand::SaveAs,
        ) => Host("the viewer has no such command"),
        Command::Core(CoreCommand::OpenRecent) => Host("the recent list is the host's"),
        Command::Product(ViewerCommand::OpenInNewWindow)
        | Command::Core(CoreCommand::NewWindow)
        | Command::Core(CoreCommand::NextWindow) => {
            Host("the embed has one canvas and no windows; the host makes another view")
        }
        Command::Core(CoreCommand::Close) => Host("the host destroys the view"),
        Command::Core(CoreCommand::ExportPdf) => Host("the PDF is the exportPdf call"),
        Command::Core(CoreCommand::Print) => Host("the host prints the PDF of the exportPdf call"),
        Command::Product(ViewerCommand::ExportPptx) => Host("the PPTX is the exportPptx call"),
        Command::Core(CoreCommand::Find) => {
            Host("the find box is the host's; the find is the find call")
        }
        Command::Core(CoreCommand::Options)
        | Command::Core(CoreCommand::About)
        | Command::Product(ViewerCommand::Shortcuts) => {
            Host("a page of the app; the host draws its own settings, about and shortcuts")
        }
        Command::Product(ViewerCommand::Notes) => {
            Frame("the notes pane; the host draws the notes it reads")
        }
        Command::Product(ViewerCommand::Comments) => Frame("the comments pane"),
        Command::Product(ViewerCommand::Presenter)
        | Command::Product(ViewerCommand::HidePresenter)
        | Command::Product(ViewerCommand::ShowPresenter)
        | Command::Product(ViewerCommand::SwapDisplays)
        | Command::Product(ViewerCommand::UseSlideShow)
        | Command::Product(ViewerCommand::PauseTimer)
        | Command::Product(ViewerCommand::ResumeTimer)
        | Command::Product(ViewerCommand::RestartTimer)
        | Command::Product(ViewerCommand::NotesLarger)
        | Command::Product(ViewerCommand::NotesSmaller) => {
            Frame("the presenter view is notes, a timer and a preview beside the slide")
        }
        Command::Product(ViewerCommand::MoreOptions) => Frame("the show's more-options menu"),
        Command::Product(ViewerCommand::SlideList) => Frame("the slide list drawer"),
        Command::Product(ViewerCommand::InkBar)
        | Command::Product(ViewerCommand::ViewBar)
        | Command::Product(ViewerCommand::ToolsBar) => Frame("a bar of the frame"),
        Command::Core(CoreCommand::Open)
        | Command::Core(CoreCommand::NextResult)
        | Command::Core(CoreCommand::PreviousResult)
        | Command::Product(ViewerCommand::Normal)
        | Command::Product(ViewerCommand::Sorter)
        | Command::Product(ViewerCommand::AllSlides)
        | Command::Product(ViewerCommand::Reading)
        | Command::Core(CoreCommand::ZoomIn)
        | Command::Core(CoreCommand::ZoomOut)
        | Command::Core(CoreCommand::ZoomFit)
        | Command::Product(ViewerCommand::NextSlide)
        | Command::Product(ViewerCommand::PreviousSlide)
        | Command::Product(ViewerCommand::FirstSlide)
        | Command::Product(ViewerCommand::LastSlide)
        | Command::Product(ViewerCommand::FromStart)
        | Command::Product(ViewerCommand::FromCurrent)
        | Command::Product(ViewerCommand::Next)
        | Command::Product(ViewerCommand::Previous)
        | Command::Product(ViewerCommand::PlayTrigger)
        | Command::Product(ViewerCommand::MediaPlayPause)
        | Command::Product(ViewerCommand::MediaStop)
        | Command::Product(ViewerCommand::MediaSeekForward)
        | Command::Product(ViewerCommand::MediaSeekBack)
        | Command::Product(ViewerCommand::MediaNextBookmark)
        | Command::Product(ViewerCommand::MediaPreviousBookmark)
        | Command::Product(ViewerCommand::MediaVolumeUp)
        | Command::Product(ViewerCommand::MediaVolumeDown)
        | Command::Product(ViewerCommand::MediaMute)
        | Command::Product(ViewerCommand::GoToNumber)
        | Command::Product(ViewerCommand::BlackScreen)
        | Command::Product(ViewerCommand::WhiteScreen)
        | Command::Product(ViewerCommand::Pen)
        | Command::Product(ViewerCommand::PenOff)
        | Command::Product(ViewerCommand::Highlighter)
        | Command::Product(ViewerCommand::Eraser)
        | Command::Product(ViewerCommand::ClearInk)
        | Command::Product(ViewerCommand::Laser)
        | Command::Product(ViewerCommand::SlideZoom)
        | Command::Product(ViewerCommand::EndShow)
        | Command::Core(CoreCommand::Copy)
        | Command::Product(ViewerCommand::CopyText)
        | Command::Product(ViewerCommand::CopyLocation)
        | Command::Product(ViewerCommand::CopySlideLocation)
        | Command::Product(ViewerCommand::PasteLocation)
        | Command::Product(ViewerCommand::HideSlide)
        | Command::Product(ViewerCommand::UnhideSlide)
        | Command::Product(ViewerCommand::ShowHidden)
        | Command::Product(ViewerCommand::InkSelect)
        | Command::Product(ViewerCommand::PartEraser)
        | Command::Product(ViewerCommand::SegmentEraser)
        | Command::Product(ViewerCommand::Draw)
        | Command::Product(ViewerCommand::StraightLine)
        | Command::Product(ViewerCommand::DeleteInk)
        | Command::Product(ViewerCommand::UndoInk)
        | Command::Product(ViewerCommand::RedoInk)
        | Command::Product(ViewerCommand::ShapeRecognition)
        | Command::Product(ViewerCommand::CopyInk)
        | Command::Product(ViewerCommand::PasteInk)
        | Command::Product(ViewerCommand::Pencil)
        | Command::Product(ViewerCommand::Ruler)
        | Command::Product(ViewerCommand::RulerTurnLeft)
        | Command::Product(ViewerCommand::RulerTurnRight)
        | Command::Product(ViewerCommand::InkReplay)
        | Command::Product(ViewerCommand::Animations) => Runs,
    }
}

/// Whether a frameless viewer never runs `command` ([`disposition`] is not
/// [`Disposition::Runs`]).
#[must_use]
pub fn is_frame_command(command: Command) -> bool {
    disposition(command) != Disposition::Runs
}

/// Whether `command` turns an ink tool on, which takes the ink options of a call.
fn is_ink_tool(command: Command) -> bool {
    matches!(
        command,
        Command::Product(ViewerCommand::Pen)
            | Command::Product(ViewerCommand::Highlighter)
            | Command::Product(ViewerCommand::Pencil)
            | Command::Product(ViewerCommand::Eraser)
            | Command::Product(ViewerCommand::PartEraser)
            | Command::Product(ViewerCommand::SegmentEraser)
            | Command::Product(ViewerCommand::InkSelect)
            | Command::Product(ViewerCommand::Draw)
    )
}

/// The DOM `KeyboardEvent.key` name of an egui key.
fn dom_key(key: egui::Key) -> String {
    use egui::Key;
    match key {
        Key::ArrowDown => "ArrowDown".into(),
        Key::ArrowUp => "ArrowUp".into(),
        Key::ArrowLeft => "ArrowLeft".into(),
        Key::ArrowRight => "ArrowRight".into(),
        Key::PageDown => "PageDown".into(),
        Key::PageUp => "PageUp".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::Enter => "Enter".into(),
        Key::Escape => "Escape".into(),
        Key::Space => " ".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Delete".into(),
        Key::Plus => "+".into(),
        Key::Minus => "-".into(),
        Key::Comma => ",".into(),
        Key::Slash => "/".into(),
        Key::Backtick => "`".into(),
        other => other.name().to_lowercase(),
    }
}

fn group_name(group: Group) -> &'static str {
    match group {
        Group::Presentation => "presentation",
        Group::Show => "show",
        Group::View => "view",
    }
}

impl Viewer {
    /// Makes the viewer frameless, or draws its frame again. A frameless viewer answers
    /// 「열기」 as an [`FrameEvent::OpenRequest`] and keeps no page open.
    pub fn set_frameless(&mut self, on: bool) {
        self.slides.frameless.on = on;
        if on {
            self.answer_open();
            *self.app.page_mut() = None;
            if self.slides.view == View::Presenter {
                self.set_view(View::Normal);
            }
        }
    }

    /// Runs the command whose identifier in the command table is `id`, or answers the question
    /// a prompt asks (`answer-password`, `answer-integrity`, `answer-repair`, `answer-keep-ink`,
    /// `answer-fonts`, `cancel`).
    ///
    /// # Errors
    ///
    /// [`CallError`] when no command has the identifier, the command is not enabled, a value it
    /// takes is missing, or a reply meets no question.
    pub fn run_by_id(&mut self, ctx: &Context, id: &str, args: &CallArgs) -> Result<(), CallError> {
        if let Some(reply) = prompts::parse(id, args) {
            let (kind, reply) = reply?;
            return self.reply_to_prompt(ctx, kind, reply);
        }
        let command =
            Command::from_id(id).ok_or_else(|| CallError::UnknownCommand(id.to_owned()))?;
        // The normal view's ink tools are enabled while its ink tools bar is open, which a
        // frameless viewer never draws: a call for a tool opens it, as 「그리기」 does.
        if is_ink_tool(command)
            && command != Command::Product(ViewerCommand::Draw)
            && self.slides.view == View::Normal
            && !self.enabled(command)
            && self.enabled(Command::Product(ViewerCommand::Draw))
        {
            self.run(ctx, Command::Product(ViewerCommand::Draw));
        }
        if !self.enabled(command) {
            return Err(CallError::Disabled(id.to_owned()));
        }
        match command {
            Command::Product(ViewerCommand::GoToNumber) => {
                let number = args.index(id, "slide")?;
                let Some(tools) = self.show_ink_mut() else {
                    return Err(CallError::Disabled(id.to_owned()));
                };
                for digit in number.to_string().bytes() {
                    tools.digits.push(digit - b'0');
                }
            }
            Command::Product(ViewerCommand::PasteLocation) => {
                self.app.paste_text(args.text(id, "text")?.to_owned());
            }
            _ => {}
        }
        // The options of an ink tool are validated before it runs and given to it after, since
        // turning a tool on starts it with the colour and width the settings keep.
        let options = match is_ink_tool(command) {
            true => ink::InkOptions::of(id, args)?,
            false => ink::InkOptions::default(),
        };
        self.slides.frameless.api = true;
        let ran = self.run(ctx, command);
        self.slides.frameless.api = false;
        if !ran {
            return Err(CallError::Declined(id.to_owned()));
        }
        if !options.is_empty() {
            self.apply_ink_options(&options);
        }
        Ok(())
    }

    /// Ends the show because the browser left full screen.
    pub fn end_show_for_fullscreen(&mut self) {
        self.slides.frame.end_reason = Some(ShowEnd::Fullscreen);
        self.end_show();
    }

    /// What a presenter's pane reads of the show now: where it stands, what the next press
    /// shows, the notes and the clocks. `None` with no show. The next slide is drawn ahead
    /// of the press that shows it, which is work of one slide, not of the deck.
    pub fn presenter_data(&mut self) -> Option<PresenterData> {
        let position = self.show_position()?.clone();
        let (slide, step) = match position {
            typeslides_playback::Position::Step { slide, step, .. } => (Some(slide), step),
            typeslides_playback::Position::Transition { slide, .. } => (Some(slide), 0),
            typeslides_playback::Position::End => (None, 0),
        };
        let next = self.show_preview().map(|(slide, step, _)| (slide, step));
        let notes = self
            .notes()
            .map(|text| text.lines().map(str::to_owned).collect())
            .unwrap_or_default();
        let show = self.slides.deck_view.show.as_ref()?;
        Some(PresenterData {
            slide,
            step,
            steps: self.slides.frameless.steps,
            next,
            notes,
            elapsed_ms: show.show_ms(),
            slide_ms: show.slide_ms(),
        })
    }

    /// The commands a host can run with their state now, in the table's order.
    #[must_use]
    pub fn command_infos(&self) -> Vec<CommandInfo> {
        commands()
            .filter(|spec| !is_frame_command(spec.command))
            .map(|spec| CommandInfo {
                id: spec.id,
                group: group_name(spec.product.group),
                enabled: self.enabled(spec.command),
                keys: spec
                    .inputs
                    .iter()
                    .filter_map(|input| match input {
                        Input::Chord(chord) => Some(chord_notation(chord)),
                        _ => None,
                    })
                    .collect(),
            })
            .collect()
    }

    /// Whether the PDF of the presentation can be made now. When the presentation needs font
    /// groups that were not fetched, the viewer asks first (a `fonts` prompt) and this answers
    /// `false`; once the question is answered [`App::take_pdf_ready`] says the host may go on.
    pub fn begin_pdf(&mut self) -> bool {
        !self.ask_fonts_before(Command::Core(CoreCommand::ExportPdf))
    }

    /// How many steps the slide the show stands on has; 0 with no show or on its end screen.
    fn show_steps(&mut self) -> usize {
        let (Some(session), Some(show)) = (&self.app.shown(), &mut self.slides.deck_view.show)
        else {
            return 0;
        };
        let Some(built) = session.built() else {
            return 0;
        };
        show.steps(&built.deck).unwrap_or(0)
    }

    /// Draws the slide area alone, in the view the viewer is in, and collects the frame's
    /// events. What [`Viewer::show`] does in a frameless viewer.
    pub(crate) fn show_frameless(&mut self, ui: &mut Ui) {
        self.begin_frame(ui);
        match self.slides.view {
            View::Normal => self.frameless_normal(ui),
            View::Sorter => self.frameless_sorter(ui),
            View::Reading | View::Show | View::Presenter => self.show_view(ui),
        }
        self.draw_ahead(ui.ctx());
        self.collect_events();
    }

    /// Turns what the frame found into events: the refusal of an open, the question a dialog
    /// asks, a request to open, a presentation opened, and the values that changed.
    fn collect_events(&mut self) {
        match self.app.refusal().clone() {
            // A wrong password asks again, as the bar's 「암호 다시 입력…」 does.
            Some(OpenRefusal::WrongPassword { .. }) => self.ask_password_again(),
            Some(refusal) => {
                *self.app.refusal_mut() = None;
                self.slides
                    .frameless
                    .push(FrameEvent::Refused(refusal_of(&refusal)));
            }
            None => {}
        }
        let asking = self.open_prompt();
        let announced = asking.as_ref().map(|p| (p.kind, p.attempt.unwrap_or(0)));
        if announced != self.slides.frameless.announced {
            self.slides.frameless.announced = announced;
            if let Some(prompt) = asking {
                self.slides.frameless.push(FrameEvent::Prompt(prompt));
            }
        }
        if self.take_open().is_some() {
            self.slides.frameless.push(FrameEvent::OpenRequest);
        }
        let changes = self.take_deck_changes();
        if !changes.is_empty() {
            self.slides.frameless.push(FrameEvent::Deck(changes));
        }
        if self.slides.frameless.opened != self.slides.frameless.opened_announced {
            self.slides.frameless.opened_announced = self.slides.frameless.opened;
            let slides = self.slide_count();
            self.slides.frameless.push(FrameEvent::Opened { slides });
        }
        if std::mem::take(&mut self.slides.frameless.completed) {
            let slides = self.slide_count();
            self.slides.frameless.push(FrameEvent::DeckReady { slides });
        }
        self.slides.frameless.steps = self.show_steps();
        self.note_effect_selection();
        let at = match self.show_position() {
            Some(typeslides_playback::Position::Step { slide, step, .. }) => Some((*slide, *step)),
            Some(typeslides_playback::Position::Transition { slide, .. }) => Some((*slide, 0)),
            _ => None,
        };
        if at != self.slides.frameless.shown {
            self.slides.frameless.shown = at;
            if let Some((slide, step)) = at {
                self.slides.frameless.push(FrameEvent::Show { slide, step });
            }
        }
        let state = self.frame_state();
        let changed = match &self.slides.frameless.last {
            Some(last) => state.changed(last),
            None => FrameState::FIELDS.to_vec(),
        };
        if !changed.is_empty() {
            self.slides.frameless.last = Some(state.clone());
            self.slides.frameless.push(FrameEvent::State {
                changed,
                state: Box::new(state),
            });
        }
    }
}

impl Viewer {
    /// Lets a frameless viewer open the web addresses links name, as the framed viewer does
    /// (`links: "open"`), or leaves them to the host, which is told by a `link` event either way
    /// (`links: "host"`, the default).
    pub fn set_links_open(&mut self, open: bool) {
        self.slides.frameless.links_open = open;
    }

    /// Whether the viewer is frameless.
    #[must_use]
    pub fn is_frameless(&self) -> bool {
        self.slides.frameless.on
    }

    /// Whether the pointer stays visible over a show while it rests (it hides after the time
    /// the viewer's show hides its bars in, by default).
    pub fn set_pointer_kept(&mut self, kept: bool) {
        self.slides.frameless.keep_pointer = kept;
    }

    /// Tells the host that the browser went into or left full screen, or refused to.
    pub fn report_fullscreen(&mut self, on: bool, refused: bool) {
        self.slides
            .frameless
            .push(FrameEvent::Fullscreen { on, refused });
    }

    /// Tells the host something happened to the media player `id` (`media/<slide>/<shape id>`,
    /// as in the state's media): `phase` is `"blocked"`, `"unplayable"` or `"error"`.
    pub fn report_media(&mut self, phase: &'static str, id: String) {
        self.slides
            .frameless
            .push(FrameEvent::Media(MediaEvent { phase, id }));
    }

    /// Whether the question before a PDF export was answered since the last call: the host that
    /// waited for it makes the PDF ([`Viewer::export_pdf`]) now.
    pub fn take_pdf_ready(&mut self) -> bool {
        std::mem::take(&mut self.slides.frameless.pdf_ready)
    }

    /// Takes the events of the frames since the last call, oldest first.
    pub fn take_events(&mut self) -> Vec<FrameEvent> {
        self.slides.frameless.events.drain(..).collect()
    }
}

impl Viewer {
    /// Tells a host when the canvas selection moves onto or off a shape with an effect. The
    /// effects are read again only when the slide or the selection is not the one last decided
    /// for, so a frame with the selection at rest compares two short lists.
    fn note_effect_selection(&mut self) {
        let seen = (
            self.slides.deck_view.slide,
            self.slides.deck_view.canvas.edit.selected.clone(),
        );
        if self.slides.frame.effect_seen.as_ref() == Some(&seen) {
            return;
        }
        self.slides.frame.effect_seen = Some(seen);
        let now = self.selected_effect();
        let shape = now.as_ref().map(|(_, shape)| shape.clone());
        if shape == self.slides.frame.effect_told {
            return;
        }
        self.slides.frame.effect_told = shape.clone();
        self.slides.frameless.push(FrameEvent::EffectSelected {
            slide: self.slides.deck_view.slide,
            index: now.map(|(index, _)| index),
            shape,
        });
    }
}

/// The refusal as a host reads it.
fn refusal_of(refusal: &OpenRefusal) -> Refused {
    let (code, name) = match refusal {
        OpenRefusal::Product(product) => product.code(),
        OpenRefusal::NotFound { name, .. } => ("not-found", Some(name.clone())),
        OpenRefusal::UnreadableFolder { name } => ("unreadable-folder", Some(name.clone())),
        OpenRefusal::WrongPassword { name } => ("wrong-password", Some(name.clone())),
    };
    Refused { code, name }
}

/// The chord as a host writes it: `Mod`, `Alt`, `Shift`, then the key.
fn chord_notation(chord: &Chord) -> String {
    let mut parts = Vec::new();
    if chord.command {
        parts.push("Mod".to_owned());
    }
    if chord.alt {
        parts.push("Alt".to_owned());
    }
    if chord.shift {
        parts.push("Shift".to_owned());
    }
    parts.push(dom_key(chord.key));
    parts.join("+")
}

/// Why [`Viewer::prepare_slide`] could not draw a slide ahead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrepareError {
    /// No presentation is built.
    NoDeck,
    /// The deck has no such slide.
    NoSlide(usize),
    /// No slide was drawn on the canvas yet, so the size it will show is not known.
    NotReady,
    /// The slide could not be drawn.
    Failed(String),
}

impl PrepareError {
    /// The name a host tests.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            PrepareError::NoDeck => "no-deck",
            PrepareError::NoSlide(_) => "no-slide",
            PrepareError::NotReady => "not-ready",
            PrepareError::Failed(_) => "cannot-draw",
        }
    }
}

impl Viewer {
    /// Draws the slide `index` ahead, at the size the canvas shows the slide now, so showing it
    /// takes its picture from the cache: asked while the rest of the presentation is built, it
    /// builds that slide first ([`Viewer::want_slide`]). Answers whether it is drawn; when it is
    /// not, ask again in a later frame. A slide asked for is drawn without waiting for the
    /// window to stand still.
    ///
    /// # Errors
    ///
    /// [`PrepareError`] names why it cannot be drawn.
    pub fn prepare_slide(&mut self, ctx: &Context, index: usize) -> Result<bool, PrepareError> {
        let count = self.deck_arc().ok_or(PrepareError::NoDeck)?.slides.len();
        if index >= count {
            return Err(PrepareError::NoSlide(index));
        }
        self.want_slide(index);
        let deck = self.deck_arc().ok_or(PrepareError::NoDeck)?;
        let scale = self
            .slides
            .frame
            .shown_scale
            .ok_or(PrepareError::NotReady)?;
        let ahead = self.slides.deck_view.canvas.cache_mut().picture_ahead(
            ctx,
            &deck,
            index,
            scale,
            Need::Ahead,
            true,
        );
        match ahead {
            Ahead::Drawn(_) => {
                self.slides.frame.preparing.remove(&index);
                Ok(true)
            }
            Ahead::Standing(_) | Ahead::Waiting => {
                self.slides.frame.preparing.insert(index);
                ask_next_frame(ctx);
                Ok(false)
            }
            Ahead::Failed(CanvasError::Render(RenderError::Waiting(_))) => {
                self.slides.frame.preparing.insert(index);
                Ok(false)
            }
            Ahead::Failed(e) => {
                self.slides.frame.preparing.remove(&index);
                Err(PrepareError::Failed(e.to_string()))
            }
        }
    }
}

impl Viewer {
    /// What the canvas drew whole last: the slide, or the slide and step of a show, until it
    /// draws again.
    #[must_use]
    pub fn drawn_at(&self) -> Option<DrawnAt> {
        self.slides.frameless.drawn
    }

    /// Whether the slide shown waits for fonts that are not here.
    #[must_use]
    pub fn fonts_waiting(&self) -> bool {
        self.slides.frameless.fonts_waiting
    }
}
