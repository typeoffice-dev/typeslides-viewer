//! The presenter view and the screens a show stands on (viewer.md 「보기」 발표자 보기, 「두
//! 디스플레이」, 「치수」 발표자 보기).
//!
//! With one display the presenter view fills the window; with two or more it fills the display
//! this one is not, and the slide show fills the display 설정 › 슬라이드 쇼 「쇼를 띄울 디스플레이」
//! names (by default one that is not the main display) in a viewport of its own
//! ([`AUDIENCE`]), each borderless on the whole display. 「화면 전환」 swaps the two displays,
//! 「슬라이드 쇼 사용」 leaves the slide show alone on its display, 「발표자 보기 숨기기」 shows the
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

use slideglance_panels::keys::VIEWER_NOTES_EMPTY_MESSAGE;
use slideglance_panels::keys::VIEWER_SLIDE_POSITION;
use std::mem::swap;
use std::sync::Arc;
use std::time::Duration;

use egui::{
    Align, Id, Layout, Rect, Response, Ui, UiBuilder, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId, vec2,
};
use slideglance_canvas::{Ahead, Need};
use slideglance_draw::NodeKey;
use slideglance_l10n::Args;
use slideglance_look::tokens::{presenter as p, show};
use slideglance_look::widgets::{
    PresenterLayout, Surface, WindowLayout, scrolled, scrolled_across,
};
use slideglance_panels::Shown;
use slideglance_playback::{Input, Position};

use crate::commands::{Command, PRESENTER_BOTTOM, PRESENTER_TOP};
use crate::components::{
    NextEnd, PresenterButton, PresenterLine, PresenterProgress, PresenterText, PresenterTool,
    StripTile,
};
use crate::keys::{
    VIEWER_PRESENTER_CLOCK_NAME, VIEWER_PRESENTER_ELAPSED_NAME, VIEWER_PRESENTER_END_LABEL,
    VIEWER_PRESENTER_NEXT_HEADING, VIEWER_PRESENTER_PAUSED, VIEWER_PRESENTER_PROGRESS_NAME,
    VIEWER_READING_TITLE, VIEWER_SHOW_AT_END, VIEWER_SLIDES_SHOWN, VIEWER_WINDOW_TITLE,
};
use crate::settings::ShowDisplay;
use crate::show::clock;
use crate::{View, Viewer, shown_in_show};
use slideglance_panels::show::play::Drawn;

/// The viewport the slide show stands in beside the presenter view.
pub const AUDIENCE: &str = "slideglance-audience";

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
pub(crate) struct Timer {
    /// The seconds counted up to the last pause.
    banked: f64,
    /// egui's input time it runs from, while it runs.
    since: Option<f64>,
}

impl Timer {
    /// A timer at zero, running from `now` when `running`.
    pub(crate) fn new(now: f64, running: bool) -> Self {
        Timer {
            banked: 0.0,
            since: running.then_some(now),
        }
    }

    /// The seconds it has counted at `now`.
    pub(crate) fn elapsed(&self, now: f64) -> f64 {
        self.banked + self.since.map_or(0.0, |s| (now - s).max(0.0))
    }

    pub(crate) fn running(&self) -> bool {
        self.since.is_some()
    }

    pub(crate) fn pause(&mut self, now: f64) {
        self.banked = self.elapsed(now);
        self.since = None;
    }

    pub(crate) fn resume(&mut self, now: f64) {
        if self.since.is_none() {
            self.since = Some(now);
        }
    }

    /// Back to zero, running on if it ran.
    pub(crate) fn restart(&mut self, now: f64) {
        self.banked = 0.0;
        if self.since.is_some() {
            self.since = Some(now);
        }
    }
}

/// What a show keeps for the presenter view and its screens.
#[derive(Clone, Debug, Default)]
pub(crate) struct Presenting {
    /// The timer, from the show's first frame.
    pub(crate) timer: Option<Timer>,
    /// The notes' text size at the display the layout was read on, in points.
    pub(crate) notes_size: f32,
    /// Whether 「발표자 보기 숨기기」 shows the slide show on this display too.
    pub(crate) hidden: bool,
    /// The displays the show stands on, when two or more are connected.
    pub(crate) screens: Option<Screens>,
    /// The time of day at the show's start, in seconds since midnight, and egui's input time
    /// at its first frame.
    clock: Option<(u32, Option<f64>)>,
}

impl Presenting {
    /// A show's start with `screens` and the time of day `now_of_day`.
    pub(crate) fn new(screens: Option<Screens>, now_of_day: Option<u32>) -> Self {
        Presenting {
            timer: None,
            notes_size: show::NOTES_TEXT,
            hidden: false,
            screens,
            clock: now_of_day.map(|s| (s, None)),
        }
    }

    /// The show's frame at egui's input time `now`: the timer starts with the first one,
    /// running when `starts`.
    pub(crate) fn frame(&mut self, now: f64, starts: bool) {
        if self.timer.is_none() {
            self.timer = Some(Timer::new(now, starts));
        }
        if let Some((_, first @ None)) = &mut self.clock {
            *first = Some(now);
        }
    }

    /// The time of day at `now`, hours and minutes.
    pub(crate) fn time_of_day(&self, now: f64) -> Option<(u8, u8)> {
        let (start, first) = self.clock?;
        let passed = (now - first.unwrap_or(now)).max(0.0) as u64;
        let seconds = (u64::from(start) + passed) % 86_400;
        Some(((seconds / 3600) as u8, ((seconds / 60) % 60) as u8))
    }
}

/// The seconds since midnight on the system's clock in the system's time zone.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn system_time_of_day() -> Option<u32> {
    let now = jiff::Zoned::now();
    let t = now.time();
    Some(
        u32::from(t.hour().unsigned_abs()) * 3600
            + u32::from(t.minute().unsigned_abs()) * 60
            + u32::from(t.second().unsigned_abs()),
    )
}

/// The browser shows no presenter view.
#[cfg(target_arch = "wasm32")]
pub(crate) fn system_time_of_day() -> Option<u32> {
    None
}

/// Where the window stands: as the person placed it, on the whole of its display, or on the
/// whole of the display at an index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WindowScreen {
    #[default]
    Window,
    Full,
    On(usize),
}

impl Viewer {
    /// Tells the viewer how to read the system's displays.
    pub fn set_display_host(&mut self, host: Arc<dyn DisplayHost>) {
        self.display_host = Some(host);
    }

    /// Sets how the viewer reads the time of day, in seconds since midnight, when a show
    /// starts: the system's clock in its time zone unless set.
    pub fn set_time_of_day(&mut self, read: fn() -> Option<u32>) {
        self.time_of_day = read;
    }

    /// The displays connected now; none without a host.
    pub(crate) fn displays(&self) -> Vec<DisplayInfo> {
        self.display_host
            .as_ref()
            .map(|h| h.displays())
            .unwrap_or_default()
    }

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

    /// The view a slide show starts in: the presenter view on this display and the slide show
    /// on another when two or more are connected and 「발표자 보기 사용」 is on, else the slide
    /// show alone.
    pub(crate) fn start_show(&mut self) {
        // The list is read once for the whole start: the view and the screens come from it.
        let displays = self.displays();
        let two = displays.len() >= 2;
        let view = match two && self.settings.presenter_view {
            true => View::Presenter,
            false => View::Show,
        };
        self.start_displays = Some(displays);
        self.set_view(view);
        self.start_displays = None;
    }

    /// What a show starting now keeps for its screens: the displays [`Viewer::start_show`] read,
    /// or a fresh read when the show starts another way.
    pub(crate) fn presenting(&mut self) -> Presenting {
        let displays = match self.start_displays.take() {
            Some(read) => read,
            None => self.displays(),
        };
        let screens = screens_for(&displays, &self.settings.show_display);
        Presenting::new(screens, (self.time_of_day)())
    }

    /// Moves a running show to `view` (the slide show or the presenter view), keeping where it
    /// stands.
    fn switch_show(&mut self, view: View) {
        if self.show.is_some() && view.is_show() {
            self.view = view;
        }
    }

    /// Runs one of the presenter view's commands at egui's input time `now`.
    pub(crate) fn presenter_command(&mut self, command: Command, now: f64) {
        match command {
            Command::PauseTimer | Command::ResumeTimer | Command::RestartTimer => {
                let Some(timer) = self.show.as_mut().and_then(|s| s.presenting.timer.as_mut())
                else {
                    return;
                };
                match command {
                    Command::PauseTimer => timer.pause(now),
                    Command::ResumeTimer => timer.resume(now),
                    _ => timer.restart(now),
                }
            }
            Command::NotesLarger | Command::NotesSmaller => {
                if let Some(show) = &mut self.show {
                    let step = match command {
                        Command::NotesLarger => p::NOTES_STEP,
                        _ => -p::NOTES_STEP,
                    };
                    show.presenting.notes_size =
                        (show.presenting.notes_size + step).clamp(p::NOTES_LEAST, p::NOTES_MOST);
                }
            }
            Command::HidePresenter | Command::ShowPresenter => {
                let hide = command == Command::HidePresenter;
                if let Some(show) = &mut self.show {
                    show.presenting.hidden = hide;
                }
                if !hide {
                    self.switch_show(View::Presenter);
                }
            }
            Command::SwapDisplays => {
                if let Some(screens) = self
                    .show
                    .as_mut()
                    .and_then(|s| s.presenting.screens.as_mut())
                {
                    swap(&mut screens.presenter, &mut screens.audience);
                }
            }
            Command::UseSlideShow => {
                if let Some(show) = &mut self.show {
                    show.presenting.hidden = false;
                }
                self.switch_show(View::Show);
            }
            _ => {}
        }
    }

    /// Whether one of the presenter view's commands runs now, beyond its view: the timer's by
    /// whether it runs, the notes' size within its bounds, hiding and showing the presenter
    /// view by whether it is hidden, the displays' swap with two of them.
    pub(crate) fn presenter_need(&self, command: Command) -> bool {
        let Some(show) = &self.show else {
            return false;
        };
        let s = &show.presenting;
        let running = s.timer.is_some_and(|t| t.running());
        match command {
            Command::PauseTimer => running,
            Command::ResumeTimer => !running,
            Command::RestartTimer => true,
            Command::NotesLarger => s.notes_size < p::NOTES_MOST,
            Command::NotesSmaller => s.notes_size > p::NOTES_LEAST,
            Command::HidePresenter => self.view == View::Presenter && !s.hidden,
            Command::ShowPresenter => self.view == View::Show || s.hidden,
            Command::SwapDisplays => s.screens.is_some(),
            Command::UseSlideShow => self.view == View::Presenter,
            _ => false,
        }
    }

    /// Where the window stands for the view shown: the slide show on its display (the whole
    /// of the window's own when it has none), the presenter view on its display with two, in
    /// the window with one unless hidden behind the slide show.
    pub(crate) fn window_screen(&self) -> WindowScreen {
        let Some(show) = &self.show else {
            return WindowScreen::Window;
        };
        let s = &show.presenting;
        match (self.view, s.screens) {
            (View::Show, Some(screens)) => WindowScreen::On(screens.audience),
            (View::Show, None) => WindowScreen::Full,
            (View::Presenter, Some(screens)) => WindowScreen::On(screens.presenter),
            (View::Presenter, None) if s.hidden => WindowScreen::Full,
            _ => WindowScreen::Window,
        }
    }

    /// Puts the window where [`Viewer::window_screen`] says, when that changed.
    pub(crate) fn place_window(&mut self, ui: &Ui) {
        let screen = self.window_screen();
        if screen == self.screen {
            return;
        }
        self.screen = screen;
        let command = match screen {
            WindowScreen::Window => ViewportCommand::Fullscreen(false),
            WindowScreen::Full => ViewportCommand::Fullscreen(true),
            WindowScreen::On(index) => ViewportCommand::SetMonitor(index),
        };
        ui.send_viewport_cmd(command);
    }

    /// The presenter view, or the slide show where 「발표자 보기 숨기기」 put it, and the slide
    /// show on the other display when the show stands on two.
    pub(crate) fn presenter_screens(&mut self, ui: &mut Ui) {
        match self.presenter_hidden() {
            true => self.slide_show(ui),
            false => self.presenter(ui),
        }
        let Some(screens) = self.show_screens() else {
            return;
        };
        // An integration that opens no window of its own (the browser, a test harness) would
        // embed the slide show in this one: there is no other display to show it on.
        if ui.ctx().embed_viewports() {
            return;
        }
        let title = match self.title_name() {
            Some(name) => self
                .l10n
                .text_with(VIEWER_READING_TITLE, &Args::new().text("name", name)),
            None => self.l10n.text(VIEWER_WINDOW_TITLE),
        };
        let builder = ViewportBuilder::default()
            .with_title(title.as_str())
            .with_decorations(false)
            // The slide show is ordered in front without taking the keyboard: the presenter
            // view keeps it.
            .with_active(false)
            .with_monitor(screens.audience);
        let ctx = ui.ctx().clone();
        let presenter = ctx.viewport_id();
        ctx.show_viewport_immediate(ViewportId::from_hash_of(AUDIENCE), builder, |ui, _| {
            self.return_keyboard(ui, presenter);
            self.audience(ui);
        });
    }

    /// The presenter view holds the keyboard while the slide show stands beside it: PowerPoint's
    /// presenter view is its key and main window and the slide show window neither (measured on
    /// 16.114 with the show on a second display). The slide show window takes the keyboard when
    /// the system hands it on (a window moved to its display, a window closed), so a show window
    /// that holds it asks the presenter view for it back, at most once in [`KEYBOARD_ASK`]
    /// seconds.
    fn return_keyboard(&self, ui: &Ui, presenter: ViewportId) {
        if self.presenter_hidden() || ui.input(|i| i.viewport().focused) != Some(true) {
            return;
        }
        let ctx = ui.ctx();
        let now = ctx.input(|i| i.time);
        let asked = Id::unique("slideglance-presenter-keyboard-asked");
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
        self.keyboard(ui);
        if self.show.is_some() {
            let grid = self.presenter_hidden();
            self.slide_show_with(ui, grid);
        }
        self.run_deferred(ui.ctx());
    }

    /// The presenter view: in the window it has a title bar of its own clear of the window's
    /// buttons; on a display of its own the measured layout fills it.
    pub(crate) fn presenter(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "presenter");
        if self.screen == WindowScreen::Window {
            self.title_bar(&ctx, &mut layout);
        }
        let mut pressed = None;
        layout.body(Surface::Presenter, |ui| {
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
        // The top tools.
        let top = Rect::from_min_max(l.top_tools(), l.at(p::COLUMN_LINE[0], p::TIMER_TOP));
        place(
            ui,
            "top tools",
            top,
            Layout::left_to_right(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.x = p::TOP_GAP * scale;
                for slot in PRESENTER_TOP {
                    let Some((command, label)) = slot.command() else {
                        continue;
                    };
                    let spec = command.spec();
                    let Some(icon) = spec.icon else {
                        continue;
                    };
                    let text = self.l10n.text(label.unwrap_or(spec.label));
                    let tool = PresenterTool::new(&self.look, icon, text, scale)
                        .enabled(self.enabled(command));
                    if ui.add(tool).clicked() {
                        commands.push(command);
                    }
                }
            },
        );
        // The elapsed time with the timer's buttons, and the time of day.
        let row = l.size(p::TIMER_ICON + 2.0 * p::TIMER_GAP);
        let timer = Rect::from_min_size(l.timer(), vec2(l.at(p::CLOCK_RIGHT, 0.0).x, row));
        let running = self.presenter_need(Command::PauseTimer);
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
                    true => Command::PauseTimer,
                    false => Command::ResumeTimer,
                };
                for command in [toggle, Command::RestartTimer] {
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
                        *command,
                        tools_size,
                        p::TOOLS_ICON * scale,
                        |b| b.tool(),
                    ) else {
                        continue;
                    };
                    // The pen and 「기타 슬라이드 쇼 옵션」 open their menus (crate::show_pen).
                    let pressed = match command {
                        Command::Pen => self.pen_menu(&response),
                        Command::MoreOptions => self.more_menu(&response),
                        _ => response.clicked().then_some(*command),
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
                if self.presenter_step(ui, Command::Previous, !first, sides) {
                    commands.push(Command::Previous);
                }
            },
        );
        place(
            ui,
            "next button",
            l.next_button(),
            Layout::left_to_right(Align::Min),
            |ui| {
                if self.presenter_step(ui, Command::Next, !ended, sides) {
                    commands.push(Command::Next);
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
                for command in [Command::NotesLarger, Command::NotesSmaller] {
                    if self.presenter_icon(ui, command, scale, |b| b.notes_size()) {
                        commands.push(command);
                    }
                }
            },
        );
        // The slide strip.
        if let Some(index) = self.strip(ui, &l) {
            self.show_go(index);
        }
        for command in commands {
            self.defer(command);
        }
        pressed
    }

    /// The button of a timer or notes command, its icon 20 points at the layout read.
    fn presenter_icon(
        &self,
        ui: &mut Ui,
        command: Command,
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
        command: Command,
        size: Vec2,
        side: f32,
        style: impl FnOnce(PresenterButton<'_>) -> PresenterButton<'_>,
    ) -> bool {
        let spec = command.spec();
        let Some(icon) = spec.icon else {
            return false;
        };
        let button = PresenterButton::new(&self.look, icon, self.l10n.text(spec.label), size, side)
            .enabled(self.enabled(command))
            .on(self.checked(command));
        ui.add(style(button)).clicked()
    }

    /// The button of `command` as [`Viewer::presenter_icon_sized`] draws it, its response
    /// answered for a menu to open under it; `None` for a command without an icon.
    fn presenter_icon_response(
        &self,
        ui: &mut Ui,
        command: Command,
        size: Vec2,
        side: f32,
        style: impl FnOnce(PresenterButton<'_>) -> PresenterButton<'_>,
    ) -> Option<Response> {
        let spec = command.spec();
        let icon = spec.icon?;
        let button = PresenterButton::new(&self.look, icon, self.l10n.text(spec.label), size, side)
            .enabled(self.enabled(command))
            .on(self.checked(command));
        Some(ui.add(style(button)))
    }

    /// 「이전」 or 「다음」, drawn off where it moves the show nowhere.
    fn presenter_step(
        &self,
        ui: &mut Ui,
        command: Command,
        moves: bool,
        sides: (Vec2, f32),
    ) -> bool {
        let spec = command.spec();
        let Some(icon) = spec.icon else {
            return false;
        };
        let button = PresenterButton::new(
            &self.look,
            icon,
            self.l10n.text(spec.label),
            sides.0,
            sides.1,
        )
        .step()
        .enabled(moves && self.enabled(command));
        ui.add(button).clicked()
    }

    /// Whether the show stands on its first step, whether it stands on its end, and the share
    /// of its slides reached.
    fn show_progress(&self) -> (bool, bool, f32) {
        let Some(show) = &self.show else {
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

    /// The slide strip: every slide of the presentation, the hidden ones faint, the one shown
    /// in the accent border and scrolled to when it changes; only the previews on the screen
    /// are asked of the canvas. The slide pressed.
    fn strip(&mut self, ui: &mut Ui, l: &PresenterLayout) -> Option<usize> {
        let (Some(session), Some(Ok(_))) =
            (&self.shown, self.shown.as_ref().and_then(Shown::deck_fonts))
        else {
            return None;
        };
        let deck = Arc::clone(&session.built()?.deck);
        let (tile, step) = l.strip_tile();
        let scale = l.size(1.0);
        let (width, _) = self.deck_view.canvas.cache().size_ahead(&deck, 0);
        let pixels = f64::from(tile.x * ui.ctx().pixels_per_point()) / width.max(1.0);
        let current = self.showing();
        let moved = self.show.as_mut().is_some_and(|s| {
            let moved = s.strip_at != current;
            s.strip_at = current;
            moved
        });
        let strip = l.strip();
        let mut pressed = None;
        let (canvas, l10n) = (&mut self.deck_view.canvas, &self.l10n);
        place(
            ui,
            "strip",
            strip,
            Layout::left_to_right(Align::Min),
            |ui| {
                scrolled_across(ui, "presenter strip", |ui| {
                    ui.add_space(l.strip_left());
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
        self.show_input(Input::Go(index));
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
