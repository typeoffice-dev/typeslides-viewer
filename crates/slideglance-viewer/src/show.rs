//! A show: the slide show on the whole screen, the reading view in the window and the
//! presenter view, all playing the slides the deck's show plays, as PowerPoint's do, to a
//! black end screen after the last.
//!
//! 「다음」 and 「이전」 step through a slide's click steps before they go to another slide; the
//! steps' animations, the transitions between slides, the deck's timings, its loop and kiosk
//! settings and its trigger sequences play by egui's input time through the one playback
//! ([`slideglance_panels::show::play`]), and the canvas draws each position it answers. A frame is asked for only
//! while something moves or when the next change is due, so a show standing still draws
//! nothing. The presenter view's clock counts from the show's first frame by the same input
//! time, so no clock is read on the drawing path. The keys and the press that step a show are
//! the command table's ([`crate::commands`]).

use slideglance_panels::keys::VIEWER_SLIDE_POSITION;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use crate::ink_edit::Picked;
use crate::show_bars::{Bar, BarDrag};
use crate::show_pen::starting_ink;
use egui::{
    Context, CursorIcon, PointerButton, Popup, Pos2, Rect, Response, Role, Sense, Ui, UiBuilder,
    Vec2, WidgetInfo, vec2,
};
use slideglance_canvas::{AheadLimits, Canvas, CanvasError, Playing, Prepared, Zoom};
use slideglance_draw::NodeKey;
use slideglance_l10n::ScreenText;
use slideglance_l10n::{Args, Message};
use slideglance_look::gesture::SwipeReader;
use slideglance_look::tokens::show::READING_BAR_HEIGHT;
use slideglance_look::wheel::{Pages, Turn, WheelPager};
use slideglance_look::widgets::{Label, Surface, Tone, WindowLayout};
use slideglance_panels::Shown;
use slideglance_panels::show::strokes::{ShowInk, Tool};
use slideglance_panels::show::tools::ToolsShown;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_playback::Cues;
use slideglance_playback::{
    Input, PlayerCommand, PlayerId, Position, ShowSettings, TriggerAt, TriggerEvent,
};
use slideglance_render::{RenderError, notes_text, slide_size};

use crate::commands::Command;
use crate::components::{
    ClickHighlight, EndScreen, FailedSlide, Place, ShowToolButton, ShowTools, TriggerSpot,
};
use crate::frameless::{DrawnAt, FrameEvent, ShowClick, ShowEnd};
use crate::keys::{
    VIEWER_SHOW_AT_END, VIEWER_SHOW_ENDED, VIEWER_SHOW_ENDED__TOUCH, VIEWER_SHOW_TRIGGER,
    VIEWER_SLIDE_FAILED, VIEWER_SLIDES_FAILED_TITLE, VIEWER_SLIDES_SHOWN,
};
use crate::media::{HostCommand, shape_rect};
use crate::presenter::Presenting;
use crate::settings::ToolsBar;
use crate::{View, Viewer, reason};
use slideglance_panels::show::play::{Drawn, Playback};

/// A show in progress.
#[derive(Clone, Debug)]
pub(crate) struct Show {
    /// Where the show stands and what moves it.
    pub(crate) playback: Playback,
    /// The view to go back to when the show ends.
    from: View,
    /// How long the presenter view's timer has counted as of the show's last frame, in
    /// seconds.
    elapsed: f64,
    /// The presenter view's timer, notes size and screens.
    pub(crate) presenting: Presenting,
    /// The slide the presenter view's strip last scrolled to.
    pub(crate) strip_at: Option<usize>,
    /// Whether the show tools bar shows, and until when.
    pub(crate) tools: ToolsShown,
    /// A toolbar's grip being dragged, and where the bar would stand dropped now.
    pub(crate) bar_drag: Option<BarDrag>,
    /// The finger a swipe is read from.
    swipes: SwipeReader,
    /// The wheel notches that turn the show.
    wheel: WheelPager,
    /// egui's input time since which nothing has moved or been due, in seconds, and the slide
    /// and step the show stood at then; `None` while something moves or is due.
    still_since: Option<(f64, (usize, usize))>,
    /// The step the show's own slide last drew, which stays on the screen while a transition
    /// from it waits for its slides to be drawn.
    last_step: Option<Drawn>,
    /// The slide and step whose next press is drawn ahead whole, and the size it is drawn at.
    ahead_drawn: Option<((usize, usize), Vec2)>,
    /// What the pointer did on the show's own slide in the frame just drawn: the element it
    /// stands on, and the element it double clicked; `None` before the slide is drawn.
    pointed: Option<(Option<NodeKey>, Option<NodeKey>)>,
    /// The pen, the laser, the zoom, the blank screens, the grid and the digits typed
    /// ([`crate::show_pen`]).
    pub(crate) ink: ShowInk,
    /// Where the slide shown stood fitted to its space in the last frame, unzoomed.
    pub(crate) fitted: Option<Rect>,
    /// Where each media and cameo shape of the slide shown stood on the screen in the last
    /// frame, by `p:cNvPr@id`.
    pub(crate) media_rects: BTreeMap<String, Rect>,
    /// The place last handed to the media host for each video playing.
    pub(crate) media_placed: BTreeMap<PlayerId, Option<Rect>>,
    /// The camera feeds handed to the media host, by slide and cameo shape.
    pub(crate) cameras: BTreeMap<(usize, String), Rect>,
    /// Whether the show draws media controls (`p14:showMediaCtrls`).
    pub(crate) media_controls: bool,
    /// The media whose controls the pointer stood on in the last frame.
    pub(crate) media_bar: Option<PlayerId>,
    /// The caption tracks read, by deck path.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) cues: BTreeMap<String, Cues>,
}

/// How much a still frame of the show draws ahead unless the host says otherwise
/// ([`Viewer::set_ahead`]): one layer of a played slide, laying slides out first.
pub(crate) const AHEAD: AheadLimits = AheadLimits {
    layers: 1,
    lay_out: true,
    pixels: None,
};

/// How long the show stands still before it draws ahead, in ms.
const AHEAD_AFTER_MS: u32 = 150;

/// The slide `drawn` shows and how the canvas plays it; `None` for the end screen.
fn playing_of(drawn: &Drawn) -> Option<(usize, Playing<'_>)> {
    match drawn {
        Drawn::Step {
            index,
            timeline,
            at,
        } => Some((*index, Playing::Step { timeline, at })),
        Drawn::Transition {
            index,
            timeline,
            from,
            from_timeline,
            t,
        } => Some((
            *index,
            Playing::Transition {
                from: *from,
                from_timeline,
                timeline,
                t: *t,
            },
        )),
        Drawn::End => None,
    }
}

/// `seconds` as minutes and seconds, `mm:ss`, or `h:mm:ss` from an hour on.
#[must_use]
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    match s / 3600 {
        0 => format!("{:02}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", (s / 60) % 60, s % 60),
    }
}

impl Viewer {
    /// Shows the deck in `view`. A show starts on the slide shown, or on the first slide after
    /// it the show plays, and goes back to the view it started from when it ends.
    pub fn set_view(&mut self, view: View) {
        if view == self.view {
            return;
        }
        if self.view.is_show() {
            self.end_show();
        }
        if view.is_show() {
            let reduced = self.reduced_motion();
            let hidden_shown = self.settings.show_hidden;
            let playback = self.deck().map(|deck| {
                (
                    Playback::new(deck, self.deck_view.slide, reduced, hidden_shown),
                    starting_ink(deck, self.deck_view.slide, &self.settings),
                    ShowSettings::of(deck).media_controls(),
                )
            });
            let presenting = self.presenting();
            if let Some((playback, ink, media_controls)) = playback {
                if let Some(i) = playback.slide() {
                    self.deck_view.slide = i;
                }
                self.show = Some(Show {
                    playback,
                    from: self.view,
                    elapsed: 0.0,
                    presenting,
                    strip_at: None,
                    tools: ToolsShown::default(),
                    bar_drag: None,
                    swipes: SwipeReader::default(),
                    wheel: WheelPager::default(),
                    still_since: None,
                    last_step: None,
                    ahead_drawn: None,
                    pointed: None,
                    ink,
                    fitted: None,
                    media_rects: BTreeMap::new(),
                    media_placed: BTreeMap::new(),
                    cameras: BTreeMap::new(),
                    media_controls,
                    media_bar: None,
                    #[cfg(not(target_arch = "wasm32"))]
                    cues: BTreeMap::new(),
                });
            }
        }
        if view != View::Normal {
            self.draw_off();
        }
        self.view = view;
        self.remember_view();
        self.mark_hits();
    }

    /// Sets how much a still frame of the show draws ahead: a host whose frames share one thread
    /// with the drawing keeps it to rasters it can make within a frame.
    pub fn set_ahead(&mut self, ahead: AheadLimits) {
        self.ahead = ahead;
    }

    /// Ends the show and goes back to the view it started from, on the slide it showed last;
    /// a show that drew ink first asks whether to keep it (viewer.md 「잉크 저장」).
    pub fn end_show(&mut self) {
        // Why it ends is told by the cause at hand: a question about the ink may come between.
        if self.frame.on && self.frame.end_reason.is_none() && self.show.is_some() {
            self.frame.end_reason = Some(match self.show_position() {
                Some(Position::End) => ShowEnd::End,
                _ if self.frame.api => ShowEnd::Api,
                _ => ShowEnd::Escape,
            });
        }
        if self.ask_keep_ink() {
            return;
        }
        self.finish_show();
    }

    /// Ends the show at once, its ink kept or dropped already.
    pub(crate) fn finish_show(&mut self) {
        if self.frame.on && self.show.is_some() {
            let reason = self.frame.end_reason.take().unwrap_or(ShowEnd::Escape);
            self.frame.push(FrameEvent::ShowEnded(reason));
        }
        if let Some(mut show) = self.show.take() {
            // The show's pictures are its own: the view it returns to draws at its size.
            let keep = self
                .deck()
                .and_then(|deck| deck.slides.get(show.playback.slide().unwrap_or(0)))
                .map_or_else(String::new, |slide| slide.key.clone());
            self.deck_view.canvas.release_show(&keep);
            // What the show plays stops with it.
            show.playback.end_media();
            if let Some(host) = &self.media_host {
                for command in show.playback.media_commands() {
                    if let PlayerCommand::Stop { id } = command {
                        host.command(HostCommand::Stop { id });
                    }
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
            self.view = show.from;
            self.mark_hits();
        }
        self.ink
            .picked
            .retain(|p| !matches!(p, Picked::Show { .. }));
        self.ink.dragging = None;
    }

    /// The slide the show stands on, or comes into, `None` on its end screen; `None` with no
    /// show.
    #[must_use]
    pub fn showing(&self) -> Option<usize> {
        self.show.as_ref()?.playback.slide()
    }

    /// Where the show stands in the deck's show plan.
    #[must_use]
    pub fn show_position(&self) -> Option<&Position> {
        Some(self.show.as_ref()?.playback.position())
    }

    /// The trigger sequences played on the slide the show stands on, in the order they were
    /// started; `None` with no show.
    #[must_use]
    pub fn show_triggers(&self) -> Option<&[TriggerAt]> {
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
    pub(crate) fn forget_ahead(&mut self) {
        if let Some(show) = &mut self.show {
            show.ahead_drawn = None;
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
        let notes = deck.slides.get(self.deck_view.slide)?.notes.as_ref()?;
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
        self.show_input(input);
        self.end_unless_black();
    }

    /// Shows the first slide of the show, or the last.
    pub(crate) fn step_to_end(&mut self, last: bool) {
        let Some(show) = &self.show else {
            return;
        };
        let order = show.playback.plan().order();
        let at = if last { order.last() } else { order.first() };
        if let Some(&i) = at {
            self.show_input(Input::Go(i));
        }
    }

    /// Goes to the slide at deck index `index`, a hidden one too.
    pub(crate) fn show_input_go(&mut self, index: usize) {
        self.show_input(Input::Go(index));
    }

    /// Moves the show by `input` and shows the slide it stands on.
    pub(crate) fn show_input(&mut self, input: Input) {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        show.playback.input(&built.deck, input, None);
        if let Some(i) = show.playback.slide() {
            self.deck_view.slide = i;
        }
    }

    /// After a build that redrew the slides `changed`, or every slide: the show reads their
    /// timing again and stays on the step it stands on, on its end screen when the slide is
    /// gone.
    pub(crate) fn show_edited(&mut self, all: bool, changed: &BTreeSet<String>) {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        show.playback.edited(&built.deck, all, changed);
        // What was drawn ahead of the edit is drawn again.
        show.ahead_drawn = None;
        if let Some(i) = show.playback.slide() {
            self.deck_view.slide = i;
        }
    }

    /// Moves a show to this frame's input time, before the frame's keys move it.
    pub(crate) fn show_tick(&mut self, ctx: &Context) {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        show.playback.tick(&built.deck, now);
        if let Some(i) = show.playback.slide() {
            self.deck_view.slide = i;
        }
    }

    /// Draws each step at its end and no transition from now on, or plays them again.
    pub(crate) fn show_motion(&mut self) {
        let reduced = self.reduced_motion();
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return;
        };
        if let Some(built) = session.built() {
            show.playback.set_reduced(&built.deck, reduced);
        }
    }

    /// Plays the hidden slides in the show from now on, or leaves them out, as the setting
    /// says (「숨긴 슬라이드 표시」).
    pub(crate) fn show_hidden_slides(&mut self) {
        let shown = self.settings.show_hidden;
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return;
        };
        if let Some(built) = session.built() {
            show.playback.set_hidden_shown(&built.deck, shown);
        }
    }

    /// Asks for the frame the show next changes at: the next one while something moves, one
    /// at the time the next step or slide is due, none while the show stands still.
    fn ask_frame(&mut self, ctx: &Context) {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        match show.playback.due(&built.deck) {
            Some(0) => ctx.request_repaint(),
            Some(ms) => ctx.request_repaint_after(Duration::from_millis(u64::from(ms))),
            None => {}
        }
        // An animated GIF of the slide shown draws its next frame when it is due.
        if let Some(ms) = self.deck_view.canvas.played().next_gif() {
            ctx.request_repaint_after(Duration::from_millis(ms.max(1)));
        }
    }

    /// The view of a show in progress.
    pub(crate) fn show_view(&mut self, ui: &mut Ui) {
        // The all-slides grid owns the fingers and the wheel while it is open: they scroll its
        // rows, and only a press on a slide or a key leaves it. The readers still read the
        // frame's events, so a finger or a notch that started over the grid turns nothing once
        // it closes.
        let grid = self.show.as_ref().is_some_and(|s| s.ink.grid);
        // A finger swiped left is 「다음」 and right is 「이전」 in the show and the reading view
        // (viewer.md 「터치 제스처」), through the command table as a key is.
        let swiped = match (&mut self.show, self.view) {
            (Some(show), View::Show | View::Reading) => {
                ui.input(|i| show.swipes.read(&i.events, i.viewport_rect()))
            }
            _ => None,
        };
        if let Some(swipe) = swiped.filter(|_| !grid) {
            self.swiped(ui.ctx(), swipe);
        }
        // A wheel notch either way turns the show as PowerPoint's does: down or right is
        // 「다음」, up or left 「이전」 (viewer.md 「스크롤로 슬라이드 넘기기」).
        let turns = match (&mut self.show, self.view) {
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
            let command = match turn {
                Turn::Next => Command::Next,
                Turn::Previous => Command::Previous,
            };
            self.defer(command);
        }
        let now = ui.input(|i| i.time);
        let starts = self.settings.timer_starts;
        // What the tools held for a slide ends when the show leaves it, by a step, a link, a
        // timing or a jump.
        let at = self.showing();
        if let Some(show) = &mut self.show {
            show.ink.follow(at);
        }
        self.show_gestures(ui.ctx());
        // The steps the input above asked for move the show before it draws.
        self.run_deferred(ui.ctx());
        if let Some(show) = &mut self.show {
            show.presenting.frame(now, starts);
            show.elapsed = show.presenting.timer.map_or(0.0, |t| t.elapsed(now));
            ui.input(|i| show.tools.read(&i.events, i.viewport_rect(), now));
        }
        // With 「검은 화면으로 끝내기」 off a show ends where it would show its end screen.
        if self.end_unless_black() {
            ui.ctx().request_repaint();
            return;
        }
        if let Some(show) = &mut self.show {
            show.media_rects.clear();
        }
        match self.view {
            View::Presenter => self.presenter_screens(ui),
            View::Reading | View::Show if self.frame.on => self.frameless_play(ui),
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
        self.run_deferred(ui.ctx());
        self.ask_frame(ui.ctx());
    }

    /// Keeps `command` to run once the show's part that pressed it is drawn.
    pub(crate) fn defer(&mut self, command: Command) {
        self.deferred.push(command);
    }

    /// Runs the commands kept by [`Viewer::defer`], in the order they were pressed.
    pub(crate) fn run_deferred(&mut self, ctx: &Context) {
        for command in std::mem::take(&mut self.deferred) {
            self.run(ctx, command);
        }
    }

    /// Ends the show when it stands on its end screen and 「검은 화면으로 끝내기」 is off, and
    /// says whether it ended.
    fn end_unless_black(&mut self) -> bool {
        let ended = matches!(self.show_position(), Some(Position::End));
        if ended && !self.settings.end_black {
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
        self.frame.idle = left.is_none();
        if let Some(left) = left {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
        let hide_pointer = self.frame.idle
            && !self.frame.keep_pointer
            && !self.touch_input
            && !self.tool_takes_presses();
        if hide_pointer {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        // A secondary press the tools do not read themselves asks for the menu of more options.
        let reads_secondary = self
            .show_ink()
            .is_some_and(|t| matches!(t.tool, Tool::Zoom | Tool::Select));
        if !reads_secondary
            && ctx.input(|i| i.pointer.button_clicked(PointerButton::Secondary))
            && let Some(at) = ctx.input(|i| i.pointer.latest_pos())
        {
            self.frame.push(FrameEvent::ShowMenu { x: at.x, y: at.y });
        }
        if self.slide_grid(ui) || self.blank_screen(ui) {
            return;
        }
        let mut pressed = None;
        WindowLayout::new(ui, "show").body(Surface::Show, |ui| {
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
        WindowLayout::new(ui, "show").body(Surface::Show, |ui| {
            pressed = self.play_slide(ui);
        });
        let tools = self.show_tools(&ctx, screen);
        let more = self.show_more_at_pointer(ui);
        if let Some(command) = tools.or(more) {
            self.defer(command);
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
    fn show_tools(&mut self, ctx: &Context, screen: Rect) -> Option<Command> {
        let now = ctx.input(|i| i.time);
        // 「쇼 도구 표시」 「표시 안 함」 leaves a pointer without the bars; touch shows them still.
        let never = self.settings.show_tools == ToolsBar::Never && !self.touch_input;
        let left = self.show.as_ref()?.tools.left(now).filter(|_| !never);
        if let Some(left) = left {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
        let bars = self.settings.show_bars;
        let pinned = [bars.controls, bars.ink].iter().any(|b| b.open && b.pinned);
        if left.is_none() && !pinned {
            // The pointer hides with the bars (slideglance_panels::show::tools); a touch screen has none to hide.
            if !self.touch_input && !self.tool_takes_presses() {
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
                    .touch(self.touch_input, slide)
                    .rows(true)
                    .metrics(self.bar_metrics())
                    .show(ctx, |ui| {
                        let mut pressed = None;
                        if self.touch_input {
                            let spec = Command::EndShow.spec();
                            if let Some(icon) = spec.icon {
                                let button = ShowToolButton::new(
                                    &self.look,
                                    icon,
                                    self.l10n.text(spec.label),
                                )
                                .named(true)
                                .metrics(self.bar_metrics())
                                .enabled(self.enabled(Command::EndShow));
                                if ui.add(button).clicked() {
                                    pressed = Some(Command::EndShow);
                                }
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
            && let Some(show) = &mut self.show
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
        if self.form().touch() {
            self.touch_reading(ui);
            return;
        }
        let layout_ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "reading");
        self.title_bar(&layout_ctx, &mut layout);
        let (back, exit) = layout.reading_bar(
            |ui| self.step_controls(ui),
            |ui| {
                self.draw_command(ui, Place::Toolbar, Command::EndShow, None, true)
                    .then_some(Command::EndShow)
            },
        );
        let ctx = layout_ctx;
        for command in [back, exit].into_iter().flatten() {
            self.defer(command);
        }
        let mut pressed = None;
        layout.body(Surface::Show, |ui| {
            ui.add_space(READING_BAR_HEIGHT);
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
        layout.body(Surface::Show, |ui| pressed = self.play_slide(ui));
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
                    let normal = Command::Normal.spec();
                    if let Some(icon) = normal.icon {
                        let button =
                            ShowToolButton::new(&self.look, icon, self.l10n.text(normal.label))
                                .named(true);
                        if ui.add(button).clicked() {
                            asked = Some(Command::EndShow);
                        }
                    }
                    self.step_tools(ui).or(asked)
                })
                .inner;
        }
        if let Some(command) = asked {
            self.defer(command);
        } else if let Some(on) = pressed {
            self.show_pressed(&ctx, on.as_ref());
        }
    }

    /// 「이전」, where the show stands and 「다음」 as show tool buttons; the command pressed.
    fn step_tools(&self, ui: &mut Ui) -> Option<Command> {
        let mut pressed = None;
        for command in [Command::Previous, Command::Next] {
            let spec = command.spec();
            let Some(icon) = spec.icon else {
                continue;
            };
            if command == Command::Next {
                ui.add(Label::new(self.position_text()).tone(Tone::Tools));
            }
            let button = ShowToolButton::new(&self.look, icon, self.l10n.text(spec.label))
                .enabled(self.enabled(command));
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
    fn step_controls(&self, ui: &mut Ui) -> Option<Command> {
        let dark = self.view == View::Reading;
        let mut pressed = None;
        if self.draw_command(ui, Place::ToolbarIcon, Command::Previous, None, dark) {
            pressed = Some(Command::Previous);
        }
        let position = self.position_text();
        let tone = if dark { Tone::Dark } else { Tone::Status };
        ui.add(Label::new(position).tone(tone));
        if self.draw_command(ui, Place::ToolbarIcon, Command::Next, None, dark) {
            pressed = Some(Command::Next);
        }
        pressed
    }

    /// The slide's height over its width as the last drawing knew it, 0.75 when unknown.
    pub(crate) fn slide_ratio_known(&self) -> f32 {
        let Some(built) = self.shown.as_ref().and_then(Shown::built) else {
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
        // A change from black waits on black.
        let drawn = self.change_ready(ui.ctx(), rect, drawn)?;
        if let (Drawn::Step { .. }, Some(show)) = (&drawn, &mut self.show) {
            show.last_step = Some(drawn.clone());
        }
        let pressed = self.draw_played(ui, drawn, true);
        self.pointer_moved(ui.ctx());
        self.prepare_ahead(ui.ctx(), rect);
        pressed
    }

    /// Delivers what the pointer did on the show's own slide this frame to the slide's trigger
    /// sequences: moving onto or off a shape, and a double click on one.
    fn pointer_moved(&mut self, ctx: &Context) {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return;
        };
        let Some((over, double)) = show.pointed.take() else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let mut played = show.playback.pointer_on(&built.deck, over.as_ref());
        if let Some(key) = double {
            played |= show
                .playback
                .fire(&built.deck, &key, TriggerEvent::DoubleClick);
        }
        if played {
            ctx.request_repaint();
        }
    }

    /// What the show draws in place of `drawn`, fitted to `rect`: a transition whose slides
    /// are not all drawn yet waits for them, its time held at its start, and the slide it
    /// comes from stays on the screen meanwhile (`None` for a change from black, which waits
    /// on black). The drawing threads draw them and wake the window as they land; without
    /// threads it is drawn in the frame and never waits. A transition that started drawn is
    /// not asked again.
    fn change_ready(&mut self, ctx: &Context, rect: Rect, drawn: Drawn) -> Option<Drawn> {
        let Drawn::Transition { index, from, .. } = &drawn else {
            return Some(drawn);
        };
        if !self.show.as_ref()?.playback.waits() {
            return Some(drawn);
        }
        let (index, from) = (*index, *from);
        let (Some(session), Some(show), Some(Ok(fonts))) = (
            &self.shown,
            &mut self.show,
            self.shown.as_ref().and_then(Shown::deck_fonts),
        ) else {
            return Some(drawn);
        };
        let deck = Arc::clone(&session.built()?.deck);
        let options = fonts.options();
        let (_, playing) = playing_of(&drawn)?;
        let ready = Canvas::new(&deck, index, &options)
            .zoom(Zoom::Fit)
            .playing(playing)
            .ahead()
            .ready(ctx, rect, &mut self.deck_view.canvas);
        let waits = match ready {
            Ok(ready) => !ready,
            // A change whose drawing stopped part way is passed over to its slide, its
            // failure reported: drawing it in the frame would stop the window too.
            Err(CanvasError::Stopped) => {
                show.playback.pass_change(&deck);
                self.drew(index, Some(&CanvasError::Stopped));
                return self.drawn_now(false);
            }
            // A change whose slides cannot be drawn ahead is drawn in the frame, which
            // reports the failure.
            Err(_) => false,
        };
        if !waits {
            show.playback.change_drawn();
            return Some(drawn);
        }
        match (&show.last_step, from) {
            (Some(step @ Drawn::Step { index, .. }), Some(from)) if *index == from => {
                Some(step.clone())
            }
            _ => None,
        }
    }

    /// Draws ahead what the next press shows first when it moves to another slide
    /// ([`Playback::ahead`]), as much as [`Viewer::set_ahead`] lets a frame draw, and asks for
    /// another frame while some are left; the press then draws only what changed since. Where
    /// drawing threads run, it is drawn there from the moment the slide comes on, while its
    /// transition and steps play, and asked for once a step; without them, only while the
    /// show stands still, after it has stood still a moment, so a frame that moves is not
    /// slowed.
    fn prepare_ahead(&mut self, ctx: &Context, rect: Rect) {
        let threads = self.deck_view.canvas.cache().source().is_some();
        let (Some(session), Some(show), Some(Ok(fonts))) = (
            &self.shown,
            &mut self.show,
            self.shown.as_ref().and_then(Shown::deck_fonts),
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
        // A transition waiting for its slides has the drawing threads to itself.
        if show.ahead_drawn == Some((here, rect.size())) || show.playback.waits() {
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
            let prepared = Canvas::new(&deck, index, &options)
                .zoom(Zoom::Fit)
                .playing(playing)
                .ahead()
                .prepared(ctx, rect, &mut self.deck_view.canvas, self.ahead);
            match prepared {
                Ok(Prepared::Ready) => {}
                // A scene refused for want of room is asked for again in later frames, once
                // a place lets go of what it holds.
                Ok(Prepared::Waiting | Prepared::Refused) => all = false,
                Ok(Prepared::More) => {
                    all = false;
                    ctx.request_repaint();
                    break;
                }
                Err(e) => {
                    failed = Some((index, e));
                    break;
                }
            }
        }
        // Everything drawn ahead for this step is not asked for again until the show moves.
        if all
            && failed.is_none()
            && let Some(show) = &mut self.show
        {
            show.ahead_drawn = Some((here, rect.size()));
        }
        // A slide that cannot be drawn ahead is reported as its drawing failing.
        if let Some((index, e)) = failed {
            self.drew(index, Some(&e));
        }
    }

    /// What the show draws now, or what it shows as coming next.
    pub(crate) fn drawn_now(&mut self, next: bool) -> Option<Drawn> {
        let (session, show) = (self.shown.as_ref()?, self.show.as_mut()?);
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
        let triggers = match main {
            true => self.trigger_shapes(),
            false => Vec::new(),
        };
        let index = match &drawn {
            Drawn::Step { index, .. } | Drawn::Transition { index, .. } => *index,
            Drawn::End => return self.end_screen(ui).then_some(None),
        };
        let (Some(session), Some(Ok(fonts))) =
            (&self.shown, self.shown.as_ref().and_then(Shown::deck_fonts))
        else {
            return None;
        };
        // The build's deck and the fonts are shared copies, so the status line can be told how
        // the drawing went while they are in use. A slide whose ink is replayed is drawn
        // without it.
        let deck = self.replay_deck(&session.built()?.deck, index);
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
        if main && let Some(show) = &self.show {
            let since = show.playback.slide_ms();
            self.deck_view.canvas.played_mut().set_since(since);
        }
        let canvas = Canvas::new(&deck, index, &options)
            .zoom(Zoom::Fit)
            .playing(playing)
            .ahead();
        let canvas = match main {
            true => canvas.label(label.as_str()).reading(self.settings.announce),
            false => canvas,
        };
        // The slide shown is drawn magnified when the show is zoomed, drawn again at that size
        // so it stays sharp, within the space it is given.
        let space = Rect::from_min_size(ui.cursor().min, ui.available_size());
        let (fitted, place) = match main {
            true => self.zoomed_place(space, self.slide_ratio_known()),
            false => (space, space),
        };
        let out = if place == fitted {
            canvas.show(ui, &mut self.deck_view.canvas)
        } else {
            let mut zoomed = ui.new_child(UiBuilder::new().max_rect(place));
            zoomed.set_clip_rect(space.intersect(ui.clip_rect()));
            let out = canvas.show(&mut zoomed, &mut self.deck_view.canvas);
            ui.allocate_rect(space, Sense::hover());
            out
        };
        if main && let Some(show) = &mut self.show {
            show.fitted = Some(fitted);
            // Where the slide's media and cameo shapes stand, for the media host and the
            // media controls.
            if let (Drawn::Step { timeline, .. }, Some(t)) = (&drawn, out.transform) {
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
        self.drew(index, out.error.as_ref());
        if main {
            let waiting_fonts = matches!(
                &out.error,
                Some(CanvasError::Render(RenderError::Waiting(_)))
            );
            if let Drawn::Step { at, .. } = &drawn {
                self.frame.note_drawing(
                    DrawnAt {
                        show: true,
                        slide: index,
                        step: Some(at.step),
                    },
                    out.waiting || out.standing || waiting_fonts,
                    out.error.is_none(),
                    self.asks_for_fonts(out.error.as_ref()),
                );
            }
            self.drew_without(index, &out.skipped);
        }
        // A slide that cannot be drawn stands as the normal view's card on the show's black,
        // and the show moves past it as past any slide (viewer.md 「빌드와 오류」).
        if let (Some(CanvasError::Render(RenderError::Waiting(groups))), Some(t)) =
            (&out.error, out.transform)
        {
            // A slide waiting for its fonts says so on the show's black (viewer.md 「슬라이드
            // 쇼와 발표자 보기」 받지 않은 글꼴).
            let size = self.deck_view.canvas.cache().size_ahead(&deck, index);
            let groups = groups.clone();
            self.waiting_card(ui, t.slide_rect(size), index, &groups, false);
        } else if let (Some(error), Some(t)) = (&out.error, out.transform) {
            let size = self.deck_view.canvas.cache().size_ahead(&deck, index);
            let title = self.l10n.text_with(
                VIEWER_SLIDES_FAILED_TITLE,
                &Args::new().number("number", index as f64 + 1.0),
            );
            let reason = self.l10n.message(&reason::canvas_error(error));
            ui.add(FailedSlide::new(
                &self.look,
                title,
                reason,
                t.slide_rect(size),
            ));
        }
        let mut press = pressed_at(ui, &out.response, label.as_str());
        // With a tool on, a press on the slide is the tool's (crate::show_pen).
        if main && self.show_ink().is_some() {
            let slide = out.slide.unwrap_or(place);
            self.ink_over(ui, space, fitted, slide);
            if self.tool_takes_presses() {
                press = None;
            }
        }
        // A slide whose picture the drawing threads still draw has no drawing kept yet. Its
        // drawing is laid out here (no raster) only when a press needs it or its trigger
        // shapes take presses; else the pointer over a link waits for it to land.
        let key = deck.slides.get(index).map(|s| s.key.as_str());
        let hovers = self
            .show
            .as_ref()
            .is_some_and(|s| s.playback.has_hover_sounds());
        let cache = self.deck_view.canvas.cache();
        let drawn_here = cache.source().is_none()
            || key.is_some_and(|k| cache.kept(k, index).is_some())
            || press.is_some()
            || !triggers.is_empty()
            || hovers;
        let rest = match drawn_here {
            true => self
                .deck_view
                .canvas
                .cache_mut()
                .drawn(&deck, index, &options)
                .ok(),
            false => None,
        };
        let (Some(t), Some(rest)) = (out.transform, rest) else {
            return press.map(|_| None);
        };
        // The element under the pointer on the show's own slide, and the one double clicked,
        // for the sequences a pointer starts (`Self::pointer_moved`).
        if main && (!triggers.is_empty() || hovers) {
            let pointer = ui
                .ctx()
                .pointer_hover_pos()
                .filter(|p| out.response.rect.contains(*p));
            let over = pointer.and_then(|p| {
                let (x, y) = t.to_slide(p);
                rest.element_at(x, y).cloned()
            });
            let double = ui
                .input(|i| i.pointer.button_double_clicked(PointerButton::Primary))
                .then(|| over.clone())
                .flatten();
            if let Some(show) = &mut self.show {
                show.pointed = Some((over, double));
            }
        }
        // A shape whose hyperlink highlights its click is outlined while the button is held on
        // it (`highlightClick`, viewer.md 「보기」 미디어).
        if main && ui.input(|i| i.pointer.primary_down()) {
            let held = ui
                .ctx()
                .pointer_interact_pos()
                .filter(|p| out.response.rect.contains(*p))
                .and_then(|p| {
                    let (x, y) = t.to_slide(p);
                    rest.element_at(x, y).cloned()
                });
            if let (Some(key), Some(show)) = (held, &mut self.show)
                && let Some((spid, timeline)) = show.playback.shape_at(&deck, &key)
                && show
                    .playback
                    .sound()
                    .and_then(|s| s.clicks.get(&spid))
                    .is_some_and(|f| f.highlight)
                && let Some(rect) = shape_rect(&timeline, &t, &spid)
            {
                ui.add(ClickHighlight::new(rect));
            }
        }
        // A link under the pointer on the slide shown (not the presenter view's next slide): a
        // pointing hand, and a press follows it rather than playing a trigger or stepping on.
        // The canvas in view mode only hovers, so the pointer is read from the context and kept
        // to the canvas's place.
        let link = match main {
            true => ui
                .ctx()
                .pointer_hover_pos()
                .filter(|p| out.response.rect.contains(*p))
                .and_then(|p| {
                    let (x, y) = t.to_slide(p);
                    self.links.at(&rest, x, y)
                }),
            false => None,
        };
        if let Some(link) = link {
            // The canvas's response reports no hover in view mode, so the hand is set on the
            // context, the pointer already found over the canvas.
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if press.is_some() {
                self.links.press(link);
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
        let (x, y) = t.to_slide(at);
        Some(rest.element_at(x, y).cloned())
    }

    /// The trigger shapes of the slide the show stands on, with their names.
    fn trigger_shapes(&mut self) -> Vec<(String, Option<String>)> {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return Vec::new();
        };
        session
            .built()
            .map(|built| show.playback.triggers(&built.deck))
            .unwrap_or_default()
    }

    /// A press on the show: on a link the link is followed ([`crate::links`]); on a shape that
    /// starts one of the slide's trigger sequences the command table's shape press runs,
    /// 「트리거 재생」, and a shape whose sequence waits for a double click keeps the press;
    /// anywhere else its press, 「다음」.
    pub(crate) fn show_pressed(&mut self, ctx: &Context, on: Option<&NodeKey>) {
        // A press while the ink replays ends the replay and goes no further.
        if self.replay.take().is_some() {
            ctx.request_repaint();
            return;
        }
        if let Some(link) = self.links.take_pressed() {
            self.clicked("link", on);
            self.follow_link(ctx, &link);
            return;
        }
        if let Some(key) = on
            && self.is_trigger(key)
            && (self.shape_pressed(ctx, key) || self.waits_double_click(key))
        {
            self.clicked("trigger", on);
            return;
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
        self.slide_pressed(ctx);
    }

    /// Tells the host what a press on the show did, in a frameless viewer.
    fn clicked(&mut self, action: &'static str, on: Option<&NodeKey>) {
        if self.frame.on {
            self.frame.push(FrameEvent::ShowClicked(ShowClick {
                action,
                key: on.map(|k| k.as_str().to_owned()),
            }));
        }
    }

    /// A press on `key` for its hyperlink's sound or its media's play and pause; whether it
    /// did something.
    fn media_pressed(&mut self, key: &NodeKey) -> bool {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return false;
        };
        session
            .built()
            .is_some_and(|built| show.playback.media_press(&built.deck, key))
    }

    /// Whether a sequence of the slide shown starts on a double click on `key`: a single press
    /// there is the first half of one and does not step the show on.
    fn waits_double_click(&mut self, key: &NodeKey) -> bool {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return false;
        };
        session.built().is_some_and(|built| {
            show.playback
                .awaits(&built.deck, key, &TriggerEvent::DoubleClick)
        })
    }

    /// Whether `key` is a shape of the slide shown whose press starts a trigger sequence.
    fn is_trigger(&mut self, key: &NodeKey) -> bool {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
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
    pub(crate) fn play_trigger(&mut self) -> bool {
        let (Some(key), Some(session), Some(show)) =
            (self.trigger_press.clone(), &self.shown, &mut self.show)
        else {
            return false;
        };
        session
            .built()
            .is_some_and(|built| show.playback.press(&built.deck, &key))
    }

    /// The end screen, and whether it was pressed.
    fn end_screen(&self, ui: &mut Ui) -> bool {
        // A touch screen ends the show by a press anywhere (viewer.md 「뷰어 태블릿 · 슬라이드 쇼 끝」).
        let ended = self.l10n.text(match self.form().touch() {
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

/// What the status line says when the slide `index` could not be drawn.
pub(crate) fn slide_failed(index: usize, error: &CanvasError) -> Message {
    Message::new(
        VIEWER_SLIDE_FAILED,
        Args::new()
            .number("number", index as f64 + 1.0)
            .message("reason", reason::canvas_error(error)),
    )
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn the_clock_reads_minutes_and_seconds_and_hours_from_an_hour_on() {
        assert_eq!(clock(0.0), "00:00");
        assert_eq!(clock(65.9), "01:05");
        assert_eq!(clock(3599.0), "59:59");
        assert_eq!(clock(3600.0 + 62.0), "1:01:02");
        assert_eq!(clock(-3.0), "00:00");
    }
}
