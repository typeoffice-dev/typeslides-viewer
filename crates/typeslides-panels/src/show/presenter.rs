//! The presenter view and the screens a show stands on (viewer.md 「보기」 발표자 보기, 「두
//! 디스플레이」, 「치수」 발표자 보기).
//!
//! With one display the presenter view fills the window; with two or more it fills the display
//! this one is not, and the slide show fills the display 설정 › 슬라이드 쇼 「쇼를 띄울 디스플레이」
//! names (by default one that is not the main display) in a viewport of its own
//! ([`AUDIENCE`]), each borderless on the whole display. 「화면 전환」 swaps the two displays,
//! 「슬라이드 쇼 사용」 leaves the slide show alone on its display: the app's window comes there
//! ([`Handover`]), and the slide show's own stays under it until that one has its first picture
//! there, so the display shows the slide throughout. 「발표자 보기 숨기기」 shows the
//! slide show on this display too until 「발표자 보기 표시」. The displays are what the app tells
//! ([`DisplayHost`]), read when a show starts, in the order the window system lists them, which
//! is the index a viewport's monitor is chosen by.
//!
//! The parts stand where the measured layout puts them on the screen the view fills
//! ([`PresenterLayout`]). The elapsed time is the presenter view's timer ([`Timer`]): it runs
//! from the show's first frame by egui's input time unless 「쇼를 시작하면 타이머 시작」 is off,
//! pauses, resumes and restarts. The time of day is read once when the show starts and counted
//! on by the same input time, so no clock is read while the view draws.
//!
//! Live editing: an edit to the slide shown redraws it in both screens (the presenter view's
//! slide and the slide show, two pictures at two sizes) and its strip preview; an edit to
//! another slide redraws only its strip preview, and the next slide when it is that one. The
//! strip asks the canvas only for the previews it shows.

use typecore_model::ink::TimedTrace;

use super::ink::geometry::slide_height_emu;
use super::ink::kept::{rgb_of, timed_traces};
use std::mem::swap;
use std::sync::Arc;
use std::time::Duration;

use crate::tokens::{presenter as p, show};
use crate::widgets::PresenterLayout;
use egui::{
    Align, Context, Id, Layout, Rect, Response, Ui, UiBuilder, Vec2, ViewportCommand, ViewportId,
    vec2,
};
use typecore_canvas::Ahead;
use typecore_canvas::Need;
use typecore_draw::NodeKey;
use typecore_l10n::Args;
use typecore_look::widgets::{Surface, WindowLayout, scrolled, scrolled_across};
use typeslides_playback::{Input, Position, ShowKind, ShowSetup};

use super::answers::ShowAnswer;
use super::cx::ShowCx;
use super::media_frame::HostCommand;
use super::play::Drawn;
use super::prefs::ShowDisplay;
use super::rows::ShowSlot;
use super::state::{View, clock};
use super::view::ShowStart;
use crate::SlidesShownOf;
use crate::keys::{
    VIEWER_NOTES_EMPTY_MESSAGE, VIEWER_PRESENTER_CLOCK_NAME, VIEWER_PRESENTER_ELAPSED_NAME,
    VIEWER_PRESENTER_END_LABEL, VIEWER_PRESENTER_NEXT_HEADING, VIEWER_PRESENTER_PAUSED,
    VIEWER_PRESENTER_PROGRESS_NAME, VIEWER_SHOW_AT_END, VIEWER_SLIDE_POSITION, VIEWER_SLIDES_SHOWN,
};
use crate::list::shown_in_show;
use crate::widgets::{
    NextEnd, PresenterButton, PresenterLine, PresenterProgress, PresenterText, PresenterTool,
    StripTile,
};
use typecore_panels::shown::Shown;

/// The presenter view's bottom tools, left to right.
const PRESENTER_BOTTOM: [ShowSlot; 5] = [
    ShowSlot::Pen,
    ShowSlot::Laser,
    ShowSlot::SlideZoom,
    ShowSlot::AllSlides,
    ShowSlot::MoreOptions,
];

/// The viewport the slide show stands in beside the presenter view.
pub const AUDIENCE: &str = "typeslides-audience";

/// How many frames of the slide show the app's window draws where the presenter view stood before
/// it goes to the slide show's display: the window system shows a window with its last picture
/// until it has one of its new size, and the audience does not see the presenter view.
const FRAMES_BEFORE_MOVE: u8 = 2;

/// How long the slide show's own window stays on its display once the app's is on its way there,
/// in s: by then that one has drawn the slide there, in a few frames.
const AUDIENCE_STAYS: f64 = 0.5;

/// The app's window coming to the slide show's display after 「슬라이드 쇼 사용」.
#[derive(Clone, Copy, Debug)]
enum Handover {
    /// It has drawn so many frames of the slide show where the presenter view stood.
    Draws(u8),
    /// It is on its way; the slide show's own window stays until this time of egui's input.
    Goes { until: f64 },
}

/// How long the slide show window waits before it asks the presenter view for the keyboard again.
const KEYBOARD_ASK: f64 = 0.25;

/// A display the system has connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayInfo {
    /// Its name, as the system names it.
    pub name: String,
    /// Whether it is the main display (the one with the menu bar).
    pub main: bool,
}

/// What the app tells of the system's displays. The desktop app implements it.
pub trait DisplayHost: Send + Sync {
    /// The displays connected now, in the order the window system lists them: a display's
    /// place in the list is the monitor index a viewport is put on.
    fn displays(&self) -> Vec<DisplayInfo>;
}

/// The two displays a show stands on, by their places in the display list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screens {
    /// The presenter view's.
    pub presenter: usize,
    /// The slide show's.
    pub audience: usize,
}

/// The displays a show stands on with `displays` connected and `chosen` the slide show's
/// display; none with fewer than two. The slide show goes on the display named, while it is
/// connected, else on the first that is not the main one; the presenter view on the main
/// display, or the first other when the show took the main one.
#[must_use]
pub fn screens_for(displays: &[DisplayInfo], chosen: &ShowDisplay) -> Option<Screens> {
    if displays.len() < 2 {
        return None;
    }
    let named = match chosen {
        ShowDisplay::Named(name) => displays.iter().position(|d| &d.name == name),
        ShowDisplay::Main => displays.iter().position(|d| d.main),
        ShowDisplay::Auto => None,
    };
    let audience = named
        .or_else(|| displays.iter().position(|d| !d.main))
        .unwrap_or(1);
    let presenter = displays
        .iter()
        .enumerate()
        .position(|(i, d)| d.main && i != audience)
        .or_else(|| (0..displays.len()).find(|i| *i != audience))?;
    Some(Screens {
        presenter,
        audience,
    })
}

/// The presenter view's timer: how long it has run, by egui's input time, paused or running.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timer {
    /// The seconds counted up to the last pause.
    banked: f64,
    /// egui's input time it runs from, while it runs.
    since: Option<f64>,
}

impl Timer {
    /// A timer at zero, running from `now` when `running`.
    pub fn new(now: f64, running: bool) -> Self {
        Timer {
            banked: 0.0,
            since: running.then_some(now),
        }
    }

    /// The seconds it has counted at `now`.
    pub fn elapsed(&self, now: f64) -> f64 {
        self.banked + self.since.map_or(0.0, |s| (now - s).max(0.0))
    }

    pub fn running(&self) -> bool {
        self.since.is_some()
    }

    pub fn pause(&mut self, now: f64) {
        self.banked = self.elapsed(now);
        self.since = None;
    }

    pub fn resume(&mut self, now: f64) {
        if self.since.is_none() {
            self.since = Some(now);
        }
    }

    /// Back to zero, running on if it ran.
    pub fn restart(&mut self, now: f64) {
        self.banked = 0.0;
        if self.since.is_some() {
            self.since = Some(now);
        }
    }
}

/// What a show keeps for the presenter view and its screens.
#[derive(Clone, Debug, Default)]
pub struct Presenting {
    /// The timer, from the show's first frame.
    pub timer: Option<Timer>,
    /// The notes' text size at the display the layout was read on, in points.
    pub notes_size: f32,
    /// Whether 「발표자 보기 숨기기」 shows the slide show on this display too.
    pub hidden: bool,
    /// The displays the show stands on, when two or more are connected.
    pub screens: Option<Screens>,
    /// Whether the show is a rehearsal ([`ShowCx::start_rehearsal`]).
    pub rehearsal: bool,
    /// The app's window on its way to the slide show's display, since 「슬라이드 쇼 사용」.
    handover: Option<Handover>,
    /// The time of day at the show's start, in seconds since midnight, and egui's input time
    /// at its first frame.
    clock: Option<(u32, Option<f64>)>,
}

impl Presenting {
    /// A show's start with `screens` and the time of day `now_of_day`.
    pub fn new(screens: Option<Screens>, now_of_day: Option<u32>) -> Self {
        Presenting {
            timer: None,
            notes_size: show::NOTES_TEXT,
            hidden: false,
            screens,
            rehearsal: false,
            handover: None,
            clock: now_of_day.map(|s| (s, None)),
        }
    }

    /// The timer back to zero at egui's input time `now` (「타이머 다시 설정」): in a rehearsal it
    /// then waits for 「타이머 다시 시작」, elsewhere it runs on if it ran (PowerPoint 16.114,
    /// measured).
    pub fn restart_timer(&mut self, now: f64) {
        if let Some(timer) = self.timer.as_mut() {
            timer.restart(now);
            if self.rehearsal {
                timer.pause(now);
            }
        }
    }

    /// Whether the app's window still stands on the presenter view's display, drawing the slide
    /// show before it goes to that one's.
    pub(super) fn before_move(&self) -> bool {
        matches!(self.handover, Some(Handover::Draws(_)))
    }

    /// The app's window drew a frame of the slide show, at egui's input time `now`.
    pub(super) fn drew_show(&mut self, now: f64) {
        if let Some(Handover::Draws(frames)) = self.handover {
            self.handover = Some(match frames + 1 {
                drawn if drawn < FRAMES_BEFORE_MOVE => Handover::Draws(drawn),
                _ => Handover::Goes {
                    until: now + AUDIENCE_STAYS,
                },
            });
        }
    }

    /// The show's frame at egui's input time `now`: the timer starts with the first one,
    /// running when `starts`.
    pub fn frame(&mut self, now: f64, starts: bool) {
        if self.timer.is_none() {
            self.timer = Some(Timer::new(now, starts));
        }
        if let Some((_, first @ None)) = &mut self.clock {
            *first = Some(now);
        }
    }

    /// The time of day at `now`, hours and minutes.
    pub fn time_of_day(&self, now: f64) -> Option<(u8, u8)> {
        let (start, first) = self.clock?;
        let passed = (now - first.unwrap_or(now)).max(0.0) as u64;
        let seconds = (u64::from(start) + passed) % 86_400;
        Some(((seconds / 3600) as u8, ((seconds / 60) % 60) as u8))
    }
}

/// Where the window stands: as the person placed it, on the whole of its display, or on the
/// whole of the display at an index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowScreen {
    #[default]
    Window,
    Full,
    On(usize),
}

impl<R: Copy + PartialEq> ShowCx<'_, R> {
    /// The displays the show stands on, when it stands on two.
    #[must_use]
    pub fn show_screens(&self) -> Option<Screens> {
        self.show.as_ref()?.presenting.screens
    }

    /// Whether 「발표자 보기 숨기기」 shows the slide show on the presenter view's display.
    #[must_use]
    pub fn presenter_hidden(&self) -> bool {
        self.show.as_ref().is_some_and(|s| s.presenting.hidden)
    }

    /// The presenter view's timer at its last frame: the seconds it counted and whether it
    /// runs.
    #[must_use]
    pub fn timer(&self) -> Option<(f64, bool)> {
        let show = self.show.as_ref()?;
        let timer = show.presenting.timer?;
        Some((self.elapsed().unwrap_or(0.0), timer.running()))
    }

    /// The notes' text size in the presenter view, in points at the display it was read on.
    #[must_use]
    pub fn notes_size(&self) -> Option<f32> {
        Some(self.show.as_ref()?.presenting.notes_size)
    }

    /// Starts a slide show in the view it starts in: the reading view when the deck asks for a
    /// show browsed in a window (`p:browse`); else the presenter view on this display and the
    /// slide show on another when two or more are connected (`start`, read once for the whole
    /// start) and 「발표자 보기 사용」 is on; else the slide show alone.
    pub fn start_show(&mut self, start: &ShowStart) {
        let view = self.starting_view(start);
        self.set_view(view, start);
    }

    /// Starts the custom show `id` from its first slide in the view a show starts in, ending
    /// after its last slide (「재구성한 쇼」 › a show's row, 「쇼 시작」); a show running ends
    /// first.
    pub fn start_custom_show(&mut self, id: u32, start: &ShowStart) {
        let view = self.starting_view(start);
        self.show_in(view, start, Some(id));
    }

    /// Starts 「예행 연습」 from the slide shown: the presenter view, whose timer the rehearsal
    /// is timed by, with the show moving on clicks alone and leaving the times the deck holds
    /// aside (PowerPoint 16.114 rehearses in its presenter view and plays no recorded time,
    /// measured). A show running ends first.
    pub fn start_rehearsal(&mut self, start: &ShowStart) {
        self.show_in(View::Presenter, start, None);
        let deck = self.deck_arc();
        if let Some(show) = self.show.as_mut() {
            show.presenting.rehearsal = true;
            if let Some(deck) = deck {
                show.playback.ignore_timings(&deck);
            }
        }
    }

    /// Starts a slide show from the slide shown in the slide show view, moving on clicks alone
    /// and playing no narration: the slides' recorded times and narrations are left aside, for a
    /// host that records new ones over the show. A show running ends first.
    pub fn start_on_clicks(&mut self, start: &ShowStart) {
        self.show_in(View::Show, start, None);
        let deck = self.deck_arc();
        if let Some(show) = self.show.as_mut() {
            if let Some(deck) = deck {
                show.playback.ignore_timings(&deck);
            }
            show.playback.leave_narrations();
        }
    }

    /// Plays a show started on clicks ([`ShowCx::start_on_clicks`]) on its recorded times and
    /// narrations when `on` is set, from the start of the slide shown, as a show that uses them
    /// plays them; leaves them aside again otherwise, what plays stopped. The strokes drawn in the
    /// show are left aside while it plays them, since the deck's recorded strokes are drawn at
    /// their own times. For a host that plays back what was recorded over the show; the media host
    /// is told the stops at once, so one handed over for the playback alone may leave with it.
    pub fn play_recorded(&mut self, on: bool) {
        let deck = self.deck_arc();
        let (Some(show), Some(deck)) = (self.show.as_mut(), deck) else {
            return;
        };
        show.ink.stand_aside(on);
        show.playback.set_paused(false);
        show.playback.play_recorded(&deck, on);
        // Told now: the host may leave the show with the playback.
        if !on && let Some(host) = self.media {
            for id in show.playback.stopped_media() {
                host.command(HostCommand::Stop { id });
            }
        }
        if on && let Some(slide) = self.showing() {
            self.show_go(slide);
        }
    }

    /// The strokes drawn in this show on the slide at `index`, in the order they were drawn, as
    /// the traces a host keeps them as: points in the slide's EMU, each stroke with the time it
    /// was started (ms since the Unix epoch) and each point with its time from there
    /// ([`timed_traces`]). For a host that records over the show and keeps the strokes with their
    /// times.
    #[must_use]
    pub fn slide_traces(&self, index: usize) -> Vec<TimedTrace> {
        let (Some(deck), Some(tools)) = (self.deck(), self.tools()) else {
            return Vec::new();
        };
        let Some(slide) = deck.slides.get(index) else {
            return Vec::new();
        };
        let strokes = tools.ink.strokes(&slide.key);
        if strokes.is_empty() {
            return Vec::new();
        }
        timed_traces(strokes, slide_height_emu(deck), rgb_of)
    }

    /// Pauses the show when `paused` is set, or lets it go on: its clock stands, so the recorded
    /// times, the effects and a recorded laser trace wait, and the media playing pauses with it.
    /// For a host that plays back what was recorded over the show.
    pub fn pause_show(&mut self, paused: bool) {
        if let Some(show) = self.show.as_mut() {
            show.playback.set_paused(paused);
        }
    }

    /// Whether the show is paused ([`ShowCx::pause_show`]).
    #[must_use]
    pub fn show_paused(&self) -> bool {
        self.show.as_ref().is_some_and(|s| s.playback.is_paused())
    }

    /// The view a show starts in, as [`ShowCx::start_show`] says.
    fn starting_view(&self, start: &ShowStart) -> View {
        let kind = self.deck().map(|deck| ShowSetup::of(deck).kind);
        if kind == Some(ShowKind::Browse) {
            return View::Reading;
        }
        let two = start.displays.len() >= 2;
        match two && self.prefs.presenter_view {
            true => View::Presenter,
            false => View::Show,
        }
    }

    /// What a show starting keeps for its screens: the displays `start` read, and the time of
    /// day.
    pub(crate) fn presenting(&self, start: &ShowStart) -> Presenting {
        let screens = screens_for(&start.displays, &self.prefs.show_display);
        Presenting::new(screens, start.time_of_day)
    }

    /// Moves a running show to `view` (the slide show or the presenter view), keeping where it
    /// stands.
    fn switch_show(&mut self, view: View) {
        if self.show.is_some() && view.is_show() {
            *self.view = view;
        }
    }

    /// Runs one of the presenter view's commands at egui's input time `now`.
    pub fn presenter_command(&mut self, command: ShowSlot, now: f64) {
        match command {
            ShowSlot::PauseTimer | ShowSlot::ResumeTimer | ShowSlot::RestartTimer => {
                let Some(presenting) = self.show.as_mut().map(|s| &mut s.presenting) else {
                    return;
                };
                match (command, presenting.timer.as_mut()) {
                    (ShowSlot::PauseTimer, Some(timer)) => timer.pause(now),
                    (ShowSlot::ResumeTimer, Some(timer)) => timer.resume(now),
                    (ShowSlot::RestartTimer, _) => presenting.restart_timer(now),
                    _ => {}
                }
            }
            ShowSlot::NotesLarger | ShowSlot::NotesSmaller => {
                if let Some(show) = self.show.as_mut() {
                    let step = match command {
                        ShowSlot::NotesLarger => p::NOTES_STEP,
                        _ => -p::NOTES_STEP,
                    };
                    show.presenting.notes_size =
                        (show.presenting.notes_size + step).clamp(p::NOTES_LEAST, p::NOTES_MOST);
                }
            }
            ShowSlot::HidePresenter | ShowSlot::ShowPresenter => {
                let hide = command == ShowSlot::HidePresenter;
                if let Some(show) = self.show.as_mut() {
                    show.presenting.hidden = hide;
                }
                if !hide {
                    self.switch_show(View::Presenter);
                }
            }
            ShowSlot::SwapDisplays => {
                if let Some(screens) = self
                    .show
                    .as_mut()
                    .and_then(|s| s.presenting.screens.as_mut())
                {
                    swap(&mut screens.presenter, &mut screens.audience);
                }
            }
            ShowSlot::UseSlideShow => {
                if let Some(show) = self.show.as_mut() {
                    show.presenting.hidden = false;
                    show.presenting.handover = Some(Handover::Draws(0));
                }
                self.switch_show(View::Show);
            }
            _ => {}
        }
    }

    /// Whether one of the presenter view's commands runs now, beyond its view: the timer's by
    /// whether it runs, the notes' size within its bounds, hiding and showing the presenter
    /// view by whether it is hidden, the displays' swap with two of them.
    #[must_use]
    pub fn presenter_need(&self, command: ShowSlot) -> bool {
        self.show
            .as_ref()
            .is_some_and(|show| show.presenter_need(command, *self.view))
    }

    /// Where the window stands for the view shown: the slide show on its display (the whole
    /// of the window's own when it has none), the presenter view on its display with two, in
    /// the window with one unless hidden behind the slide show.
    #[must_use]
    pub fn window_screen(&self) -> WindowScreen {
        self.show
            .as_ref()
            .map_or(WindowScreen::Window, |show| show.window_screen(*self.view))
    }

    /// The presenter view, or the slide show where 「발표자 보기 숨기기」 put it, and the slide
    /// show on the other display when the show stands on two.
    pub(crate) fn presenter_screens(&mut self, ui: &mut Ui) {
        match self.presenter_hidden() {
            true => self.slide_show(ui),
            false => self.presenter(ui),
        }
    }

    /// The display the slide show stands on beside the presenter view, when the app is to draw
    /// it in a viewport of its own ([`AUDIENCE`]) after [`ShowCx::show_view`]: in the presenter
    /// view with two displays, and for a moment after 「슬라이드 쇼 사용」 ([`Handover`]), where
    /// the integration opens windows of its own (the browser and a test harness would embed
    /// the slide show in this one, with no other display to show it on). The app draws
    /// [`ShowCx::audience`] in it, ordered in front without taking the keyboard, after
    /// [`ShowCx::return_keyboard`].
    #[must_use]
    pub fn audience_screens(&self, ctx: &Context) -> Option<Screens> {
        let stands = *self.view == View::Presenter || self.audience_stays(ctx);
        (stands && !ctx.embed_viewports())
            .then(|| self.show_screens())
            .flatten()
    }

    /// Whether the slide show's own window stays while the app's comes to its display; the frame
    /// it goes in is asked for.
    fn audience_stays(&self, ctx: &Context) -> bool {
        let handover = self.show.as_ref().and_then(|s| s.presenting.handover);
        let now = ctx.input(|i| i.time);
        match handover {
            _ if *self.view != View::Show => false,
            Some(Handover::Draws(_)) => {
                ctx.request_repaint();
                true
            }
            Some(Handover::Goes { until }) if until > now => {
                ctx.request_repaint_after(Duration::from_secs_f64(until - now));
                true
            }
            _ => false,
        }
    }

    /// The presenter view holds the keyboard while the slide show stands beside it: PowerPoint's
    /// presenter view is its key and main window and the slide show window neither (measured on
    /// 16.114 with the show on a second display). The slide show window takes the keyboard when
    /// the system hands it on (a window moved to its display, a window closed), so a show window
    /// that holds it asks the presenter view for it back, at most once in [`KEYBOARD_ASK`]
    /// seconds.
    pub fn return_keyboard(&self, ui: &Ui, presenter: ViewportId) {
        if self.presenter_hidden() || ui.input(|i| i.viewport().focused) != Some(true) {
            return;
        }
        let ctx = ui.ctx();
        let now = ctx.input(|i| i.time);
        let asked = Id::unique("typeslides-presenter-keyboard-asked");
        let last = ctx.data(|d| d.get_temp::<f64>(asked));
        if last.is_some_and(|at| now - at < KEYBOARD_ASK) {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(asked, now));
        ctx.send_viewport_cmd_to(presenter, ViewportCommand::Focus);
    }

    /// The slide show on the audience's display: its keys run as the presenter view's do. The
    /// all-slides grid is the presenter view's to show while that view stands on its own
    /// display: the audience keeps the slide, as in PowerPoint; the black and white screens
    /// cover it.
    pub fn audience(&mut self, ui: &mut Ui) {
        if self.show.is_some() {
            let grid = self.presenter_hidden();
            self.slide_show_with(ui, grid);
        }
    }

    /// The presenter view: in the window it has a title bar of its own clear of the window's
    /// buttons; on a display of its own the measured layout fills it.
    pub(crate) fn presenter(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "presenter");
        if self.opts.window == WindowScreen::Window {
            self.title_bar(&ctx, &mut layout);
        }
        let mut pressed = None;
        layout.body(Surface::DarkPanel, |ui| {
            // The all-slides grid takes the presenter view's place until a slide is chosen or
            // Escape closes it.
            if self.slide_grid(ui) {
                return;
            }
            pressed = self.presenter_body(ui);
        });
        if let Some(on) = pressed {
            self.show_pressed(&ctx, on.as_ref());
        }
    }

    /// The parts of the presenter view on the screen `ui` covers; when the slide shown was
    /// pressed, the element under the press.
    fn presenter_body(&mut self, ui: &mut Ui) -> Option<Option<NodeKey>> {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        // The elapsed time and the time of day move on every second.
        ctx.request_repaint_after(Duration::from_secs(1));
        let l = PresenterLayout::new(ui.max_rect());
        let scale = l.size(1.0);
        let mut commands = Vec::new();
        let rows = self.rows;
        let mut top_pressed = Vec::new();
        // The top tools.
        let top = Rect::from_min_max(l.top_tools(), l.at(p::COLUMN_LINE[0], p::TIMER_TOP));
        place(
            ui,
            "top tools",
            top,
            Layout::left_to_right(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.x = p::TOP_GAP * scale;
                for row in &rows.presenter_top {
                    let Some(icon) = row.icon else {
                        continue;
                    };
                    let tool = PresenterTool::new(self.look, icon, row.label.clone(), scale)
                        .enabled(row.enabled);
                    if ui.add(tool).clicked() && row.enabled {
                        top_pressed.push(row.id);
                    }
                }
            },
        );
        // The elapsed time with the timer's buttons, and the time of day.
        let row = l.size(p::TIMER_ICON + 2.0 * p::TIMER_GAP);
        let timer = Rect::from_min_size(l.timer(), vec2(l.at(p::CLOCK_RIGHT, 0.0).x, row));
        let running = self.presenter_need(ShowSlot::PauseTimer);
        place(
            ui,
            "timer",
            timer,
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = p::TIMER_GAP * scale;
                let name = self.l10n.text(VIEWER_PRESENTER_ELAPSED_NAME);
                let elapsed = self.elapsed().unwrap_or(0.0);
                ui.add(PresenterText::elapsed(clock(elapsed), scale))
                    .on_hover_text(name.as_str());
                let toggle = match running {
                    true => ShowSlot::PauseTimer,
                    false => ShowSlot::ResumeTimer,
                };
                for command in [toggle, ShowSlot::RestartTimer] {
                    if self.presenter_icon(ui, command, scale, |b| b.timer()) {
                        commands.push(command);
                    }
                }
                if !running {
                    ui.add(PresenterText::paused(
                        self.l10n.text(VIEWER_PRESENTER_PAUSED),
                        scale,
                    ));
                }
            },
        );
        let time = self
            .show
            .as_ref()
            .and_then(|s| s.presenting.time_of_day(now));
        if let Some((hour, minute)) = time {
            let at = l.clock();
            let clock_rect =
                Rect::from_min_max(l.at(p::CURRENT[0], p::TIMER_TOP), at + vec2(0.0, row));
            place(
                ui,
                "clock",
                clock_rect,
                Layout::right_to_left(Align::Center),
                |ui| {
                    let name = self.l10n.text(VIEWER_PRESENTER_CLOCK_NAME);
                    ui.add(PresenterText::time_of_day(
                        self.l10n.time_of_day(hour, minute),
                        scale,
                    ))
                    .on_hover_text(name.as_str());
                },
            );
        }
        // The slide shown.
        let mut pressed = None;
        place(
            ui,
            "current",
            l.current(),
            Layout::top_down(Align::Min),
            |ui| {
                // A black or white screen covers the slide shown until a press uncovers it.
                if !self.blank_screen(ui) {
                    pressed = self.play_slide(ui);
                }
            },
        );
        // The bottom tools.
        let tools_size = vec2(p::TOOLS_SIZE[0] * scale, p::TOOLS_SIZE[1] * scale);
        let tools = Rect::from_min_size(l.bottom_tools(), vec2(l.previous().left(), tools_size.y));
        place(
            ui,
            "bottom tools",
            tools,
            Layout::left_to_right(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.x = p::TOOLS_GAP * scale;
                for command in PRESENTER_BOTTOM {
                    let Some(response) = self.presenter_icon_response(
                        ui,
                        command,
                        tools_size,
                        p::TOOLS_ICON * scale,
                        |b| b.tool(),
                    ) else {
                        continue;
                    };
                    // The pen and 「기타 슬라이드 쇼 옵션」 open their menus (`super::pen`).
                    let pressed = match command {
                        ShowSlot::Pen => self.pen_menu(&response),
                        ShowSlot::MoreOptions => self.more_menu(&response),
                        _ => response.clicked().then_some(command),
                    };
                    commands.extend(pressed);
                }
            },
        );
        // 「이전」, where the show stands and 「다음」.
        let (first, ended, share) = self.show_progress();
        let step = l.previous();
        let sides = (step.size(), step.height().min(step.width() * 2.0));
        place(
            ui,
            "previous",
            step,
            Layout::left_to_right(Align::Min),
            |ui| {
                if self.presenter_step(ui, ShowSlot::Previous, !first, sides) {
                    commands.push(ShowSlot::Previous);
                }
            },
        );
        place(
            ui,
            "next button",
            l.next_button(),
            Layout::left_to_right(Align::Min),
            |ui| {
                if self.presenter_step(ui, ShowSlot::Next, !ended, sides) {
                    commands.push(ShowSlot::Next);
                }
            },
        );
        let position = match self.showing() {
            Some(i) => self.l10n.text_with(
                VIEWER_SLIDE_POSITION,
                &Args::new()
                    .number("number", i as f64 + 1.0)
                    .number("count", self.slide_count() as f64),
            ),
            None => self.l10n.text(VIEWER_SHOW_AT_END),
        };
        let position_rect = Rect::from_min_max(l.position(), l.progress().right_top());
        place(
            ui,
            "position",
            position_rect,
            Layout::top_down(Align::Min),
            |ui| {
                ui.add(PresenterText::position(position, scale));
            },
        );
        place(
            ui,
            "progress",
            l.progress(),
            Layout::top_down(Align::Min),
            |ui| {
                let name = self.l10n.text(VIEWER_PRESENTER_PROGRESS_NAME);
                ui.add(PresenterProgress::new(share))
                    .on_hover_text(name.as_str());
            },
        );
        // The right column: the slide shown next and the notes.
        place(
            ui,
            "column line",
            l.column_line(),
            Layout::top_down(Align::Min),
            |ui| {
                ui.add(PresenterLine);
            },
        );
        place(
            ui,
            "notes line",
            l.notes_line(),
            Layout::top_down(Align::Min),
            |ui| {
                ui.add(PresenterLine);
            },
        );
        let heading = Rect::from_min_max(l.next_heading(), l.at(p::WIDTH, p::NEXT[1]));
        place(
            ui,
            "next heading",
            heading,
            Layout::top_down(Align::Min),
            |ui| {
                ui.add(PresenterText::heading(
                    self.l10n.text(VIEWER_PRESENTER_NEXT_HEADING),
                    scale,
                ));
            },
        );
        place(ui, "next", l.next(), Layout::top_down(Align::Min), |ui| {
            self.preview_slide(ui, scale);
        });
        let notes_size = self
            .show
            .as_ref()
            .map_or(show::NOTES_TEXT, |s| s.presenting.notes_size)
            * scale;
        let notes = self.showing().map(|_| self.notes());
        place(ui, "notes", l.notes(), Layout::top_down(Align::Min), |ui| {
            scrolled(ui, "presenter notes", |ui| match notes {
                Some(Some(text)) => {
                    ui.add(PresenterText::notes(text, notes_size));
                }
                Some(None) => {
                    ui.add(PresenterText::no_notes(
                        self.l10n.text(VIEWER_NOTES_EMPTY_MESSAGE),
                        notes_size,
                    ));
                }
                None => {}
            });
        });
        let size_row = Rect::from_min_size(
            l.notes_size(),
            vec2(l.size(4.0 * p::NOTES_SIZE_ICON), l.size(p::NOTES_SIZE_ICON)),
        );
        place(
            ui,
            "notes size",
            size_row,
            Layout::left_to_right(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.x = p::NOTES_SIZE_GAP * scale;
                for command in [ShowSlot::NotesLarger, ShowSlot::NotesSmaller] {
                    if self.presenter_icon(ui, command, scale, |b| b.notes_size()) {
                        commands.push(command);
                    }
                }
            },
        );
        // The slide strip.
        let (tile, step) = l.strip_tile();
        if let Some(index) = self.strip_in(ui, l.strip(), tile, step, l.strip_left(), scale) {
            self.show_go(index);
        }
        for id in top_pressed {
            self.answers.push(ShowAnswer::Run(id));
        }
        for command in commands {
            self.press(command);
        }
        pressed
    }

    /// The button of a timer or notes command, its icon 20 points at the layout read.
    fn presenter_icon(
        &self,
        ui: &mut Ui,
        command: ShowSlot,
        scale: f32,
        style: impl FnOnce(PresenterButton<'_>) -> PresenterButton<'_>,
    ) -> bool {
        let side = p::TIMER_ICON * scale;
        self.presenter_icon_sized(ui, command, vec2(side, side), side, style)
    }

    /// The button of `command`, `size` large around its icon `side` points large.
    fn presenter_icon_sized(
        &self,
        ui: &mut Ui,
        command: ShowSlot,
        size: Vec2,
        side: f32,
        style: impl FnOnce(PresenterButton<'_>) -> PresenterButton<'_>,
    ) -> bool {
        let Some(row) = self.rows.get(command) else {
            return false;
        };
        let Some(icon) = row.icon else {
            return false;
        };
        let button = PresenterButton::new(self.look, icon, row.label.clone(), size, side)
            .enabled(row.enabled)
            .on(self.tool_on(command));
        ui.add(style(button)).clicked()
    }

    /// The button of `command` as [`ShowCx::presenter_icon_sized`] draws it, its response
    /// answered for a menu to open under it; `None` for a command without an icon.
    fn presenter_icon_response(
        &self,
        ui: &mut Ui,
        command: ShowSlot,
        size: Vec2,
        side: f32,
        style: impl FnOnce(PresenterButton<'_>) -> PresenterButton<'_>,
    ) -> Option<Response> {
        let row = self.rows.get(command)?;
        let icon = row.icon?;
        let button = PresenterButton::new(self.look, icon, row.label.clone(), size, side)
            .enabled(row.enabled)
            .on(self.tool_on(command));
        Some(ui.add(style(button)))
    }

    /// 「이전」 or 「다음」, drawn off where it moves the show nowhere.
    fn presenter_step(
        &self,
        ui: &mut Ui,
        command: ShowSlot,
        moves: bool,
        sides: (Vec2, f32),
    ) -> bool {
        let Some(row) = self.rows.get(command) else {
            return false;
        };
        let Some(icon) = row.icon else {
            return false;
        };
        let button = PresenterButton::new(self.look, icon, row.label.clone(), sides.0, sides.1)
            .step()
            .enabled(moves && row.enabled);
        ui.add(button).clicked()
    }

    /// Whether the show stands on its first step, whether it stands on its end, and the share
    /// of its slides reached.
    fn show_progress(&self) -> (bool, bool, f32) {
        let Some(show) = self.show.as_ref() else {
            return (true, true, 0.0);
        };
        let order = show.playback.plan().order();
        match *show.playback.position() {
            Position::End => (false, true, 1.0),
            Position::Step { slide, step, .. } => {
                let at = order.iter().position(|s| *s == slide).unwrap_or(0);
                let share = (at + 1) as f32 / order.len().max(1) as f32;
                (at == 0 && step == 0, false, share)
            }
            Position::Transition { slide, .. } => {
                let at = order.iter().position(|s| *s == slide).unwrap_or(0);
                (false, false, (at + 1) as f32 / order.len().max(1) as f32)
            }
        }
    }

    /// What the presenter view shows as coming next, fitted to the space `ui` has; black with
    /// 「슬라이드 쇼 끝」 after the last slide, and black on the end screen.
    fn preview_slide(&mut self, ui: &mut Ui, scale: f32) {
        let end_size = p::NEXT_END_TEXT * scale;
        if self.showing().is_none() {
            ui.add(NextEnd::blank());
            return;
        }
        match self.drawn_now(true) {
            Some(Drawn::End) | None => {
                ui.add(NextEnd::new(
                    self.l10n.text(VIEWER_PRESENTER_END_LABEL),
                    end_size,
                ));
            }
            Some(drawn) => {
                self.draw_played(ui, drawn, false);
            }
        }
    }

    /// What comes next in the show, fitted to the space `ui` has, as the presenter view shows
    /// it, its words `scale` times the sizes read: for a host that lays out a presenter view of
    /// its own.
    pub fn next_preview(&mut self, ui: &mut Ui, scale: f32) {
        self.preview_slide(ui, scale);
    }

    /// The presenter view's slide strip in `strip`, previews `tile` large `step` apart and
    /// their words `scale` times the sizes read: for a host that lays out a presenter view of
    /// its own. The show goes to the slide pressed, which is answered.
    pub fn slide_strip(
        &mut self,
        ui: &mut Ui,
        strip: Rect,
        tile: Vec2,
        step: f32,
        scale: f32,
    ) -> Option<usize> {
        let pressed = self.strip_in(ui, strip, tile, step, 0.0, scale);
        if let Some(index) = pressed {
            self.show_go(index);
        }
        pressed
    }

    /// The slide strip in `strip`, `left` in from its left: every slide of the presentation, the
    /// hidden ones faint, the one shown in the accent border and scrolled to when it changes;
    /// only the previews on the screen are asked of the canvas. The slide pressed.
    fn strip_in(
        &mut self,
        ui: &mut Ui,
        strip: Rect,
        tile: Vec2,
        step: f32,
        left: f32,
        scale: f32,
    ) -> Option<usize> {
        let (Some(session), Some(Ok(_))) = (self.shown, self.shown.and_then(Shown::deck_fonts))
        else {
            return None;
        };
        let deck = Arc::clone(&session.built()?.deck);
        let (width, _) = self.canvas.cache().size_ahead(&deck, 0);
        let pixels = f64::from(tile.x * ui.ctx().pixels_per_point()) / width.max(1.0);
        let current = self.showing();
        let moved = self.show.as_mut().is_some_and(|s| {
            let moved = s.strip_at != current;
            s.strip_at = current;
            moved
        });
        let mut pressed = None;
        let (canvas, l10n) = (&mut self.canvas, &self.l10n);
        place(
            ui,
            "strip",
            strip,
            Layout::left_to_right(Align::Min),
            |ui| {
                scrolled_across(ui, "presenter strip", |ui| {
                    ui.add_space(left);
                    ui.spacing_mut().item_spacing.x = step - tile.x;
                    for index in 0..deck.slides.len() {
                        let at = Rect::from_min_size(ui.cursor().min, tile);
                        let picture = match ui.is_rect_visible(at) {
                            true => match canvas.cache_mut().picture_ahead(
                                ui.ctx(),
                                &deck,
                                index,
                                pixels,
                                Need::Shown,
                                false,
                            ) {
                                Ahead::Drawn(t) | Ahead::Standing(t) => Some(t),
                                Ahead::Waiting | Ahead::Failed(_) => None,
                            },
                            false => None,
                        };
                        let number = l10n.number(index as f64 + 1.0, Some(0));
                        let label = l10n
                            .text_with(
                                VIEWER_SLIDES_SHOWN,
                                &Args::new().number("number", index as f64 + 1.0),
                            )
                            .as_str()
                            .to_owned();
                        let here = current == Some(index);
                        let response = ui.add(
                            StripTile::new(picture, tile, number, label, scale)
                                .current(here)
                                .hidden(!shown_in_show(&deck, index)),
                        );
                        if here && moved {
                            response.scroll_to_me(Some(Align::Center));
                        }
                        if response.clicked() {
                            pressed = Some(index);
                        }
                    }
                });
            },
        );
        pressed
    }

    /// Moves the show to the slide at `index`, as a press on its strip preview does.
    fn show_go(&mut self, index: usize) {
        self.move_show(Input::Go(index));
    }
}

/// Runs `add` in a child of `ui` named `part` over `rect` laid out by `layout`: each part's
/// widgets keep their own ids from frame to frame.
fn place<R>(
    ui: &mut Ui,
    part: &str,
    rect: Rect,
    layout: Layout,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let builder = UiBuilder::new().id_salt(part).max_rect(rect).layout(layout);
    ui.scope_builder(builder, add).inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(name: &str, main: bool) -> DisplayInfo {
        DisplayInfo {
            name: name.to_owned(),
            main,
        }
    }

    #[test]
    fn one_display_stands_the_show_alone() {
        assert_eq!(screens_for(&[display("A", true)], &ShowDisplay::Auto), None);
        assert_eq!(screens_for(&[], &ShowDisplay::Auto), None);
    }

    #[test]
    fn the_show_takes_a_display_other_than_the_main_one_unless_one_is_named() {
        let two = [display("Built-in", true), display("Projector", false)];
        assert_eq!(
            screens_for(&two, &ShowDisplay::Auto),
            Some(Screens {
                presenter: 0,
                audience: 1
            })
        );
        // The main display listed second.
        let listed = [display("Projector", false), display("Built-in", true)];
        assert_eq!(
            screens_for(&listed, &ShowDisplay::Auto),
            Some(Screens {
                presenter: 1,
                audience: 0
            })
        );
        // The main display named for the show: the presenter view takes the other.
        assert_eq!(
            screens_for(&two, &ShowDisplay::Named("Built-in".to_owned())),
            Some(Screens {
                presenter: 1,
                audience: 0
            })
        );
        // The main display chosen: the show on it, the presenter view on the other.
        assert_eq!(
            screens_for(&listed, &ShowDisplay::Main),
            Some(Screens {
                presenter: 0,
                audience: 1
            })
        );
        // A name no display has is the automatic choice.
        assert_eq!(
            screens_for(&two, &ShowDisplay::Named("Gone".to_owned())),
            screens_for(&two, &ShowDisplay::Auto)
        );
    }

    #[test]
    fn the_timer_pauses_resumes_and_restarts_by_input_time() {
        let mut t = Timer::new(10.0, true);
        assert_eq!(t.elapsed(70.0), 60.0);
        t.pause(70.0);
        assert_eq!(t.elapsed(500.0), 60.0);
        assert!(!t.running());
        t.resume(500.0);
        assert_eq!(t.elapsed(530.0), 90.0);
        t.restart(530.0);
        assert_eq!(t.elapsed(545.0), 15.0);
        t.pause(545.0);
        t.restart(600.0);
        assert_eq!(
            t.elapsed(700.0),
            0.0,
            "a paused timer restarts at zero and waits"
        );
        let waiting = Timer::new(0.0, false);
        assert_eq!(waiting.elapsed(100.0), 0.0);
    }

    #[test]
    fn a_rehearsal_timer_set_back_to_zero_waits_and_a_show_timer_runs_on() {
        for rehearsal in [false, true] {
            let mut presenting = Presenting::new(None, None);
            presenting.rehearsal = rehearsal;
            presenting.frame(10.0, true);
            presenting.restart_timer(40.0);
            let timer = presenting.timer.as_ref().unwrap();
            let elapsed = timer.elapsed(50.0);
            match rehearsal {
                true => assert!(elapsed == 0.0 && !timer.running(), "{elapsed}"),
                false => assert!(
                    (elapsed - 10.0).abs() < 1e-9 && timer.running(),
                    "{elapsed}"
                ),
            }
        }
    }

    #[test]
    fn the_time_of_day_counts_on_from_the_show_start_by_input_time() {
        let mut p = Presenting::new(None, Some(23 * 3600 + 59 * 60 + 30));
        p.frame(5.0, true);
        assert_eq!(p.time_of_day(5.0), Some((23, 59)));
        assert_eq!(
            p.time_of_day(35.0),
            Some((0, 0)),
            "past midnight it starts the day again"
        );
        assert_eq!(Presenting::new(None, None).time_of_day(1.0), None);
    }
}
