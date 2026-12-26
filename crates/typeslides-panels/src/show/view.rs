//! A show: the slide show on the whole screen, the reading view in the window and the
//! presenter view, all playing the slides the deck's show plays, as PowerPoint's do, to a
//! black end screen after the last.
//!
//! 「다음」 and 「이전」 step through a slide's click steps before they go to another slide; the
//! steps' animations, the transitions between slides, the deck's timings, its loop and kiosk
//! settings and its trigger sequences play by egui's input time through the one playback
//! ([`super::play`]), and the canvas draws each position it answers. A frame is asked for only
//! while something moves or when the next change is due, so a show standing still draws
//! nothing. The presenter view's clock counts from the show's first frame by the same input
//! time, so no clock is read on the drawing path. The keys and the press that step a show are
//! the app's command table's, which the show answers ([`super::ShowAnswer::Run`]).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use egui::{
    Context, CursorIcon, Event, PointerButton, Popup, Pos2, Rect, Response, Role, Sense, Ui,
    UiBuilder, ViewportId, ViewportIdMap, WidgetInfo, vec2,
};
use typecore_canvas::CanvasError;
use typecore_canvas::PageTransform;
use typecore_canvas::Prepared;
use typecore_canvas::ahead::DRAWERS;
use typecore_canvas::{AheadLimits, Zoom};
use typecore_draw::{Jump, Link, NodeKey};
use typecore_l10n::{Args, ScreenText};
use typecore_look::gesture::SwipeReader;
use typecore_look::pace::ask_next_frame;
use typecore_look::tokens::dark::BAR_HEIGHT;
use typecore_look::wheel::{Pages, Turn, WheelPager};
use typecore_look::widgets::{Label, Surface, TitleBar, Tone, WindowLayout};
use typecore_panels::unshown::{unshown_mark, unshown_words};
use typecore_render::RenderError;
use typeslides_canvas::{Canvas, DrawnSlide, PlayedScene, SlideDrawer};
use typeslides_playback::{
    At, Heard, Input, PlayerCommand, PlayerId, Position, ShowSettings, SlideTimeline, TriggerAt,
    TriggerEvent,
};
use typeslides_render::{notes_text, slide_size};

use super::answers::{FramelessEvent, KeptInk, ShowAnswer, ShowEndCause, key_text};
use super::bars::Bar;
use super::cx::{Picked, ShowCx};
use super::links::{Found, Ground, Links, Pressed};
use super::media_frame::{HostCommand, shape_rect};
use super::pen::starting_ink;
use super::platform::CaptionTracks;
use super::play::{Drawn, Playback};
use super::prefs::ToolsBar;
use super::presenter::DisplayInfo;
use super::replay::replayed_deck;
use super::rows::ShowSlot;
use super::state::{LastDrawn, ShowState, View, device_size, playing_of};
use super::strokes::Tool;
use super::tools::ToolsShown;
use crate::SlidesShownOf;
use crate::ahead::shown_source;
use crate::keys::{
    VIEWER_SHOW_AT_END, VIEWER_SHOW_ENDED, VIEWER_SHOW_ENDED__TOUCH, VIEWER_SHOW_TRIGGER,
    VIEWER_SLIDE_POSITION, VIEWER_SLIDES_FAILED_TITLE, VIEWER_SLIDES_SHOWN,
};
use crate::widgets::{ClickHighlight, EndScreen, ShowToolButton, ShowTools, TriggerSpot};
use typecore_canvas::Answers;
use typecore_look::widgets::{CommandButton, FailedPage, Place};
use typecore_panels::shown::Shown;

/// How long the show stands still before it draws ahead, in ms.
const AHEAD_AFTER_MS: u32 = 150;

/// What a change draws of its slides in the frame it comes on in: all of it.
const WHOLE: AheadLimits = AheadLimits {
    layers: usize::MAX,
    lay_out: true,
    pixels: None,
};

/// What a show starting reads of the device once: the displays connected, in the order the
/// window system lists them, the time of day in seconds since midnight, and the seed the show's
/// `rand` draws for, other in every show as PowerPoint 16.114's values are (measured;
/// [`show_seed`](super::platform::show_seed)); 0 draws what a render or a check draws.
#[derive(Clone, Debug, Default)]
pub struct ShowStart {
    pub displays: Vec<DisplayInfo>,
    pub time_of_day: Option<u32>,
    pub seed: u64,
}

impl<R: Copy + PartialEq> ShowCx<'_, R> {
    /// Shows the deck in `view`. A show starts on the slide shown, or on the first slide after
    /// it the show plays, and goes back to the view it started from when it ends; `start` is
    /// what it reads of the device as it starts.
    pub fn set_view(&mut self, view: View, start: &ShowStart) {
        if view == *self.view {
            return;
        }
        self.show_in(view, start, None);
    }

    /// Shows the deck in `view`, a show playing the custom show `custom` from its first slide
    /// when one is named, else from the slide shown; a show running ends first.
    pub(crate) fn show_in(&mut self, view: View, start: &ShowStart, custom: Option<u32>) {
        if self.view.is_show() {
            self.end_show();
        }
        if view.is_show() {
            let reduced = self.opts.reduced_motion;
            let hidden_shown = self.prefs.show_hidden;
            let slide = *self.slide;
            let playback = self.deck().map(|deck| {
                let playback = match custom {
                    Some(id) => Playback::custom(deck, id, reduced, hidden_shown, start.seed),
                    None => Playback::new(deck, slide, reduced, hidden_shown, start.seed),
                };
                let first = playback.slide().unwrap_or(slide);
                (
                    playback,
                    starting_ink(deck, first, self.prefs),
                    ShowSettings::of(deck).media_controls(),
                )
            });
            let presenting = self.presenting(start);
            if let Some((playback, ink, media_controls)) = playback {
                if let Some(i) = playback.slide() {
                    *self.slide = i;
                }
                *self.show = Some(ShowState {
                    playback,
                    from: *self.view,
                    elapsed: 0.0,
                    presenting,
                    strip_at: None,
                    tools: ToolsShown::default(),
                    bar_drag: None,
                    swipes: SwipeReader::default(),
                    wheel: WheelPager::default(),
                    still_since: None,
                    last_drawn: ViewportIdMap::default(),
                    waited_for: ViewportIdMap::default(),
                    ahead_drawn: ViewportIdMap::default(),
                    pointed: None,
                    pointer_window: None,
                    ink,
                    fitted: ViewportIdMap::default(),
                    media_rects: BTreeMap::new(),
                    media_placed: BTreeMap::new(),
                    media_display: None,
                    cameras: BTreeMap::new(),
                    media_controls,
                    media_bar: None,
                    cues: CaptionTracks::default(),
                    links: Links::default(),
                    hovered: None,
                    trigger_press: None,
                    end_cause: None,
                    covered: None,
                });
            }
        }
        *self.view = view;
    }

    /// Ends the show and goes back to the view it started from, on the slide it showed last;
    /// a show that drew ink first asks whether to keep it ([`ShowAnswer::KeepInk`]; viewer.md
    /// 「잉크 저장」), and the app ends it with [`ShowCx::finish_show`] once it is answered.
    pub fn end_show(&mut self) {
        // Why it ends is told by the cause at hand: a question about the ink may come between.
        let at_end = matches!(self.show_position(), Some(Position::End));
        if let Some(show) = self.show.as_mut()
            && show.end_cause.is_none()
        {
            show.end_cause = Some(match at_end {
                true => ShowEndCause::End,
                false => ShowEndCause::Ended,
            });
        }
        if let Some(show) = self.show.as_mut() {
            show.ink.stand_aside(false);
        }
        if self.opts.keeps_ink && self.tools().is_some_and(|t| t.ink.any()) {
            self.answers.push(ShowAnswer::KeepInk);
            return;
        }
        self.finish_show(false);
    }

    /// Ends the show at once, its ink kept (`keep`, answered as the strokes of each slide) or
    /// dropped.
    pub fn finish_show(&mut self, keep: bool) -> KeptInk {
        let Some(mut show) = self.show.take() else {
            return Vec::new();
        };
        show.ink.stand_aside(false);
        let kept = match keep {
            true => show.ink.ink.take_all(),
            false => Vec::new(),
        };
        // The show's pictures are its own: the view it returns to draws at its size.
        let shown = self
            .deck()
            .and_then(|deck| deck.slides.get(show.playback.slide().unwrap_or(0)))
            .map_or_else(String::new, |slide| slide.key.clone());
        self.canvas.release_show(&shown);
        // What the show plays stops with it.
        show.playback.end_media();
        if let Some(host) = self.media {
            for id in show.playback.stopped_media() {
                host.command(HostCommand::Stop { id });
            }
            for (slide, spid) in show.cameras.into_keys() {
                host.command(HostCommand::Camera {
                    slide,
                    spid,
                    rect: None,
                    origin: None,
                });
            }
        }
        *self.view = show.from;
        self.picks
            .picked
            .retain(|p| !matches!(p, Picked::Show { .. }));
        self.picks.dragging = None;
        self.answers.push(ShowAnswer::Ended(
            show.end_cause.unwrap_or(ShowEndCause::Ended),
        ));
        kept
    }

    /// Where the show stands in the deck's show plan.
    #[must_use]
    pub fn show_position(&self) -> Option<&Position> {
        Some(self.show.as_ref()?.playback.position())
    }

    /// The trigger sequences played on the slide the show stands on, in the order they were
    /// started; `None` with no show.
    #[must_use]
    pub fn show_triggers(&self) -> Option<Vec<TriggerAt>> {
        Some(self.show.as_ref()?.playback.played_triggers())
    }

    /// How many frames the show asked for because something moved or was due.
    #[must_use]
    pub fn show_frames_asked(&self) -> Option<u64> {
        Some(self.show.as_ref()?.playback.asked())
    }

    /// What the presenter view shows as coming next: the slide, the step and the time into it;
    /// `None` after the last slide, or with no show.
    pub fn show_preview(&mut self) -> Option<(usize, usize, u32)> {
        match self.drawn_now(true)? {
            Drawn::Step { index, at, .. } => Some((index, at.step, at.t)),
            Drawn::Transition { .. } | Drawn::End => None,
        }
    }

    /// Draws ahead again what the show drew ahead: the slides were dropped or are drawn
    /// differently now.
    pub fn forget_ahead(&mut self) {
        if let Some(show) = self.show.as_mut() {
            show.ahead_drawn.clear();
        }
    }

    /// Whether the transition the show stands in waits for its slides to be drawn.
    #[must_use]
    pub fn show_waits(&self) -> Option<bool> {
        Some(self.show.as_ref()?.playback.waits())
    }

    /// How many slides' timelines the show holds.
    #[must_use]
    pub fn show_timelines(&self) -> Option<usize> {
        Some(self.show.as_ref()?.playback.held())
    }

    /// How long the show has run, in seconds, as of its last frame.
    #[must_use]
    pub fn elapsed(&self) -> Option<f64> {
        self.show.as_ref().map(|s| s.elapsed)
    }

    /// The notes of the slide shown, as the presenter view sets them.
    #[must_use]
    pub fn notes(&self) -> Option<String> {
        let deck = self.deck()?;
        let notes = deck.slides.get(*self.slide)?.notes.as_ref()?;
        notes_text(&notes.notes)
    }

    /// The next step of the show, or the step back: a slide's click steps first, then the
    /// slides. Forward from the last step of the last slide the show shows its end; forward
    /// from its end it ends. Back from its end it shows the last slide at its last step; back
    /// from its first slide's first step it stays there.
    pub fn advance(&mut self, forward: bool) {
        let ended = matches!(self.show_position(), Some(Position::End));
        if forward && ended {
            self.end_show();
            return;
        }
        let input = if forward { Input::Click } else { Input::Back };
        self.move_show(input);
        self.end_unless_black();
    }

    /// Shows the first slide of the show, or the last.
    pub fn step_to_end(&mut self, last: bool) {
        let Some(show) = self.show.as_ref() else {
            return;
        };
        let order = show.playback.plan().order();
        let at = if last { order.last() } else { order.first() };
        if let Some(&i) = at {
            self.move_show(Input::Go(i));
        }
    }

    /// Goes to the slide at deck index `index`, a hidden one too.
    pub fn show_input_go(&mut self, index: usize) {
        self.move_show(Input::Go(index));
    }

    /// Moves the show by `input` and shows the slide it stands on.
    pub(crate) fn move_show(&mut self, input: Input) {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        show.playback.input(&built.deck, input, None);
        if let Some(i) = show.playback.slide() {
            *self.slide = i;
        }
    }

    /// Moves a show to this frame's input time, before the frame's keys move it.
    pub fn show_tick(&mut self, ctx: &Context) {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        // Taken up after a linked show covered it: the covered time counts for nothing and the
        // media the cover paused play on.
        if let Some(paused) = show.covered.take() {
            show.playback.take_up(now);
            for id in &paused {
                show.playback.media_paused(id, false);
            }
        }
        show.playback.tick(&built.deck, now);
        if let Some(i) = show.playback.slide() {
            *self.slide = i;
        }
    }

    /// A linked show goes over this one (viewer.md 「연결된 프레젠테이션」): its clock stops
    /// where it stands, so the slide's timings go on from there when the show is taken up; the
    /// media playing pause and their videos and camera feeds are taken off the screen, and play
    /// on from where they stood when it is taken up. PowerPoint 16.114 did both: a linking slide
    /// that moves on after 8 s stood its remaining time after a longer linked show, and a video
    /// playing on it went on from the frame it showed at the press
    /// (`testing/powerpoint-probes/linked-show`, `timed-still` and `media`).
    pub fn cover_show(&mut self) {
        let host = self.media;
        let Some(show) = self.show.as_mut() else {
            return;
        };
        let playing: Vec<PlayerId> = show
            .playback
            .media_states()
            .into_iter()
            .filter(|state| !state.paused)
            .map(|state| state.id)
            .collect();
        for id in &playing {
            show.playback.media_paused(id, true);
        }
        let Some(host) = host else {
            show.covered = Some(playing);
            return;
        };
        // The pauses go to the host now: the show is not drawn while it is covered.
        for command in show.playback.media_commands() {
            match command {
                PlayerCommand::Pause { id, at } => host.command(HostCommand::Pause { id, at }),
                PlayerCommand::Stop { id } => host.command(HostCommand::Stop { id }),
                _ => {}
            }
        }
        for id in std::mem::take(&mut show.media_placed).into_keys() {
            host.command(HostCommand::Place {
                id,
                rect: None,
                origin: None,
            });
        }
        for (slide, spid) in std::mem::take(&mut show.cameras).into_keys() {
            host.command(HostCommand::Camera {
                slide,
                spid,
                rect: None,
                origin: None,
            });
        }
        show.covered = Some(playing);
    }

    /// Draws each step at its end and no transition from now on, or plays them again.
    pub fn show_motion(&mut self) {
        let reduced = self.opts.reduced_motion;
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return;
        };
        if let Some(built) = session.built() {
            show.playback.set_reduced(&built.deck, reduced);
        }
    }

    /// Plays the hidden slides in the show from now on, or leaves them out, as the setting
    /// says (「숨긴 슬라이드 표시」).
    pub fn show_hidden_slides(&mut self) {
        let shown = self.prefs.show_hidden;
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return;
        };
        if let Some(built) = session.built() {
            show.playback.set_hidden_shown(&built.deck, shown);
        }
    }

    /// Asks for the frame the show next changes at: the next one while something moves, one
    /// at the time the next step or slide is due, none while the show stands still.
    fn ask_frame(&mut self, ctx: &Context) {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        match show.playback.due(&built.deck) {
            Some(0) => ask_next_frame(ctx),
            Some(ms) => ctx.request_repaint_after(Duration::from_millis(u64::from(ms))),
            None => {}
        }
        // An animated GIF of the slide shown draws its next frame when it is due.
        if let Some(ms) = self.canvas.played().next_gif() {
            ctx.request_repaint_after(Duration::from_millis(ms.max(1)));
        }
    }

    /// What a frame's input does to a show before the show draws: a finger swiped, a wheel
    /// turned, the ruler turned by the wheel, the touch gestures; what the tools held for a slide
    /// ends when the show has left it. The steps the input gives are answered as the app's
    /// commands ([`ShowAnswer::Run`]), which the app runs before it calls [`ShowCx::show_frame`].
    pub fn show_input(&mut self, ui: &mut Ui) {
        self.window_turns(ui);
        // What the tools held for a slide ends when the show leaves it, by a step, a link, a
        // timing or a jump.
        let at = self.showing();
        if let Some(show) = self.show.as_mut() {
            show.ink.follow(at);
        }
        self.show_gestures(ui.ctx());
    }

    /// Shows the tools bars when the pointer moved over the window `ui` draws in, or a finger
    /// touched it.
    pub(crate) fn stir_tools(&mut self, ui: &Ui) {
        if let Some(show) = self.show.as_mut() {
            ui.input(|i| show.tools.read(&i.events, i.viewport_rect(), i.time));
        }
    }

    /// Turns the show as the fingers and the wheel over the window `ui` draws in say.
    pub(crate) fn window_turns(&mut self, ui: &Ui) {
        // The all-slides grid owns the fingers and the wheel while it is open: they scroll its
        // rows, and only a press on a slide or a key leaves it. The readers still read the
        // frame's events, so a finger or a notch that started over the grid turns nothing once
        // it closes.
        let grid = self.show.as_ref().is_some_and(|s| s.ink.grid);
        // A finger swiped left is 「다음」 and right is 「이전」 in the show and the reading view
        // (viewer.md 「터치 제스처」), through the command table as a key is.
        let swiped = match (self.show.as_mut(), *self.view) {
            (Some(show), View::Show | View::Reading) => {
                ui.input(|i| show.swipes.read(&i.events, i.viewport_rect()))
            }
            _ => None,
        };
        if let Some(swipe) = swiped.filter(|_| !grid) {
            self.swiped(swipe);
        }
        // A wheel notch either way turns the show as PowerPoint's does: down or right is
        // 「다음」, up or left 「이전」 (viewer.md 「스크롤로 슬라이드 넘기기」).
        let turns = match (self.show.as_mut(), *self.view) {
            (Some(show), View::Show | View::Reading) => {
                ui.input(|i| show.wheel.read(&i.events, i.time, Pages::Show))
            }
            _ => Vec::new(),
        };
        let turns = match grid {
            true => Vec::new(),
            false => turns,
        };
        // Over the ruler the wheel turns the ruler.
        let turns = match self.wheel_on_ruler(ui.ctx()) {
            true => Vec::new(),
            false => turns,
        };
        for turn in turns {
            let slot = match turn {
                Turn::Next => ShowSlot::Next,
                Turn::Previous => ShowSlot::Previous,
            };
            self.press(slot);
        }
    }

    /// Begins a frame of a show in progress, after [`ShowCx::show_input`] and the commands it
    /// answered, and says whether the show draws in it. The app then draws the slide show in a
    /// viewport of its own where it stands on another display ([`ShowCx::audience_screens`],
    /// [`ShowCx::audience`]), and its own window's view last ([`ShowCx::show_view`]): what the
    /// audience's display asks to be drawn goes before what the presenter's does, and it keeps
    /// the canvas's budget for its next slide where the pictures of both displays do not fit.
    pub fn show_frame(&mut self, ui: &mut Ui) -> bool {
        let now = ui.input(|i| i.time);
        let starts = self.prefs.timer_starts;
        if let Some(show) = self.show.as_mut() {
            show.presenting.frame(now, starts);
            show.elapsed = show.presenting.timer.map_or(0.0, |t| t.elapsed(now));
        }
        self.stir_tools(ui);
        // With 「검은 화면으로 끝내기」 off a show ends where it would show its end screen.
        if self.end_unless_black() {
            ui.ctx().request_repaint();
            return false;
        }
        if let Some(show) = self.show.as_mut() {
            // Each window that draws the show this frame says again whether it waits.
            show.playback.wait_for_slide(false);
        }
        true
    }

    /// The app's own window in a frame the show draws in ([`ShowCx::show_frame`]).
    pub fn show_view(&mut self, ui: &mut Ui) {
        if let Some(show) = self.show.as_mut() {
            show.media_rects.clear();
        }
        match *self.view {
            View::Presenter => self.presenter_screens(ui),
            View::Reading | View::Show if self.opts.frameless => self.frameless_play(ui),
            View::Reading => self.reading(ui),
            View::Show => self.slide_show(ui),
            // Escape ended it this frame; the view it went back to draws from the next.
            View::Normal | View::Sorter => ui.ctx().request_repaint(),
        }
        let drawn = self
            .show
            .as_ref()
            .is_some_and(|s| !s.media_rects.is_empty());
        self.show_media_frame(ui.ctx(), drawn);
        self.ask_frame(ui.ctx());
    }

    /// Ends the show when it stands on its end screen and 「검은 화면으로 끝내기」 is off, and
    /// says whether it ended.
    fn end_unless_black(&mut self) -> bool {
        let ended = matches!(self.show_position(), Some(Position::End));
        if ended && !self.prefs.end_black {
            self.end_show();
            return true;
        }
        false
    }

    /// The show's slide area alone, in a frameless viewer: the slide fitted to the area on
    /// black, or the blank screen that covers it, and what a press on the slide does.
    pub(crate) fn frameless_play(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // The pointer hides with the bars the framed show hides after it rests; the host
        // reads `idle` to hide its own.
        let now = ctx.input(|i| i.time);
        let left = self.show.as_ref().and_then(|s| s.tools.left(now));
        let idle = left.is_none();
        self.answers
            .push(ShowAnswer::Frameless(FramelessEvent::Idle(idle)));
        if let Some(left) = left {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
        let hide_pointer =
            idle && !self.opts.keep_pointer && !self.opts.touch && !self.tool_takes_presses();
        if hide_pointer {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        // A secondary press the tools do not read themselves asks for the menu of more options.
        let reads_secondary = self
            .tools()
            .is_some_and(|t| matches!(t.tool, Tool::Zoom | Tool::Select));
        if !reads_secondary
            && ctx.input(|i| i.pointer.button_clicked(PointerButton::Secondary))
            && let Some(at) = ctx.input(|i| i.pointer.latest_pos())
        {
            self.answers
                .push(ShowAnswer::Frameless(FramelessEvent::Menu {
                    x: at.x,
                    y: at.y,
                }));
        }
        if self.slide_grid(ui) || self.blank_screen(ui) {
            return;
        }
        let mut pressed = None;
        WindowLayout::new(ui, "show").body(Surface::Dark, |ui| {
            pressed = self.play_slide(ui);
        });
        if let Some(on) = pressed {
            self.show_pressed(&ctx, on.as_ref());
        }
    }

    /// The slide show: the slide fitted to the whole screen on black, inside the safe-area
    /// insets with its tools; a press on it steps on.
    pub(crate) fn slide_show(&mut self, ui: &mut Ui) {
        self.slide_show_with(ui, true);
    }

    /// The slide show, with the all-slides grid over it when it is open and `grid` allows it.
    pub(crate) fn slide_show_with(&mut self, ui: &mut Ui, grid: bool) {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect().intersect(ctx.content_rect());
        // The grid and the blank screens cover the show and its tools bar (PowerPoint 16.114
        // shows no bar over a black screen, measured).
        if (grid && self.slide_grid(ui)) || self.blank_screen(ui) {
            return;
        }
        let mut pressed = None;
        WindowLayout::new(ui, "show").body(Surface::Dark, |ui| {
            pressed = self.play_slide(ui);
        });
        let tools = self.show_tools(&ctx, screen);
        let more = self.show_more_at_pointer(ui);
        if let Some(command) = tools.or(more) {
            self.press(command);
        } else if let Some(on) = pressed {
            self.show_pressed(&ctx, on.as_ref());
        }
    }

    /// The show's two toolbars while they show (viewer.md 「보기」 슬라이드 쇼, 「쇼 도구 막대와
    /// 잉크 도구 막대」, 「터치」 쇼 도구): the show tools bar, with touch input 「쇼 마침」 with its
    /// name first, then 「이전」, 「다음」, 「펜」, 「레이저 포인터」, 「슬라이드 확대」, 「모든 슬라이드
    /// 보기」 and 「기타 슬라이드 쇼 옵션」, and the ink tools bar; the command pressed. A bar not
    /// pinned shows while the pointer moved lately; the frame it hides at is asked for. A tool on
    /// keeps the pointer: the laser draws its dot. A phone held upright keeps the show tools bar
    /// on two rows at its lower left.
    fn show_tools(&mut self, ctx: &Context, screen: Rect) -> Option<ShowSlot> {
        let now = ctx.input(|i| i.time);
        // 「쇼 도구 표시」 「표시 안 함」 leaves a pointer without the bars; touch shows them still.
        let never = self.prefs.show_tools == ToolsBar::Never && !self.opts.touch;
        let left = self.show.as_ref()?.tools.left(now).filter(|_| !never);
        if let Some(left) = left {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
        let bars = self.prefs.show_bars;
        let pinned = [bars.controls, bars.ink].iter().any(|b| b.open && b.pinned);
        if left.is_none() && !pinned {
            // The pointer hides with the bars (typeslides_panels::show::tools); a touch screen has none to hide.
            if !self.opts.touch && !self.tool_takes_presses() {
                ctx.set_cursor_icon(CursorIcon::None);
            }
            return None;
        }
        // The slide fitted to the screen, as the show draws it.
        let ratio = self.slide_ratio_known();
        let height = (screen.width() * ratio).min(screen.height());
        let width = height / ratio.max(f32::EPSILON);
        let slide = Rect::from_center_size(screen.center(), vec2(width, height));
        let shown = left.is_some();
        let mut pressed = None;
        let mut over = false;
        if self.show_tool_rows() {
            if shown && self.bar_open(Bar::Controls) {
                let drawn = ShowTools::new(screen)
                    .touch(self.opts.touch, slide)
                    .rows(true)
                    .metrics(self.bar_metrics())
                    .show(ctx, |ui| {
                        let mut pressed = None;
                        if self.opts.touch
                            && let Some(row) = self.rows.get(ShowSlot::EndShow)
                            && let Some(icon) = row.icon
                        {
                            let button = ShowToolButton::new(self.look, icon, row.label.clone())
                                .named(true)
                                .metrics(self.bar_metrics())
                                .enabled(self.rows.enabled(ShowSlot::EndShow));
                            if ui.add(button).clicked() {
                                pressed = Some(ShowSlot::EndShow);
                            }
                        }
                        self.show_tool_buttons(ui).or(pressed)
                    });
                over |= drawn.response.contains_pointer();
                pressed = drawn.inner;
            }
            let (command, hovered) = self.show_bars_only(ctx, Bar::Ink, screen, slide, shown);
            pressed = pressed.or(command);
            over |= hovered;
        } else {
            let (command, hovered) = self.show_bars(ctx, screen, slide, shown);
            pressed = command;
            over = hovered;
        }
        // The bars stay while the pointer stands over one or one of their menus is open: the
        // menu hangs from its button and would close with the bar under the pointer choosing a
        // row.
        if (over || Popup::is_any_open(ctx))
            && let Some(show) = self.show.as_mut()
        {
            show.tools.hovered(now);
        }
        pressed
    }

    /// The reading view: its white title bar where the app draws one, the slide, and the
    /// reading bar in the band under it to step through the show and end it; a press on the
    /// slide steps on. The slide is fitted to the window under the title bar less the reading
    /// bar's height above and below, so it stands centred with the bar in the band under it
    /// (viewer.md 「치수」 읽기용 보기).
    fn reading(&mut self, ui: &mut Ui) {
        if self.form.touch() {
            self.touch_reading(ui);
            return;
        }
        let layout_ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "reading");
        self.title_bar(&layout_ctx, &mut layout);
        let (back, exit) = layout.page_bar(
            |ui| self.step_controls(ui),
            |ui| {
                self.draw_slot(ui, Place::Toolbar, ShowSlot::EndShow, true)
                    .then_some(ShowSlot::EndShow)
            },
        );
        let ctx = layout_ctx;
        for command in [back, exit].into_iter().flatten() {
            self.press(command);
        }
        let mut pressed = None;
        layout.body(Surface::Dark, |ui| {
            ui.add_space(BAR_HEIGHT);
            pressed = self.play_slide(ui);
        });
        if let Some(on) = pressed {
            self.show_pressed(&ctx, on.as_ref());
        }
    }

    /// The reading view on a touch screen (viewer.md 「너비 등급과 터치 배치」 쇼 도구 · 읽기 도구):
    /// the slide on the whole page, and for 3 seconds after each press the reading tools,
    /// 「기본」 with its name, 「이전」, 「슬라이드 n/N」 and 「다음」, in the band under the slide
    /// when it holds them, else over the slide's lower left.
    fn touch_reading(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        let mut pressed = None;
        let layout = WindowLayout::new(ui, "reading");
        layout.body(Surface::Dark, |ui| pressed = self.play_slide(ui));
        let now = ctx.input(|i| i.time);
        let tools = self.show.as_ref().and_then(|s| s.tools.left(now));
        let mut asked = None;
        if let Some(left) = tools {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
            let ratio = self.slide_ratio_known();
            let height = (screen.width() * ratio).min(screen.height());
            let width = height / ratio.max(f32::EPSILON);
            let slide = Rect::from_center_size(screen.center(), vec2(width, height));
            asked = ShowTools::new(screen)
                .touch(true, slide)
                .show(&ctx, |ui| {
                    let mut asked = None;
                    if let Some(row) = self.rows.get(ShowSlot::Normal)
                        && let Some(icon) = row.icon
                    {
                        let button =
                            ShowToolButton::new(self.look, icon, row.label.clone()).named(true);
                        if ui.add(button).clicked() {
                            asked = Some(ShowSlot::EndShow);
                        }
                    }
                    self.step_tools(ui).or(asked)
                })
                .inner;
        }
        if let Some(command) = asked {
            self.press(command);
        } else if let Some(on) = pressed {
            self.show_pressed(&ctx, on.as_ref());
        }
    }

    /// 「이전」, where the show stands and 「다음」 as show tool buttons; the command pressed.
    fn step_tools(&self, ui: &mut Ui) -> Option<ShowSlot> {
        let mut pressed = None;
        for command in [ShowSlot::Previous, ShowSlot::Next] {
            let Some(row) = self.rows.get(command) else {
                continue;
            };
            let Some(icon) = row.icon else {
                continue;
            };
            if command == ShowSlot::Next {
                ui.add(Label::new(self.position_text()).tone(Tone::Tools));
            }
            let button =
                ShowToolButton::new(self.look, icon, row.label.clone()).enabled(row.enabled);
            if ui.add(button).clicked() {
                pressed = Some(command);
            }
        }
        pressed
    }

    /// 「슬라이드 n/N」, or 「끝」 past the last slide.
    fn position_text(&self) -> ScreenText {
        let n = self.slide_count();
        match self.showing() {
            Some(i) => self.l10n.text_with(
                VIEWER_SLIDE_POSITION,
                &Args::new()
                    .number("number", i as f64 + 1.0)
                    .number("count", n as f64),
            ),
            None => self.l10n.text(VIEWER_SHOW_AT_END),
        }
    }

    /// The reading view's step buttons and where the show stands, on its dark bar; the command
    /// pressed, 「이전」 or 「다음」.
    fn step_controls(&self, ui: &mut Ui) -> Option<ShowSlot> {
        let dark = *self.view == View::Reading;
        let mut pressed = None;
        if self.draw_slot(ui, Place::ToolbarIcon, ShowSlot::Previous, dark) {
            pressed = Some(ShowSlot::Previous);
        }
        let position = self.position_text();
        let tone = if dark { Tone::Dark } else { Tone::Status };
        ui.add(Label::new(position).tone(tone));
        if self.draw_slot(ui, Place::ToolbarIcon, ShowSlot::Next, dark) {
            pressed = Some(ShowSlot::Next);
        }
        pressed
    }

    /// Draws the button of the command in `slot` at `place` (on the dark tools when `dark`) as
    /// the app offers it, and says whether it was pressed; nothing when the app offers none.
    pub(crate) fn draw_slot(&self, ui: &mut Ui, place: Place, slot: ShowSlot, dark: bool) -> bool {
        let Some(row) = self.rows.get(slot) else {
            return false;
        };
        let button = CommandButton::new(self.look, place, row.icon, row.label.clone())
            .on(self.tool_on(slot))
            .enabled(row.enabled)
            .dark(dark)
            .keys(row.keys.clone());
        ui.add(button).clicked()
    }

    /// The title bar of the reading view and the presenter view in a window, where the app
    /// draws its title bar: the presentation's name, a drag that moves the window and a double
    /// click that zooms it.
    pub(crate) fn title_bar(&mut self, ctx: &Context, layout: &mut WindowLayout<'_>) {
        let Some(spec) = self.opts.title_bar.as_ref() else {
            return;
        };
        let bar = match *self.view {
            View::Reading => TitleBar::slim(self.look, spec.window_buttons, spec.reading.clone()),
            View::Presenter => {
                TitleBar::slim_dark(self.look, spec.window_buttons, spec.presenter.clone())
            }
            _ => return,
        };
        let answer = layout.title_bar::<ShowSlot>(bar);
        if let Some(slot) = answer.move_window(ctx) {
            self.press(slot);
        }
    }

    /// The slide's height over its width as the last drawing knew it, 0.75 when unknown.
    pub(crate) fn slide_ratio_known(&self) -> f32 {
        let Some(built) = self.shown.and_then(Shown::built) else {
            return 0.75;
        };
        match slide_size(&built.deck) {
            (w, h) if w > 0.0 => (h / w) as f32,
            _ => 0.75,
        }
    }

    /// The show at its position fitted to the space `ui` has: the slide at its step and time,
    /// the change between two slides or the end screen; when it was pressed, the element under
    /// the press.
    pub(crate) fn play_slide(&mut self, ui: &mut Ui) -> Option<Option<NodeKey>> {
        let drawn = self.drawn_now(false)?;
        // The canvas takes the whole space left, which the slide drawn ahead is fitted to.
        let rect = Rect::from_min_size(ui.cursor().min, ui.available_size());
        let mut pictures = self.pictures_drawn();
        // A change from black waits on black.
        let drawn = self.ready_or_last(ui.ctx(), rect, drawn)?;
        // What the drawing threads drew and has landed took no time of the frame.
        if self.draws_on_threads() {
            pictures = self.pictures_drawn();
        }
        let window = ui.ctx().viewport_id();
        let mut anew = false;
        if let Some(show) = self.show.as_mut() {
            let size = device_size(ui.ctx(), rect);
            let last = show.last_drawn.get(&window);
            // In a space of another size the slide is drawn anew, as when it comes on. A sound or
            // a video that plays goes on meanwhile, and the show's time with it.
            anew = !last.is_some_and(|l| l.goes_on_in(&drawn))
                || (last.is_some_and(|l| l.size != size) && !show.playback.media_plays());
            let last = LastDrawn {
                drawn: drawn.clone(),
                size,
                frame: ui.ctx().cumulative_frame_nr(),
            };
            show.last_drawn.insert(window, last);
        }
        let pressed = self.draw_played(ui, drawn, true);
        if anew
            && self.pictures_drawn() != pictures
            && let Some(show) = self.show.as_mut()
        {
            show.playback.drawn_anew();
        }
        self.pointer_moved(ui.ctx());
        self.pointer_followed(ui.ctx());
        self.prepare_ahead(ui.ctx(), rect);
        pressed
    }

    /// Whether drawing threads draw the slides, rather than the frame that shows them.
    fn draws_on_threads(&self) -> bool {
        self.canvas.cache().source().is_some()
    }

    /// How many slides the canvas has laid out, and pictures and layers of them it has
    /// rasterised, so far.
    fn pictures_drawn(&self) -> [u64; 3] {
        let slides = self.canvas.cache().work();
        [
            slides.drawn,
            slides.rastered,
            self.canvas.played().work().layers,
        ]
    }

    /// Delivers what the pointer did on the show's own slide this frame to what the slide waits
    /// for: moving onto or off a shape, and a double click on one.
    fn pointer_moved(&mut self, ctx: &Context) {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return;
        };
        let Some((over, double)) = show.pointed.take() else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let mut heard = show.playback.pointer_on(&built.deck, over.as_ref());
        if let Some(key) = double {
            let playback = &mut show.playback;
            heard |= playback.fire(&built.deck, &key, TriggerEvent::DoubleClick) != Heard::No;
        }
        if heard {
            ctx.request_repaint();
        }
    }

    /// Moves the show as the link the pointer came onto this frame asks, after its sound started
    /// ([`Self::pointer_moved`]).
    fn pointer_followed(&mut self, ctx: &Context) {
        if let Some(jump) = self.show.as_mut().and_then(|s| s.hovered.take()) {
            self.jump(jump);
            ctx.request_repaint();
        }
    }

    /// What the show draws in place of `drawn`, fitted to `rect`: a transition whose
    /// slides are not all drawn yet and a slide coming on whose picture is not, wait for them,
    /// their time held, and what the window last drew stays on it meanwhile (`None` for a change
    /// from black, which waits on black). The drawing threads draw them and wake the window as
    /// they land; without threads they are drawn in the frame and never wait, a transition whole
    /// in its first one and in one that fits it to another space, so none of its other frames stops
    /// to draw a slide. A transition that started drawn is not asked again otherwise, nor is a
    /// slide that is on the screen already. A slide the show went on from while the window waited
    /// for it takes the place of what stays once its picture is there, so presses that come faster
    /// than the slides are drawn still turn them.
    /// With the slide show on both displays the audience's sets the pace: the app's own window
    /// asks for its slides once the audience's has changed, so no more than one change is drawn
    /// beside what is on the screens, joins it once they are drawn, and holds no time for them.
    fn ready_or_last(&mut self, ctx: &Context, rect: Rect, drawn: Drawn) -> Option<Drawn> {
        let window = ctx.viewport_id();
        let threads = self.draws_on_threads();
        let show = self.show.as_mut()?;
        let follows = show.presenting.on_both() && window == ViewportId::ROOT;
        // What was waited for is kept only while the window waits.
        let mut gone_over = show.waited_for.remove(&window).unwrap_or_default();
        let last = show.last_drawn.get(&window);
        let (index, stays) = match &drawn {
            Drawn::Transition { index, from, .. } => {
                let frame = ctx.cumulative_frame_nr();
                let size = device_size(ctx, rect);
                let fitted = threads || last.is_none_or(|l| l.size == size);
                let joined = last.is_some_and(|l| l.just_drawn(frame) && l.changes(*from, *index));
                if !show.playback.waits() && fitted && (!follows || joined) {
                    return Some(drawn);
                }
                let stays =
                    last.filter(|l| from.is_some() && (l.slide() == *from || l.just_drawn(frame)));
                (*index, stays)
            }
            // What was drawn before the grid or a blank screen covered it is not brought back.
            Drawn::Step { index, .. } => {
                let frame = ctx.cumulative_frame_nr();
                let Some(last) = last.filter(|l| l.just_drawn(frame) && !l.stands_on(*index))
                else {
                    return Some(drawn);
                };
                (*index, Some(last))
            }
            Drawn::End => return Some(drawn),
        };
        let stays = stays.map(|l| l.drawn.clone());
        let in_frame = !threads && matches!(drawn, Drawn::Transition { .. });
        let (Some(session), Some(show), Some(Ok(fonts))) = (
            self.shown,
            self.show.as_mut(),
            self.shown.and_then(Shown::deck_fonts),
        ) else {
            return Some(drawn);
        };
        let deck = Arc::clone(&session.built()?.deck);
        let options = fonts.options();
        let (_, playing) = playing_of(&drawn)?;
        let shown = match &drawn {
            Drawn::Step { .. } => replayed_deck(self.replay.as_ref(), &deck, index),
            _ => Arc::clone(&deck),
        };
        let (page, played) = self.canvas.split();
        let scene = PlayedScene::new(playing, played);
        let canvas = Canvas::new(SlideDrawer::new(&shown, &options), index)
            .zoom(Zoom::Fit)
            .scene(&scene)
            .ahead_from(shown_source(&shown, &deck, fonts));
        let ready = match in_frame {
            _ if follows && show.playback.waits() => Ok(false),
            true => canvas.prepared(ctx, rect, page, WHOLE).map(|_| true),
            false => canvas.ready(ctx, rect, page),
        };
        let waits = match ready {
            Ok(ready) => !ready,
            // A change whose drawing stopped part way is passed over to its slide, its
            // failure reported: drawing it in the frame would stop the window too.
            Err(CanvasError::Stopped) if matches!(drawn, Drawn::Transition { .. }) => {
                show.playback.pass_change(&deck);
                self.host.drew(index, Some(&CanvasError::Stopped));
                return self.drawn_now(false);
            }
            // What cannot be drawn ahead is drawn in the frame, which reports the failure.
            Err(_) => false,
        };
        if !waits {
            if !follows {
                show.playback.change_drawn();
            }
            return Some(drawn);
        }
        if !follows {
            show.playback.wait_for_slide(true);
        }
        let landed = gone_over.iter().rposition(|d| match playing_of(d) {
            Some((over, playing)) if over != index && over < deck.slides.len() => {
                let (page, played) = self.canvas.split();
                let scene = PlayedScene::new(playing, played);
                Canvas::new(SlideDrawer::new(&deck, &options), over)
                    .zoom(Zoom::Fit)
                    .scene(&scene)
                    .ahead()
                    .rest_drawn(ctx, rect, page)
            }
            _ => false,
        });
        let landed = landed.and_then(|at| gone_over.drain(..=at).next_back());
        let waited = gone_over
            .last()
            .is_some_and(|d| matches!(d, Drawn::Step { index: at, .. } if *at == index));
        if matches!(drawn, Drawn::Step { .. }) && !waited {
            gone_over.push(drawn);
            // No more pictures than the threads draw at once land after the show went on.
            if gone_over.len() > DRAWERS {
                gone_over.remove(0);
            }
        }
        show.waited_for.insert(window, gone_over);
        if landed.is_some() {
            return landed;
        }
        // A build may have taken away the slide that stays.
        stays.filter(|d| match d {
            Drawn::Step { index, .. } => *index < deck.slides.len(),
            Drawn::Transition { index, from, .. } => {
                *index < deck.slides.len() && from.is_none_or(|f| f < deck.slides.len())
            }
            Drawn::End => true,
        })
    }

    /// Draws ahead what the next press shows first when it moves to another slide
    /// ([`Playback::ahead`]), as much as [`super::ShowOptions::ahead`] lets a frame draw, and asks for
    /// another frame while some are left; the press then draws only what changed since. Where
    /// drawing threads run, it is drawn there from the moment the slide comes on, while its
    /// transition and steps play, and asked for once a step; without them, only while the
    /// show stands still, after it has stood still a moment, so a frame that moves is not
    /// slowed.
    fn prepare_ahead(&mut self, ctx: &Context, rect: Rect) {
        let threads = self.canvas.cache().source().is_some();
        let (Some(session), Some(show), Some(Ok(fonts))) = (
            self.shown,
            self.show.as_mut(),
            self.shown.and_then(Shown::deck_fonts),
        ) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let deck = Arc::clone(&built.deck);
        let now = ctx.input(|i| i.time);
        if !threads && show.playback.wait(&deck).is_some() {
            show.still_since = None;
            return;
        }
        // A press that moved the show starts the stillness again: the frame it shows is not
        // slowed by drawing ahead either.
        let here = match *show.playback.position() {
            Position::Step { slide, step, .. } => (slide, step),
            Position::Transition { slide, .. } => (slide, 0),
            Position::End => return,
        };
        // What waits to come on has the drawing threads to itself.
        let window = ctx.viewport_id();
        if show.drew_ahead(window, here, rect.size()) || show.playback.waits() {
            return;
        }
        let ahead = show.playback.ahead(&deck);
        if ahead.is_empty() {
            return;
        }
        if !threads {
            if show.still_since.is_none_or(|(_, at)| at != here) {
                show.still_since = Some((now, here));
            }
            let since = show.still_since.as_ref().map_or(now, |(t, _)| *t);
            let quiet = f64::from(AHEAD_AFTER_MS) / 1000.0;
            if now - since < quiet {
                ctx.request_repaint_after(Duration::from_secs_f64(quiet - (now - since)));
                return;
            }
        }
        let options = fonts.options();
        let mut failed = None;
        let mut all = true;
        for drawn in ahead {
            let Some((index, playing)) = playing_of(&drawn) else {
                continue;
            };
            let (page, played) = self.canvas.split();
            let scene = PlayedScene::new(playing, played);
            let prepared = Canvas::new(SlideDrawer::new(&deck, &options), index)
                .zoom(Zoom::Fit)
                .scene(&scene)
                .ahead()
                .prepared(ctx, rect, page, self.opts.ahead);
            match prepared {
                Ok(Prepared::Ready) => {}
                // A scene refused for want of room is asked for again in later frames, once
                // a place lets go of what it holds.
                Ok(Prepared::Waiting | Prepared::Refused) => all = false,
                Ok(Prepared::More) => {
                    all = false;
                    ask_next_frame(ctx);
                    break;
                }
                Err(e) => {
                    failed = Some((index, e));
                    break;
                }
            }
        }
        // Everything drawn ahead for this step is not asked for again until the show moves.
        if let Some(show) = self.show.as_mut() {
            if all && failed.is_none() {
                show.ahead_drawn.insert(window, (here, rect.size()));
            } else {
                show.ahead_drawn.remove(&window);
            }
        }
        // A slide that cannot be drawn ahead is reported as its drawing failing.
        if let Some((index, e)) = failed {
            self.host.drew(index, Some(&e));
        }
    }

    /// What the show draws now, or what it shows as coming next.
    pub(crate) fn drawn_now(&mut self, next: bool) -> Option<Drawn> {
        let (session, show) = (self.shown?, self.show.as_mut()?);
        let deck = &session.built()?.deck;
        Some(match next {
            false => show.playback.drawn(deck),
            true => show.playback.preview(deck),
        })
    }

    /// Draws `drawn` fitted to the space `ui` has, and on the show's own slide (`main`, not a
    /// preview) the places of its trigger shapes; when it was pressed, the element under the
    /// press.
    pub(crate) fn draw_played(
        &mut self,
        ui: &mut Ui,
        drawn: Drawn,
        main: bool,
    ) -> Option<Option<NodeKey>> {
        let index = match &drawn {
            Drawn::Step { index, .. } | Drawn::Transition { index, .. } => *index,
            Drawn::End => return self.end_screen(ui).then_some(None),
        };
        // Whether it is the slide the show stands on, whose triggers, media and ink it has,
        // rather than one that stays while that slide waits to be drawn (`Self::ready_or_last`).
        let current = main && self.showing() == Some(index);
        let triggers = match current {
            true => self.trigger_shapes(),
            false => Vec::new(),
        };
        let (Some(session), Some(Ok(fonts))) = (self.shown, self.shown.and_then(Shown::deck_fonts))
        else {
            return None;
        };
        // The build's deck and the fonts are shared copies, so the status line can be told how
        // the drawing went while they are in use. A slide whose ink is replayed is drawn
        // without it.
        let built = Arc::clone(&session.built()?.deck);
        let deck = self.replay_deck(&built, index);
        let fonts = fonts.clone();
        let options = fonts.options();
        let (_, playing) = playing_of(&drawn)?;
        // The slide shown is named and read to a screen reader; the presenter view's next
        // slide is a preview and is not.
        let label = self.l10n.text_with(
            VIEWER_SLIDES_SHOWN,
            &Args::new().number("number", (index + 1) as f64),
        );
        // The animated GIFs of the show's own slide stand at the time it has been shown.
        if current && let Some(show) = self.show.as_ref() {
            let since = show.playback.slide_ms();
            self.canvas.played_mut().set_since(since);
        }
        // The slide shown is drawn magnified when the show is zoomed, drawn again at that size
        // so it stays sharp, within the space it is given.
        let space = Rect::from_min_size(ui.cursor().min, ui.available_size());
        let (fitted, place) = match main {
            true => self.zoomed_place(space, self.slide_ratio_known()),
            false => (space, space),
        };
        let (page, played) = self.canvas.split();
        let scene = PlayedScene::new(playing, played);
        let unshown = unshown_words(self.l10n);
        let canvas = Canvas::new(SlideDrawer::new(&deck, &options), index)
            .zoom(Zoom::Fit)
            .scene(&scene)
            .unshown(unshown_mark(self.look, ui.ctx(), unshown.as_str()))
            .ahead_from(shown_source(&deck, &built, &fonts));
        let canvas = match main {
            true => canvas.label(label.as_str()).reading(self.prefs.announce),
            false => canvas,
        };
        let out = if place == fitted {
            canvas.show(ui, page)
        } else {
            let mut zoomed = ui.new_child(UiBuilder::new().max_rect(place));
            zoomed.set_clip_rect(space.intersect(ui.clip_rect()));
            let out = canvas.show(&mut zoomed, page);
            ui.allocate_rect(space, Sense::hover());
            out
        };
        if main && let Some(show) = self.show.as_mut() {
            show.fitted.insert(ui.ctx().viewport_id(), fitted);
            // Where the slide's media and cameo shapes stand, for the media host and the
            // media controls.
            if current && let (Drawn::Step { timeline, .. }, Some(t)) = (&drawn, out.transform) {
                let spids: Vec<String> = show
                    .playback
                    .sound()
                    .map(|s| {
                        s.media
                            .keys()
                            .cloned()
                            .chain(s.cameos.iter().cloned())
                            .collect()
                    })
                    .unwrap_or_default();
                for spid in spids {
                    if let Some(rect) = shape_rect(timeline, &t, &spid) {
                        show.media_rects.insert(spid, rect);
                    }
                }
            }
        }
        self.host.drew(index, out.error.as_ref());
        if main {
            let waiting_fonts = matches!(
                &out.error,
                Some(CanvasError::Render(RenderError::Waiting(_)))
            );
            if let Drawn::Step { at, .. } = &drawn {
                let fonts = self.host.asks_for_fonts(out.error.as_ref());
                self.answers
                    .push(ShowAnswer::Frameless(FramelessEvent::Drawn {
                        slide: index,
                        step: Some(at.step),
                        drawing: out.waiting || out.standing || waiting_fonts,
                        ok: out.error.is_none(),
                        fonts,
                    }));
            }
            if let Some(slide) = built.slides.get(index) {
                self.host.drew_without(index, &slide.key, &scene.skipped());
            }
        }
        // A slide that cannot be drawn stands as the normal view's card on the show's black,
        // and the show moves past it as past any slide (viewer.md 「빌드와 오류」).
        if let (Some(CanvasError::Render(RenderError::Waiting(groups))), Some(t)) =
            (&out.error, out.transform)
        {
            // A slide waiting for its fonts says so on the show's black (viewer.md 「슬라이드
            // 쇼와 발표자 보기」 받지 않은 글꼴).
            let size = self.canvas.cache().size_ahead(&deck, index);
            let groups = groups.clone();
            self.host
                .waiting_card(ui, t.page_rect(size.into()), index, &groups);
        } else if let (Some(error), Some(t)) = (&out.error, out.transform) {
            let size = self.canvas.cache().size_ahead(&deck, index);
            let title = self.l10n.text_with(
                VIEWER_SLIDES_FAILED_TITLE,
                &Args::new().number("number", index as f64 + 1.0),
            );
            let reason = self.l10n.message(&self.host.failed_reason(error));
            ui.add(FailedPage::new(
                self.look,
                title,
                reason,
                t.page_rect(size.into()),
            ));
        }
        let mut press = pressed_at(ui, &out.response, label.as_str());
        // With a tool on, a press on the slide is the tool's (`super::pen`).
        if main && self.show.is_some() {
            let slide = out.page.unwrap_or(place);
            let stays = built.slides.get(index).filter(|_| !current);
            let stays = stays.map(|s| s.key.as_str());
            self.ink_over_slide(ui, space, fitted, slide, stays);
            if self.tool_takes_presses() {
                press = None;
            }
        }
        // A slide whose picture the drawing threads still draw has no drawing kept yet. Its
        // drawing is laid out here (no raster) only when a press needs it or its trigger
        // shapes take presses; else the pointer over a link waits for it to land.
        let key = deck.slides.get(index).map(|s| s.key.as_str());
        let hears = current
            && self
                .show
                .as_ref()
                .is_some_and(|s| s.playback.follows_pointer());
        let cache = self.canvas.cache();
        let drawn_here = cache.source().is_none()
            || key.is_some_and(|k| cache.kept(k, index).is_some())
            || press.is_some()
            || hears;
        let rest = match drawn_here {
            true => self.canvas.cache_mut().drawn(&deck, index, &options).ok(),
            false => None,
        };
        let (Some(t), Some(rest)) = (out.transform, rest) else {
            return press.map(|_| None);
        };
        // The element under the pointer on the show's own slide, and the one double clicked,
        // for what a pointer starts (`Self::pointer_moved`).
        if hears {
            let pointer = ui
                .ctx()
                .pointer_hover_pos()
                .filter(|p| out.response.rect.contains(*p));
            let over = pointer.and_then(|p| {
                let (x, y) = t.to_page(p);
                rest.element_at(x, y).cloned()
            });
            let double = ui
                .input(|i| i.pointer.button_double_clicked(PointerButton::Primary))
                .then(|| over.clone())
                .flatten();
            if let Some(show) = self.show.as_mut()
                && show.has_pointer(ui.ctx().viewport_id(), pointer.is_some())
            {
                show.pointed = Some((over, double));
            }
        }
        // A shape whose hyperlink highlights is outlined (`highlightClick`, viewer.md 「보기」
        // 미디어): for a press while the button is held on it, for the pointer while it is over it.
        let held = ui.input(|i| i.pointer.primary_down());
        if main
            && let Drawn::Step { timeline, at, .. } = &drawn
            && let Some(show) = self.show.as_mut()
            && let Some(sound) = show.playback.sound()
            && let Some(p) = match held {
                true => ui.ctx().pointer_interact_pos(),
                false => ui.ctx().pointer_hover_pos(),
            }
            .filter(|p| out.response.rect.contains(*p))
        {
            let clicks = sound.clicks.iter().filter(|_| held);
            let lit: BTreeMap<&str, &str> = sound
                .hovers
                .iter()
                .chain(clicks)
                .filter(|(_, link)| link.highlight)
                .filter_map(|(spid, _)| {
                    Some((timeline.targets().get(spid)?.key.as_str(), spid.as_str()))
                })
                .collect();
            if !lit.is_empty() {
                show.links.on(&rest);
                let ground = Ground::of(&rest, timeline, at, t.scale);
                if let Some(key) = show
                    .links
                    .topmost(&ground, lit.keys().copied(), t.to_page(p))
                    && let Some(rect) = shape_rect(timeline, &t, lit[key])
                {
                    ui.add(ClickHighlight::new(rect));
                }
            }
        }
        // A link under the pointer on the slide shown (not the presenter view's next slide): a
        // pointing hand, and a press follows it rather than playing a trigger or stepping on.
        let link = match &drawn {
            Drawn::Step { timeline, at, .. } if main => {
                self.link_under(ui, (&rest, timeline, at), &t, (out.response.rect, press))
            }
            _ => None,
        };
        if let Some(link) = link {
            // The canvas's response reports no hover in view mode, so the hand is set on the
            // context, the pointer already found over the canvas.
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if press.is_some() {
                if let Some(show) = self.show.as_mut() {
                    show.links.press(link);
                }
                return Some(None);
            }
        }
        // Each trigger shape's place, from the box the drawing gives it, on top of the press
        // over the slide: a press there, or Space and Return on its button, is the shape's.
        for (key, name) in &triggers {
            let Some(found) = rest.boxes.iter().find(|b| b.key.as_str() == key) else {
                continue;
            };
            let Some(rect) = found.rect else {
                continue;
            };
            let name = name
                .clone()
                .unwrap_or_else(|| self.l10n.text(VIEWER_SHOW_TRIGGER).as_str().to_owned());
            if ui
                .add(TriggerSpot::new(t.rect_to_screen(rect), name))
                .clicked()
            {
                return Some(Some(found.key.clone()));
            }
        }
        // The press is sensed over the canvas, so the element under it is read here, off the
        // slide at rest where the canvas placed it.
        let at = press?;
        let (x, y) = t.to_page(at);
        Some(rest.element_at(x, y).cloned())
    }

    /// The link a press at the pointer follows on the slide drawn as `rest`, which stands at `at`
    /// of its `timeline`. A link the pointer has just come onto is kept for
    /// [`Self::pointer_moved`], unless a button is held or a tool of the show takes the pointer.
    ///
    /// The canvas in view mode only hovers, so the pointer is read from the context and kept to
    /// the canvas's place `on`. A finger lifted off the slide leaves no pointer there: its press
    /// is where it was made, at `press`.
    fn link_under(
        &mut self,
        ui: &Ui,
        (rest, timeline, at): (&Arc<DrawnSlide>, &SlideTimeline, &At),
        t: &PageTransform,
        (on, press): (Rect, Option<Pos2>),
    ) -> Option<Pressed> {
        let pointer = ui.ctx().pointer_hover_pos().filter(|p| on.contains(*p));
        let finger = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Touch { .. })));
        let busy = self.tool_takes_presses() || ui.input(|i| i.pointer.any_down());
        let show = self.show.as_mut()?;
        let found = match pointer.or(press.filter(|_| finger)) {
            Some(p) if show.links.on(rest) => {
                let ground = Ground::of(rest, timeline, at, t.scale);
                show.links.at(&ground, t.to_page(p), finger)
            }
            _ => Found::default(),
        };
        if show.has_pointer(ui.ctx().viewport_id(), pointer.is_some()) {
            let hovered = show.links.pointer_on(pointer, rest.index, &found);
            show.hovered = hovered.filter(|_| !busy);
        }
        found.press
    }

    /// The trigger shapes of the slide the show stands on, with their names.
    fn trigger_shapes(&mut self) -> Vec<(String, Option<String>)> {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return Vec::new();
        };
        session
            .built()
            .map(|built| show.playback.triggers(&built.deck))
            .unwrap_or_default()
    }

    /// A press on the show: on a link the link is followed (a slide of the presentation by the
    /// show, anything else by the app, [`ShowAnswer::Link`]); on a shape that starts one of the
    /// slide's trigger sequences the sequence plays where the app's command table gives shape
    /// presses 「트리거 재생」, and a shape whose sequence waits for a double click keeps the
    /// press; anywhere else the command the table gives a press, 「다음」.
    pub(crate) fn show_pressed(&mut self, ctx: &Context, on: Option<&NodeKey>) {
        // A press while the ink replays ends the replay and goes no further.
        if self.replay.take().is_some() {
            ctx.request_repaint();
            return;
        }
        let pressed = self.show.as_mut().and_then(|s| s.links.take_pressed());
        if let Some(pressed) = pressed {
            self.clicked("link", on);
            // The link's own sound starts first and plays on across the move.
            if let Some(key) = &pressed.on {
                self.media_pressed(key);
            }
            self.follow_link(&pressed.link);
            return;
        }
        if let Some(key) = on
            && self.is_trigger(key)
            && (self.shape_pressed(key) || self.waits_double_click(key))
        {
            self.clicked("trigger", on);
            return;
        }
        // A node that starts or ends with a press on the shape leaves the press to the show.
        if let Some(key) = on
            && self.rows.shape_press
        {
            self.press_heard(key);
        }
        // A hyperlink's sound and a media object's play and pause, which no trigger took.
        if let Some(key) = on
            && self.media_pressed(key)
        {
            self.clicked("media", on);
            ctx.request_repaint();
            return;
        }
        self.clicked("next", on);
        if let Some(press) = self.rows.press {
            self.answers.push(ShowAnswer::Run(press));
        }
    }

    /// Follows `link`, pressed in a show: a move through the show is the show's; any other link
    /// is the app's.
    fn follow_link(&mut self, link: &Link) {
        match link {
            Link::Internal(jump) if !link.runs_code() => self.jump(*jump),
            _ => self.answers.push(ShowAnswer::Link(link.clone())),
        }
    }

    /// Moves the show as a link to a slide asks.
    pub fn jump(&mut self, jump: Jump) {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        show.playback.follow(&built.deck, jump, None);
        if let Some(i) = show.playback.slide() {
            *self.slide = i;
        }
    }

    /// A press on the trigger shape `key` where the app's command table gives shape presses
    /// 「트리거 재생」: plays its sequence, and says whether it played.
    fn shape_pressed(&mut self, key: &NodeKey) -> bool {
        if !self.rows.shape_press {
            return false;
        }
        if let Some(show) = self.show.as_mut() {
            show.trigger_press = Some(key.clone());
        }
        let played = self.play_trigger();
        if let Some(show) = self.show.as_mut() {
            show.trigger_press = None;
        }
        played
    }

    /// Tells the host what a press on the show did, in a frameless viewer.
    fn clicked(&mut self, action: &'static str, on: Option<&NodeKey>) {
        if self.opts.frameless {
            self.answers
                .push(ShowAnswer::Frameless(FramelessEvent::Clicked {
                    action,
                    key: key_text(on),
                }));
        }
    }

    /// A press on `key` for its hyperlink's sound or its media's play and pause; whether it
    /// did something.
    fn media_pressed(&mut self, key: &NodeKey) -> bool {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return false;
        };
        session
            .built()
            .is_some_and(|built| show.playback.media_press(&built.deck, key))
    }

    /// Delivers a press on `key` to the slide shown and says what it did there.
    fn press_heard(&mut self, key: &NodeKey) -> Heard {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return Heard::No;
        };
        session
            .built()
            .map_or(Heard::No, |built| show.playback.press(&built.deck, key))
    }

    /// Whether a sequence of the slide shown starts on a double click on `key`: a single press
    /// there is the first half of one and does not step the show on.
    fn waits_double_click(&mut self, key: &NodeKey) -> bool {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return false;
        };
        session.built().is_some_and(|built| {
            show.playback
                .awaits(&built.deck, key, &TriggerEvent::DoubleClick)
        })
    }

    /// Whether `key` is a shape of the slide shown whose press starts a trigger sequence.
    fn is_trigger(&mut self, key: &NodeKey) -> bool {
        let (Some(session), Some(show)) = (self.shown, self.show.as_mut()) else {
            return false;
        };
        session.built().is_some_and(|built| {
            show.playback
                .triggers(&built.deck)
                .iter()
                .any(|(k, _)| k == key.as_str())
        })
    }

    /// 「트리거 재생」: plays the trigger sequence of the shape the press landed on, and says
    /// whether it played.
    pub fn play_trigger(&mut self) -> bool {
        let key = self.show.as_ref().and_then(|s| s.trigger_press.clone());
        key.is_some_and(|key| self.press_heard(&key) == Heard::Taken)
    }

    /// The end screen, and whether it was pressed.
    fn end_screen(&self, ui: &mut Ui) -> bool {
        // A touch screen ends the show by a press anywhere (viewer.md 「뷰어 태블릿 · 슬라이드 쇼 끝」).
        let ended = self.l10n.text(match self.form.touch() {
            true => VIEWER_SHOW_ENDED__TOUCH,
            false => VIEWER_SHOW_ENDED,
        });
        let response = ui.add(EndScreen::new(ended.clone()));
        pressed(ui, &response, ended.as_str())
    }
}

/// Whether the primary button pressed what `response` covers. The canvas in view mode only
/// hovers, so the press is sensed over its place, a button named `name` to a screen reader.
fn pressed(ui: &Ui, response: &Response, name: &str) -> bool {
    pressed_at(ui, response, name).is_some()
}

/// Where the primary button pressed what `response` covers, if it did; the place pressed is a
/// button named `name`.
fn pressed_at(ui: &Ui, response: &Response, name: &str) -> Option<Pos2> {
    let press = ui.interact(response.rect, response.id.with("press"), Sense::click());
    let name = name.to_owned();
    press.widget_info(move || WidgetInfo::labeled(Role::Button, true, &name));
    if press.clicked() {
        press
            .interact_pointer_pos()
            .or_else(|| press.hover_pos())
            .or(Some(response.rect.center()))
    } else {
        None
    }
}
