//! The presenter view's displays and window (viewer.md 「보기」 발표자 보기, 「두 디스플레이」):
//! the displays the app tells the viewer of ([`DisplayHost`]), read when a show starts, and the
//! window put where the view shown stands. The presenter view itself is the shared show's
//! (`slideglance_panels::show`).

use std::sync::Arc;

use egui::{Ui, ViewportCommand};
pub use slideglance_panels::show::{
    AUDIENCE, DisplayHost, DisplayInfo, Screens, WindowScreen, screens_for,
};

use crate::Viewer;
use crate::commands::Command;
use crate::show_host::slot_of;

impl Viewer {
    /// Tells the viewer how to read the system's displays.
    pub fn set_display_host(&mut self, host: Arc<dyn DisplayHost>) {
        self.slides.display_host = Some(host);
    }

    /// Sets how the viewer reads the time of day, in seconds since midnight, when a show
    /// starts: the system's clock in its time zone unless set.
    pub fn set_time_of_day(&mut self, read: fn() -> Option<u32>) {
        self.slides.time_of_day = read;
    }

    /// The displays connected now; none without a host.
    pub(crate) fn displays(&self) -> Vec<DisplayInfo> {
        self.slides
            .display_host
            .as_ref()
            .map(|h| h.displays())
            .unwrap_or_default()
    }

    /// Where the window stands for the view shown.
    pub(crate) fn window_screen(&self) -> WindowScreen {
        self.show_on_screen().map_or(WindowScreen::Window, |show| {
            show.window_screen(self.slides.view)
        })
    }

    /// Whether one of the presenter view's commands runs now, beyond its view.
    pub(crate) fn presenter_need(&self, command: Command) -> bool {
        let (Some(show), Some(slot)) = (self.show_on_screen(), slot_of(command)) else {
            return false;
        };
        show.presenter_need(slot, self.slides.view)
    }

    /// Puts the window where [`Viewer::window_screen`] says, when that changed.
    pub(crate) fn place_window(&mut self, ui: &Ui) {
        let screen = self.window_screen();
        if screen == self.slides.screen {
            return;
        }
        self.slides.screen = screen;
        let command = match screen {
            WindowScreen::Window => ViewportCommand::Fullscreen(false),
            WindowScreen::Full => ViewportCommand::Fullscreen(true),
            WindowScreen::On(index) => ViewportCommand::SetMonitor(index),
        };
        ui.send_viewport_cmd(command);
    }
}
