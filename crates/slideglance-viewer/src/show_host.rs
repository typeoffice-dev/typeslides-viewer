//! The viewer's side of the shared show (`slideglance_panels::show`, viewer.md 「쇼와 발표자
//! 보기」): the rows of its command table the show's buttons and menus draw, the show's settings
//! in and out of the viewer's, what it tells the show of the window, the records the show asks
//! of it while it draws, and the show's answers applied once each call returns.
//!
//! Live editing: a call builds the rows of a few dozen commands and copies the show's settings;
//! nothing of it reads the deck, so one edit costs the show what `DeckView::rebuilt` reads of the
//! changed slides.

use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Context, Event, Pos2, Rect, Ui, ViewportBuilder, ViewportId};
use slideglance_canvas::Skipped;
use slideglance_model::deck::Deck;
use slideglance_panels::DeckView;
use slideglance_panels::show::ink::kept::{kept_parts, rgb_of};
use slideglance_panels::show::strokes::ShowInk;
use slideglance_panels::show::{
    AUDIENCE, Bar, Caption, FramelessEvent, Gesture, KeptInk, LinkedMedia, MediaFile, MediaHost,
    MediaKey, MediaState, SavedInkEdit, Screens, ShowAnswer, ShowCx, ShowEndCause, ShowHost,
    ShowOptions, ShowParts, ShowPrefs, ShowRow, ShowRows, ShowSlot, ShowStart, ShowState,
    TitleBarSpec, View, eraser_reach, slide_has_ink,
};
use slideglance_playback::{CaptionTrack, MediaSource, Position, TriggerAt};
use typecore_canvas::AheadLimits;
use typecore_canvas::CanvasError;
use typecore_l10n::{Args, Key, Localizer, Message};
use typecore_look::Look;
use typecore_look::widgets::MessageKind;

use crate::commands::{Command, Notation, PRESENTER_TOP, Slot, gesture_command, shortcut_text};
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::font_fetch::FontDownloads;
use crate::frameless::{DrawnAt, FrameEvent, InkTarget, ShowClick, ShowEnd};
use crate::keys::{
    VIEWER_PRESENTER_TITLE, VIEWER_READING_TITLE, VIEWER_SLIDE_FAILED, VIEWER_SLIDE_PARTIAL,
    VIEWER_WINDOW_TITLE,
};
use crate::{Viewer, reason};
use slideglance_panels::SlidesShownOf;
use typecore_app::dispatch::DispatchCore;
use typecore_app::settings::SettingsCore;
use typecore_app::shell::ShellCore;
#[cfg(not(target_arch = "wasm32"))]
use typecore_apphost::recent::RecentKind;
use typecore_commands::CoreCommand;
use typecore_commands::Input;

/// The show's slots and the viewer's command in each.
const SLOTS: [(ShowSlot, Command); 47] = [
    (ShowSlot::Next, Command::Product(ViewerCommand::Next)),
    (
        ShowSlot::Previous,
        Command::Product(ViewerCommand::Previous),
    ),
    (ShowSlot::EndShow, Command::Product(ViewerCommand::EndShow)),
    (ShowSlot::Normal, Command::Product(ViewerCommand::Normal)),
    (
        ShowSlot::GoToNumber,
        Command::Product(ViewerCommand::GoToNumber),
    ),
    (ShowSlot::Pen, Command::Product(ViewerCommand::Pen)),
    (ShowSlot::Pencil, Command::Product(ViewerCommand::Pencil)),
    (ShowSlot::PenOff, Command::Product(ViewerCommand::PenOff)),
    (
        ShowSlot::Highlighter,
        Command::Product(ViewerCommand::Highlighter),
    ),
    (ShowSlot::Eraser, Command::Product(ViewerCommand::Eraser)),
    (
        ShowSlot::PartEraser,
        Command::Product(ViewerCommand::PartEraser),
    ),
    (
        ShowSlot::SegmentEraser,
        Command::Product(ViewerCommand::SegmentEraser),
    ),
    (
        ShowSlot::InkSelect,
        Command::Product(ViewerCommand::InkSelect),
    ),
    (
        ShowSlot::StraightLine,
        Command::Product(ViewerCommand::StraightLine),
    ),
    (ShowSlot::Ruler, Command::Product(ViewerCommand::Ruler)),
    (
        ShowSlot::ShapeRecognition,
        Command::Product(ViewerCommand::ShapeRecognition),
    ),
    (
        ShowSlot::ClearInk,
        Command::Product(ViewerCommand::ClearInk),
    ),
    (ShowSlot::Laser, Command::Product(ViewerCommand::Laser)),
    (
        ShowSlot::SlideZoom,
        Command::Product(ViewerCommand::SlideZoom),
    ),
    (
        ShowSlot::AllSlides,
        Command::Product(ViewerCommand::AllSlides),
    ),
    (
        ShowSlot::BlackScreen,
        Command::Product(ViewerCommand::BlackScreen),
    ),
    (
        ShowSlot::WhiteScreen,
        Command::Product(ViewerCommand::WhiteScreen),
    ),
    (
        ShowSlot::MoreOptions,
        Command::Product(ViewerCommand::MoreOptions),
    ),
    (
        ShowSlot::ToolsBar,
        Command::Product(ViewerCommand::ToolsBar),
    ),
    (ShowSlot::InkBar, Command::Product(ViewerCommand::InkBar)),
    (ShowSlot::ViewBar, Command::Product(ViewerCommand::ViewBar)),
    (
        ShowSlot::InkReplay,
        Command::Product(ViewerCommand::InkReplay),
    ),
    (ShowSlot::UndoInk, Command::Product(ViewerCommand::UndoInk)),
    (ShowSlot::RedoInk, Command::Product(ViewerCommand::RedoInk)),
    (
        ShowSlot::DeleteInk,
        Command::Product(ViewerCommand::DeleteInk),
    ),
    (ShowSlot::CopyInk, Command::Product(ViewerCommand::CopyInk)),
    (
        ShowSlot::PasteInk,
        Command::Product(ViewerCommand::PasteInk),
    ),
    (
        ShowSlot::HidePresenter,
        Command::Product(ViewerCommand::HidePresenter),
    ),
    (
        ShowSlot::ShowPresenter,
        Command::Product(ViewerCommand::ShowPresenter),
    ),
    (
        ShowSlot::SwapDisplays,
        Command::Product(ViewerCommand::SwapDisplays),
    ),
    (
        ShowSlot::UseSlideShow,
        Command::Product(ViewerCommand::UseSlideShow),
    ),
    (
        ShowSlot::PauseTimer,
        Command::Product(ViewerCommand::PauseTimer),
    ),
    (
        ShowSlot::ResumeTimer,
        Command::Product(ViewerCommand::ResumeTimer),
    ),
    (
        ShowSlot::RestartTimer,
        Command::Product(ViewerCommand::RestartTimer),
    ),
    (
        ShowSlot::NotesLarger,
        Command::Product(ViewerCommand::NotesLarger),
    ),
    (
        ShowSlot::NotesSmaller,
        Command::Product(ViewerCommand::NotesSmaller),
    ),
    (
        ShowSlot::PreviousSlide,
        Command::Product(ViewerCommand::PreviousSlide),
    ),
    (
        ShowSlot::NextSlide,
        Command::Product(ViewerCommand::NextSlide),
    ),
    (ShowSlot::ZoomIn, Command::Core(CoreCommand::ZoomIn)),
    (ShowSlot::ZoomOut, Command::Core(CoreCommand::ZoomOut)),
    (ShowSlot::ZoomFit, Command::Core(CoreCommand::ZoomFit)),
    (
        ShowSlot::FromCurrent,
        Command::Product(ViewerCommand::FromCurrent),
    ),
];

/// The gestures the show reads, in the order the gesture table is asked.
const GESTURES: [Gesture; 8] = [
    Gesture::SwipeLeft,
    Gesture::SwipeRight,
    Gesture::SwipeUp,
    Gesture::SwipeDown,
    Gesture::DoublePress,
    Gesture::Pinch,
    Gesture::Spread,
    Gesture::LongPress,
];

/// The show's slot of the viewer's `command`, when the show places it.
pub(crate) fn slot_of(command: Command) -> Option<ShowSlot> {
    SLOTS.iter().find(|(_, c)| *c == command).map(|(s, _)| *s)
}

/// The viewer's command in the show's slot `slot`.
pub(crate) fn command_of(slot: ShowSlot) -> Option<Command> {
    SLOTS.iter().find(|(s, _)| *s == slot).map(|(_, c)| *c)
}

/// The viewer's command of a media key.
pub(crate) fn media_key(command: Command) -> Option<MediaKey> {
    Some(match command {
        Command::Product(ViewerCommand::MediaPlayPause) => MediaKey::PlayPause,
        Command::Product(ViewerCommand::MediaStop) => MediaKey::Stop,
        Command::Product(ViewerCommand::MediaSeekForward) => MediaKey::SeekForward,
        Command::Product(ViewerCommand::MediaSeekBack) => MediaKey::SeekBack,
        Command::Product(ViewerCommand::MediaNextBookmark) => MediaKey::NextBookmark,
        Command::Product(ViewerCommand::MediaPreviousBookmark) => MediaKey::PreviousBookmark,
        Command::Product(ViewerCommand::MediaVolumeUp) => MediaKey::VolumeUp,
        Command::Product(ViewerCommand::MediaVolumeDown) => MediaKey::VolumeDown,
        Command::Product(ViewerCommand::MediaMute) => MediaKey::Mute,
        _ => return None,
    })
}

/// What the status line says when the slide `index` could not be drawn.
pub(crate) fn slide_failed(index: usize, error: &CanvasError) -> Message {
    Message::new(
        VIEWER_SLIDE_FAILED,
        Args::new()
            .number("number", index as f64 + 1.0)
            .message("reason", reason::canvas_error(error)),
    )
}

/// The most slide and cause pairs the record of slides drawn without an element keeps.
pub(crate) const SKIPPED_KEPT: usize = 256;

/// The viewer's records the show writes while it draws, borrowed beside the show's state.
pub(crate) struct ShowRecords<'a> {
    pub(crate) look: &'a Look,
    pub(crate) l10n: &'a Localizer,
    pub(crate) font_downloads: &'a FontDownloads,
    pub(crate) fonts_problem: Option<&'a Message>,
    pub(crate) slide_problem: &'a mut Option<(usize, Message)>,
    pub(crate) skipped_seen: &'a mut BTreeSet<(String, String)>,
    pub(crate) skipped_bar: &'a mut Option<(MessageKind, Message)>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) opened: Option<(PathBuf, RecentKind)>,
}

impl ShowRecords<'_> {
    /// Notes that the slide `index` was drawn, or why not, for the status line.
    pub(crate) fn note_drew(&mut self, index: usize, error: Option<&CanvasError>) {
        match error {
            Some(e) => *self.slide_problem = Some((index, slide_failed(index, e))),
            None => {
                if self
                    .slide_problem
                    .as_ref()
                    .is_some_and(|(i, _)| *i == index)
                {
                    *self.slide_problem = None;
                }
            }
        }
    }

    /// Notes that the slide `index` (key `key`) was drawn without the elements `skipped` names:
    /// each slide and cause is recorded once, in the log and in [`Viewer::skipped_causes`], and
    /// told once by an information bar the window shows when the show has ended (viewer.md
    /// 「그리지 못한 슬라이드」), however many frames repeat it.
    pub(crate) fn note_drew_without(&mut self, index: usize, slide: &str, skipped: &[Skipped]) {
        for one in skipped {
            let cause = one.error.to_string();
            if self.skipped_seen.len() < SKIPPED_KEPT
                && self.skipped_seen.insert((slide.to_owned(), cause.clone()))
            {
                *self.skipped_bar = Some((
                    MessageKind::Info,
                    Message::new(
                        VIEWER_SLIDE_PARTIAL,
                        Args::new().number("number", index as f64 + 1.0),
                    ),
                ));
                #[cfg(not(target_arch = "wasm32"))]
                log::warn!("slide {slide}: an element is left out of the show: {cause}");
                #[cfg(target_arch = "wasm32")]
                web_sys::console::warn_1(
                    &format!("slide {slide}: an element is left out of the show: {cause}").into(),
                );
            }
        }
        if !skipped.is_empty() {
            *self.slide_problem = Some((
                index,
                Message::new(
                    VIEWER_SLIDE_PARTIAL,
                    Args::new().number("number", index as f64 + 1.0),
                ),
            ));
        }
    }
}

impl ShowHost for ShowRecords<'_> {
    fn drew(&mut self, slide: usize, error: Option<&CanvasError>) {
        self.note_drew(slide, error);
    }

    fn drew_without(&mut self, slide: usize, key: &str, skipped: &[Skipped]) {
        self.note_drew_without(slide, key, skipped);
    }

    fn asks_for_fonts(&self, error: Option<&CanvasError>) -> bool {
        typecore_app::fonts_ui::asks_for_fonts(self.font_downloads, error)
    }

    fn waiting_card(&mut self, ui: &mut Ui, rect: Rect, slide: usize, groups: &[String]) {
        let _ = typecore_app::fonts_ui::waiting_card(
            ui,
            (self.look, self.l10n, &crate::SLIDES_TEXTS),
            (self.font_downloads, self.fonts_problem),
            (rect, slide, groups),
            false,
        );
    }

    fn failed_reason(&self, error: &CanvasError) -> Message {
        reason::canvas_error(error)
    }

    fn media_file(&self, deck: &Deck, source: &MediaSource) -> Result<MediaFile, Message> {
        crate::media::media_file(
            deck,
            source,
            #[cfg(not(target_arch = "wasm32"))]
            self.opened.as_ref().map(|(p, k)| (p.as_path(), *k)),
        )
        .map_err(|why| crate::media::unplayable_message(&why))
    }

    fn captions(&self, deck: &Deck, tracks: &[CaptionTrack]) -> Vec<Caption> {
        crate::media::captions(
            deck,
            tracks,
            #[cfg(not(target_arch = "wasm32"))]
            self.opened.as_ref().map(|(p, k)| (p.as_path(), *k)),
        )
    }
}

impl Viewer {
    /// The viewer's records the show writes while it draws.
    pub(crate) fn records(&mut self) -> ShowRecords<'_> {
        #[cfg(not(target_arch = "wasm32"))]
        let opened = self.opened().map(|(p, k)| (p.to_path_buf(), k));
        ShowRecords {
            look: self.app.look(),
            l10n: self.app.l10n(),
            font_downloads: self.app.font_downloads(),
            fonts_problem: self.app.fonts_problem(),
            slide_problem: &mut self.slides.slide_problem,
            skipped_seen: &mut self.slides.skipped_seen,
            skipped_bar: &mut self.slides.skipped_bar,
            #[cfg(not(target_arch = "wasm32"))]
            opened,
        }
    }

    /// The show's settings as the viewer's settings hold them.
    pub(crate) fn show_prefs(&self) -> ShowPrefs {
        let s = &self.slides.settings;
        ShowPrefs {
            show_hidden: s.show_hidden,
            show_display: s.show_display.clone(),
            presenter_view: s.presenter_view,
            end_black: s.end_black,
            show_tools: s.show_tools,
            laser_colour: s.laser_colour,
            pen_colour: s.pen_colour,
            highlighter_colour: s.highlighter_colour,
            pen_width: s.pen_width,
            eraser_size: s.eraser_size,
            show_bars: s.show_bars,
            draw_bars: s.draw_bars,
            touch_draw: s.touch_draw,
            timer_starts: s.timer_starts,
            announce: s.announce,
        }
    }

    /// Keeps what the show changed of its settings in the viewer's.
    fn keep_show_prefs(&mut self, prefs: ShowPrefs) {
        if prefs == self.show_prefs() {
            return;
        }
        self.change_settings(|s| {
            s.show_hidden = prefs.show_hidden;
            s.show_display = prefs.show_display;
            s.presenter_view = prefs.presenter_view;
            s.end_black = prefs.end_black;
            s.show_tools = prefs.show_tools;
            s.laser_colour = prefs.laser_colour;
            s.pen_colour = prefs.pen_colour;
            s.highlighter_colour = prefs.highlighter_colour;
            s.pen_width = prefs.pen_width;
            s.eraser_size = prefs.eraser_size;
            s.show_bars = prefs.show_bars;
            s.draw_bars = prefs.draw_bars;
            s.touch_draw = prefs.touch_draw;
            s.timer_starts = prefs.timer_starts;
            s.announce = prefs.announce;
        });
    }

    /// What the viewer tells the show of the window and the device.
    fn show_options(&self) -> ShowOptions {
        let title_bar = self.app.title_bar().map(|window_buttons| {
            let name = self.title_name();
            let titled = |key| match &name {
                Some(name) => self
                    .app
                    .l10n()
                    .text_with(key, &Args::new().text("name", name)),
                None => self.app.l10n().text(VIEWER_WINDOW_TITLE),
            };
            TitleBarSpec {
                window_buttons,
                reading: titled(VIEWER_READING_TITLE),
                presenter: titled(VIEWER_PRESENTER_TITLE),
            }
        });
        ShowOptions {
            touch: self.app.window_form().touch_input(),
            reduced_motion: self.reduced_motion(),
            frameless: self.slides.frameless.on,
            keep_pointer: self.slides.frameless.keep_pointer,
            keeps_ink: self.slides.ink_target == InkTarget::Deck,
            ahead: self.slides.ahead,
            title_bar,
            window: self.slides.screen,
            menu: self.menu_kind(),
        }
    }

    /// The rows of the viewer's command table the show draws in its slots, in the notation of
    /// the platform `ctx` runs on.
    fn show_command_rows(&self, ctx: &Context) -> ShowRows<Command> {
        let notation = Notation::of(ctx);
        let row = |command: Command, label: Option<Key>| -> Option<ShowRow<Command>> {
            let spec = command.spec();
            if !spec.on_this_platform() {
                return None;
            }
            Some(ShowRow {
                id: command,
                label: self.app.l10n().text(label.unwrap_or(spec.label)),
                icon: command.icon(),
                keys: shortcut_text(self.app.l10n(), command, notation),
                enabled: self.enabled(command),
                checked: self.checked(command),
            })
        };
        let mut rows = ShowRows::default();
        for (slot, command) in SLOTS {
            if let Some(r) = row(command, None) {
                rows.set(slot, r);
            }
        }
        rows.presenter_top = PRESENTER_TOP
            .iter()
            .filter_map(|slot| match *slot {
                Slot::Command(command, label) => row(command, label),
                _ => None,
            })
            .collect();
        rows.press = self.for_input(Input::Click);
        rows.shape_press = self.shape_press_runs();
        rows.gestures = GESTURES
            .iter()
            .filter_map(|g| {
                gesture_command(self.slides.view, *g)
                    .filter(|c| self.enabled(*c))
                    .map(|c| (*g, c))
            })
            .collect();
        rows
    }

    /// Runs `f` on the shared show with the viewer's state, its settings and its records, the
    /// rows of its command table for a call that draws in `ctx`, and applies what the show
    /// answered.
    pub(crate) fn with_show<T>(
        &mut self,
        ctx: Option<&Context>,
        f: impl FnOnce(&mut ShowCx<'_, Command>) -> T,
    ) -> T {
        let rows = match ctx {
            Some(ctx) => self.show_command_rows(ctx),
            None => ShowRows::default(),
        };
        // A linked show on top is the one played: its presentation, show and canvas stand in
        // for the presentation shown, whose ink and drawing tools it does not reach.
        let linked = !self.slides.linked.is_empty();
        let mut opts = self.show_options();
        opts.keeps_ink &= !linked;
        let mut prefs = self.show_prefs();
        let mut picks = std::mem::take(&mut self.slides.ink.picks);
        #[cfg(not(target_arch = "wasm32"))]
        let opened = self.presentation_on_screen();
        let media = self.slides.media_host.clone();
        // A linked show's players are told apart from those of the shows under it.
        let depth = self.slides.linked.depth();
        let linked_media = media
            .as_deref()
            .filter(|_| linked)
            .map(|host| LinkedMedia::new(host, depth));
        let (out, answers) = {
            let DeckView {
                show,
                canvas,
                slide,
                ..
            } = &mut self.slides.deck_view;
            let parts = match self.slides.linked.top_mut() {
                Some(top) => top.parts(),
                None => ShowParts {
                    shown: self.app.shown(),
                    view: &mut self.slides.view,
                    show,
                    canvas,
                    slide,
                },
            };
            let mut records = ShowRecords {
                look: self.app.look(),
                l10n: self.app.l10n(),
                font_downloads: self.app.font_downloads(),
                fonts_problem: self.app.fonts_problem(),
                slide_problem: &mut self.slides.slide_problem,
                skipped_seen: &mut self.slides.skipped_seen,
                skipped_bar: &mut self.slides.skipped_bar,
                #[cfg(not(target_arch = "wasm32"))]
                opened,
            };
            let mut cx = ShowCx {
                shown: parts.shown,
                view: parts.view,
                show: parts.show,
                canvas: parts.canvas,
                slide: parts.slide,
                look: self.app.look(),
                l10n: self.app.l10n(),
                form: self.app.window_form().form(),
                prefs: &mut prefs,
                opts: &opts,
                rows: &rows,
                normal: (!linked).then_some(&mut self.slides.drawing.ink),
                picks: &mut picks,
                saved: match linked {
                    true => None,
                    false => Some(&mut self.slides.ink),
                },
                pointer: &mut self.slides.pointer,
                pen_pressure: self.slides.pen_pressure,
                replay: &mut self.slides.replay,
                media: match &linked_media {
                    Some(host) => Some(host as &dyn MediaHost),
                    None => media.as_deref(),
                },
                host: &mut records,
                answers: Vec::new(),
            };
            let out = f(&mut cx);
            (out, cx.answers)
        };
        self.slides.ink.picks = picks;
        self.keep_show_prefs(prefs);
        self.apply_show_answers(ctx, answers, linked);
        out
    }

    /// Acts on what the show answered, in order; `linked` when the show was a linked one, whose
    /// end takes it off and plays the show under it again.
    fn apply_show_answers(
        &mut self,
        ctx: Option<&Context>,
        answers: Vec<ShowAnswer<Command>>,
        linked: bool,
    ) {
        for answer in answers {
            if linked && let ShowAnswer::Ended(_) = answer {
                self.linked_ended();
                if let Some(ctx) = ctx {
                    ctx.request_repaint();
                }
                continue;
            }
            match answer {
                ShowAnswer::Run(command) => {
                    if let Some(ctx) = ctx {
                        self.run(ctx, command);
                        ctx.request_repaint();
                    }
                }
                ShowAnswer::Link(link) => {
                    if let Some(ctx) = ctx {
                        self.follow_link(ctx, &link);
                    }
                }
                ShowAnswer::KeepInk => {
                    if self.slides.frameless.on
                        && self.slides.frame.end_reason.is_none()
                        && self.slides.frameless.api
                    {
                        self.slides.frame.end_reason = Some(ShowEnd::Api);
                    }
                    self.ask_keep_ink();
                }
                ShowAnswer::Ended(cause) => {
                    if self.slides.frameless.on {
                        let reason = match (cause, self.slides.frame.end_reason.take()) {
                            (_, Some(reason)) => reason,
                            (ShowEndCause::End, None) => ShowEnd::End,
                            (ShowEndCause::Ended, None) if self.slides.frameless.api => {
                                ShowEnd::Api
                            }
                            (ShowEndCause::Ended, None) => ShowEnd::Escape,
                        };
                        self.slides.frameless.push(FrameEvent::ShowEnded(reason));
                    }
                    self.forget_linked();
                    self.mark_hits();
                    self.remember_view();
                    if let Some(ctx) = ctx {
                        ctx.request_repaint();
                    }
                }
                ShowAnswer::SavedInk(edit) => self.saved_ink_edit(ctx, edit),
                ShowAnswer::Strokes { slide, key, before } => {
                    self.tell_strokes(slide, &key, before)
                }
                ShowAnswer::Notice(message) => self.notify(message),
                ShowAnswer::DrawOff => self.draw_off(),
                ShowAnswer::Frameless(event) => self.frameless_event(event),
            }
        }
    }

    /// The linked show on top ended: it is taken off, and the show under it plays again where
    /// it stood.
    fn linked_ended(&mut self) {
        if self.slides.linked_folder.holds() {
            self.linked_folder_ended();
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            self.linked_show_ended();
        }
    }

    /// Lets every linked show go: the show of the presentation shown ended, or another
    /// presentation is shown.
    pub(crate) fn forget_linked(&mut self) {
        self.forget_linked_folder();
        self.slides.linked.clear();
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.forget_linked_shows();
            self.slides.mount_table.forget();
        }
    }

    /// Whether the system's table of mounts was read during the show running.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn mount_table_read(&self) -> bool {
        self.slides.mount_table.read()
    }

    /// The show on screen: the linked show on top, or the presentation's own.
    pub(crate) fn show_on_screen(&self) -> Option<&ShowState> {
        match self.slides.linked.top() {
            Some(top) => top.show(),
            None => self.slides.deck_view.show.as_ref(),
        }
    }

    /// The show on screen, to change.
    pub(crate) fn show_on_screen_mut(&mut self) -> Option<&mut ShowState> {
        match self.slides.linked.top_mut() {
            Some(top) => top.show_mut(),
            None => self.slides.deck_view.show.as_mut(),
        }
    }

    /// The deck of the show on screen: the linked presentation on top, or the presentation
    /// shown.
    pub(crate) fn deck_on_screen(&self) -> Option<&Deck> {
        match self.slides.linked.top() {
            Some(top) => top.shown().built().map(|b| b.deck.as_ref()),
            None => self.deck(),
        }
    }

    /// The name of the linked presentation whose show is on top, while one is.
    #[must_use]
    pub fn linked_name(&self) -> Option<String> {
        self.slides.linked.top().map(|top| top.name().to_owned())
    }

    /// How many linked shows stand over the show of the presentation shown.
    #[must_use]
    pub fn linked_depth(&self) -> usize {
        self.slides.linked.depth()
    }

    /// The slide the linked show on top stands on, or comes into; `None` on its end screen or
    /// with no linked show.
    #[must_use]
    pub fn linked_showing(&self) -> Option<usize> {
        self.slides.linked.top()?.show()?.slide()
    }

    /// Writes an edit of the presentation's saved ink the show made.
    fn saved_ink_edit(&mut self, ctx: Option<&Context>, edit: SavedInkEdit) {
        let Some(deck) = self.deck_arc() else {
            return;
        };
        match edit {
            SavedInkEdit::EraseStrokes { slide, picks } => {
                self.erase_deck_strokes(&deck, slide, &picks);
            }
            SavedInkEdit::ErasePart { slide, path, reach } => {
                self.erase_deck_ink(&deck, slide, &path, reach);
            }
            SavedInkEdit::EraseSegments { slide, path, reach } => {
                self.erase_deck_segments(&deck, slide, &path, reach);
            }
            SavedInkEdit::Transform {
                slide_min,
                per,
                drag,
            } => {
                let to_screen = move |px: Pos2| slide_min + px.to_vec2() * per;
                let to_px = move |at: Pos2| ((at - slide_min) / per).to_pos2();
                let drag = &drag;
                self.transform_picked(move |px| to_px(drag.map(to_screen(px))));
            }
            SavedInkEdit::Copy => {
                if let Some(ctx) = ctx {
                    self.copy_picked_ink(ctx);
                }
            }
            SavedInkEdit::Paste => {
                self.paste_ink();
            }
            SavedInkEdit::Recolour(i) => {
                self.recolour_picked(i);
            }
            SavedInkEdit::Rewidth(width) => {
                self.rewidth_picked(width);
            }
        }
    }

    /// Tells a frameless viewer's host what the show did.
    fn frameless_event(&mut self, event: FramelessEvent) {
        match event {
            FramelessEvent::Idle(idle) => self.slides.frameless.idle = idle,
            FramelessEvent::Menu { x, y } => {
                self.slides.frameless.push(FrameEvent::ShowMenu { x, y })
            }
            FramelessEvent::Clicked { action, key } => {
                if self.slides.frameless.on {
                    self.slides
                        .frameless
                        .push(FrameEvent::ShowClicked(ShowClick { action, key }));
                }
            }
            FramelessEvent::Drawn {
                slide,
                step,
                drawing,
                ok,
                fonts,
            } => self.slides.frameless.note_drawing(
                DrawnAt {
                    show: true,
                    slide,
                    step,
                },
                drawing,
                ok,
                fonts,
            ),
        }
    }

    /// What a show starting reads of the device: the displays and the time of day.
    pub(crate) fn show_start(&self) -> ShowStart {
        ShowStart {
            displays: self.displays(),
            time_of_day: (self.slides.time_of_day)(),
        }
    }

    /// Shows the deck in `view`. A show starts on the slide shown, or on the first slide after
    /// it the show plays, and goes back to the view it started from when it ends.
    pub fn set_view(&mut self, view: View) {
        if view == self.slides.view {
            return;
        }
        let start = match view.is_show() {
            true => self.show_start(),
            false => ShowStart::default(),
        };
        self.with_show(None, |cx| cx.set_view(view, &start));
        if view != View::Normal {
            self.draw_off();
        }
        self.remember_view();
        self.mark_hits();
    }

    /// The view a slide show starts in: the presenter view on this display and the slide show
    /// on another when two or more are connected and 「발표자 보기 사용」 is on, else the slide
    /// show alone.
    pub(crate) fn start_show(&mut self) {
        // The list is read once for the whole start: the view and the screens come from it.
        let start = self.show_start();
        self.with_show(None, |cx| cx.start_show(&start));
        if self.slides.view != View::Normal {
            self.draw_off();
        }
        self.remember_view();
        self.mark_hits();
    }

    /// Ends the show and goes back to the view it started from, on the slide it showed last;
    /// a show that drew ink first asks whether to keep it (viewer.md 「잉크 저장」).
    pub fn end_show(&mut self) {
        self.with_show(None, |cx| cx.end_show());
    }

    /// Ends the show at once, its ink kept in the presentation (`keep`) or dropped: each slide's
    /// strokes one content part of that slide.
    pub(crate) fn finish_show(&mut self, keep: bool) {
        let kept = self.with_show(None, |cx| cx.finish_show(keep));
        self.keep_ink(kept);
    }

    /// Keeps the strokes `kept` a show drew in the presentation.
    fn keep_ink(&mut self, kept: KeptInk) {
        let Some(deck) = self.deck_arc() else {
            return;
        };
        let height = slideglance_panels::show::ink::geometry::slide_height_emu(&deck);
        for (key, strokes) in kept {
            let Some(slide) = deck.slides.iter().position(|s| s.key == key) else {
                continue;
            };
            // One edit per slide: its highlighter's part and its pen's.
            self.slides
                .ink
                .add_parts(slide, kept_parts(&strokes, height, rgb_of));
        }
    }

    /// The slide the show stands on, or comes into, `None` on its end screen; `None` with no
    /// show.
    #[must_use]
    pub fn showing(&self) -> Option<usize> {
        self.show_on_screen()?.slide()
    }

    /// Where the show stands in the deck's show plan.
    #[must_use]
    pub fn show_position(&self) -> Option<&Position> {
        Some(self.show_on_screen()?.position())
    }

    /// The trigger sequences played on the slide the show stands on, in the order they were
    /// started; `None` with no show.
    #[must_use]
    pub fn show_triggers(&self) -> Option<&[TriggerAt]> {
        Some(self.show_on_screen()?.played_triggers())
    }

    /// How many frames the show asked for because something moved or was due.
    #[must_use]
    pub fn show_frames_asked(&self) -> Option<u64> {
        Some(self.show_on_screen()?.frames_asked())
    }

    /// What the presenter view shows as coming next: the slide, the step and the time into it;
    /// `None` after the last slide, or with no show.
    pub fn show_preview(&mut self) -> Option<(usize, usize, u32)> {
        self.with_show(None, |cx| cx.show_preview())
    }

    /// Whether the transition the show stands in waits for its slides to be drawn.
    #[must_use]
    pub fn show_waits(&self) -> Option<bool> {
        Some(self.show_on_screen()?.waits())
    }

    /// How many slides' timelines the show holds.
    #[must_use]
    pub fn show_timelines(&self) -> Option<usize> {
        Some(self.show_on_screen()?.timelines())
    }

    /// How long the show has run, in seconds, as of its last frame.
    #[must_use]
    pub fn elapsed(&self) -> Option<f64> {
        self.show_on_screen().map(|s| s.elapsed())
    }

    /// The notes of the slide shown, as the presenter view sets them.
    #[must_use]
    pub fn notes(&self) -> Option<String> {
        let deck = self.deck()?;
        let notes = deck
            .slides
            .get(self.slides.deck_view.slide)?
            .notes
            .as_ref()?;
        slideglance_render::notes_text(&notes.notes)
    }

    /// The next step of the show, or the step back.
    pub fn advance(&mut self, forward: bool) {
        self.with_show(None, |cx| cx.advance(forward));
    }

    /// Sets how much a still frame of the show draws ahead: a host whose frames share one thread
    /// with the drawing keeps it to rasters it can make within a frame.
    pub fn set_ahead(&mut self, ahead: AheadLimits) {
        self.slides.ahead = ahead;
    }

    /// The displays the show stands on, when it stands on two.
    #[must_use]
    pub fn show_screens(&self) -> Option<Screens> {
        self.show_on_screen()?.presenting().screens
    }

    /// Whether 「발표자 보기 숨기기」 shows the slide show on the presenter view's display.
    #[must_use]
    pub fn presenter_hidden(&self) -> bool {
        self.show_on_screen().is_some_and(|s| s.presenting().hidden)
    }

    /// The presenter view's timer at its last frame: the seconds it counted and whether it
    /// runs.
    #[must_use]
    pub fn timer(&self) -> Option<(f64, bool)> {
        let show = self.show_on_screen()?;
        let timer = show.presenting().timer?;
        Some((show.elapsed(), timer.running()))
    }

    /// The notes' text size in the presenter view, in points at the display it was read on.
    #[must_use]
    pub fn notes_size(&self) -> Option<f32> {
        Some(self.show_on_screen()?.presenting().notes_size)
    }

    /// The media of the show playing or paused, with where each stands; empty with no show.
    #[must_use]
    pub fn show_media(&self) -> Vec<MediaState> {
        self.show_on_screen()
            .map(|s| s.media_states())
            .unwrap_or_default()
    }

    /// Whether media of the slide shown plays or is paused.
    pub(crate) fn has_media(&self) -> bool {
        !self.show_media().is_empty()
    }

    /// Sets what plays the show's video and sound.
    pub fn set_media_host(&mut self, host: Arc<dyn MediaHost>) {
        self.slides.media_host = Some(host);
    }

    /// The view of a show in progress: the frame's input moves it, the commands that gives run,
    /// and it draws; in the presenter view with two displays, the slide show on the other.
    pub(crate) fn show_view(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.with_show(Some(&ctx), |cx| cx.show_input(ui));
        let audience = self.with_show(Some(&ctx), |cx| {
            cx.show_view(ui);
            cx.audience_screens(&ctx)
        });
        if let Some(screens) = audience {
            self.audience_viewport(&ctx, screens.audience);
        }
    }

    /// The slide show in a viewport of its own on the display `monitor`, beside the presenter
    /// view: ordered in front without taking the keyboard, its keys run as the presenter view's
    /// do.
    fn audience_viewport(&mut self, ctx: &Context, monitor: usize) {
        let title = match self.title_name() {
            Some(name) => self
                .app
                .l10n()
                .text_with(VIEWER_READING_TITLE, &Args::new().text("name", name)),
            None => self.app.l10n().text(VIEWER_WINDOW_TITLE),
        };
        let builder = ViewportBuilder::default()
            .with_title(title.as_str())
            .with_decorations(false)
            // The slide show is ordered in front without taking the keyboard: the presenter
            // view keeps it.
            .with_active(false)
            .with_monitor(monitor);
        let presenter = ctx.viewport_id();
        ctx.show_viewport_immediate(ViewportId::from_hash_of(AUDIENCE), builder, |ui, _| {
            self.with_show(None, |cx| cx.return_keyboard(ui, presenter));
            self.audience(ui);
        });
    }

    /// The slide show on the audience's display: its keys run as the presenter view's do. The
    /// all-slides grid is the presenter view's to show while that view stands on its own
    /// display: the audience keeps the slide, as in PowerPoint; the black and white screens
    /// cover it.
    pub fn audience(&mut self, ui: &mut Ui) {
        self.keyboard(ui);
        let ctx = ui.ctx().clone();
        self.with_show(Some(&ctx), |cx| cx.audience(ui));
    }

    /// Moves a show to this frame's input time, before the frame's keys move it.
    pub(crate) fn show_tick(&mut self, ctx: &Context) {
        if self.slides.deck_view.show.is_some() {
            self.with_show(None, |cx| cx.show_tick(ctx));
        }
    }

    /// Draws each step at its end and no transition from now on, or plays them again.
    pub(crate) fn show_motion(&mut self) {
        self.with_show(None, |cx| cx.show_motion());
    }

    /// Plays the hidden slides in the show from now on, or leaves them out, as the setting says.
    pub(crate) fn show_hidden_slides(&mut self) {
        self.with_show(None, |cx| cx.show_hidden_slides());
    }

    /// Shows the first slide of the show, or the last.
    pub(crate) fn step_to_end(&mut self, last: bool) {
        self.with_show(None, |cx| cx.step_to_end(last));
    }

    /// Draws ahead again what the show drew ahead.
    pub(crate) fn forget_ahead(&mut self) {
        if let Some(show) = self.show_on_screen_mut() {
            show.forget_ahead();
        }
    }

    /// 「트리거 재생」: plays the trigger sequence of the shape the press landed on, and says
    /// whether it played.
    pub(crate) fn play_trigger(&mut self) -> bool {
        self.with_show(None, |cx| cx.play_trigger())
    }

    /// Runs the show tool `command` and says whether it ran.
    pub(crate) fn run_show_tool(&mut self, command: Command) -> bool {
        let Some(slot) = slot_of(command) else {
            return false;
        };
        self.with_show(None, |cx| cx.run_show_tool(slot))
    }

    /// Runs one of the presenter view's commands at egui's input time `now`.
    pub(crate) fn presenter_command(&mut self, command: Command, now: f64) {
        let Some(slot) = slot_of(command) else {
            return;
        };
        self.with_show(None, |cx| cx.presenter_command(slot, now));
    }

    /// Runs a media command on the media of the slide shown; whether it ran.
    pub(crate) fn media_command(&mut self, command: Command) -> bool {
        let Some(key) = media_key(command) else {
            return false;
        };
        self.with_show(None, |cx| cx.media_command(key))
    }

    /// The keys the show reads before the command table, which this frame's `events` give;
    /// the indices of the events taken.
    pub(crate) fn show_keys(&mut self, ctx: &Context, events: &[Event]) -> Vec<usize> {
        self.with_show(Some(ctx), |cx| cx.show_keys(ctx, events))
    }

    /// Turns the ruler a step; whether there was a ruler.
    pub(crate) fn turn_ruler(&mut self, ctx: &Context, clockwise: bool) -> bool {
        self.with_show(None, |cx| cx.turn_ruler(ctx, clockwise))
    }

    /// Opens or closes the bar `bar`.
    pub(crate) fn toggle_bar(&mut self, bar: Bar) {
        self.with_show(None, |cx| cx.toggle_bar(bar));
    }

    /// Starts replaying the ink of the slide shown, or stops the replay under way.
    pub(crate) fn replay_ink(&mut self, ctx: &Context) -> bool {
        self.with_show(None, |cx| cx.replay_ink(ctx))
    }

    /// The show's tools; `None` with no show.
    pub(crate) fn show_ink(&self) -> Option<&ShowInk> {
        self.show_on_screen().map(ShowState::ink)
    }

    /// The show's tools, to change; `None` with no show.
    pub(crate) fn show_ink_mut(&mut self) -> Option<&mut ShowInk> {
        self.show_on_screen_mut().map(ShowState::ink_mut)
    }

    /// Whether the tool command `command` is on.
    pub(crate) fn tool_on(&self, command: Command) -> bool {
        slot_of(command).is_some_and(|slot| self.tools().is_some_and(|t| t.slot_on(slot)))
    }

    /// Whether the bar `bar` is open in the settings of the view it stands in.
    pub(crate) fn bar_open(&self, bar: Bar) -> bool {
        bar.place(
            &self.slides.settings.show_bars,
            &self.slides.settings.draw_bars,
            self.slides.view == View::Normal,
        )
        .open
    }

    /// The key of the slide the ink is drawn on.
    pub(crate) fn shown_key(&self) -> Option<String> {
        let index = self.ink_slide()?;
        Some(self.deck()?.slides.get(index)?.key.clone())
    }

    /// Whether the slide the ink is drawn on holds ink.
    pub(crate) fn has_ink(&self) -> bool {
        let (Some(tools), Some(key)) = (self.tools(), self.shown_key()) else {
            return false;
        };
        tools.ink.has(&key) || (self.slides.view == View::Normal && self.slides.ink.holds_ink())
    }

    /// Whether the slide the window or the show stands on holds ink to replay, and a view that
    /// replays it.
    pub(crate) fn can_replay_ink(&self) -> bool {
        let Some(deck) = self.deck_on_screen() else {
            return false;
        };
        let slide = match self.slides.view {
            View::Show => self.showing(),
            View::Normal => Some(self.slides.deck_view.slide),
            _ => None,
        };
        slide.is_some_and(|i| slide_has_ink(deck, i))
    }

    /// How far the part eraser reaches at the size the settings keep, in screen points.
    pub(crate) fn part_eraser_reach(&self) -> f32 {
        eraser_reach(self.slides.settings.eraser_size)
    }

    /// Whether the command a shape press gives runs in the view shown, the press under way
    /// aside.
    fn shape_press_runs(&self) -> bool {
        crate::commands::commands()
            .filter(|s| s.inputs.contains(&Input::ShapeClick))
            .any(|s| self.enabled_with(s.command, true))
    }
}
