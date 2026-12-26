//! Where a show stands on the system's displays (viewer.md 「두 디스플레이」), shared by the apps
//! that run the show: the displays read ([`SystemDisplays`]), the app's window put where the view
//! shown stands ([`ShowWindow`]), and the slide show in a viewport of its own on the audience's
//! display ([`audience_viewport`]).
//!
//! macOS and Windows read the displays through `display-info`, which lists them as winit does
//! (`CGGetActiveDisplayList`, `EnumDisplayMonitors`) and names them as the system's display
//! settings do. Elsewhere no display is read: the presenter view stays in the window and the
//! slide show takes the whole of the window's display.

use egui::{Context, Rect, Ui, ViewportBuilder, ViewportCommand, ViewportId};
#[cfg(all(
    any(target_os = "macos", target_os = "windows"),
    not(target_arch = "wasm32")
))]
use egui::{pos2, vec2};

use super::{AUDIENCE, DisplayHost, DisplayInfo, WindowScreen};

/// The system's displays, in the order winit lists its monitors, which is the index a viewport
/// is put on.
pub struct SystemDisplays;

impl DisplayHost for SystemDisplays {
    #[cfg(all(
        any(target_os = "macos", target_os = "windows"),
        not(target_arch = "wasm32")
    ))]
    fn displays(&self) -> Vec<DisplayInfo> {
        listed()
            .into_iter()
            .map(|d| DisplayInfo {
                name: match d.friendly_name.is_empty() {
                    true => d.name,
                    false => d.friendly_name,
                },
                main: d.is_primary,
            })
            .collect()
    }

    #[cfg(not(all(
        any(target_os = "macos", target_os = "windows"),
        not(target_arch = "wasm32")
    )))]
    fn displays(&self) -> Vec<DisplayInfo> {
        Vec::new()
    }
}

impl SystemDisplays {
    /// Where the display at the place `index` of the list stands, in the system's points from the
    /// main display's upper left corner; `None` when no display is there or none is read.
    #[cfg(all(
        any(target_os = "macos", target_os = "windows"),
        not(target_arch = "wasm32")
    ))]
    #[must_use]
    pub fn bounds(index: usize) -> Option<Rect> {
        listed().get(index).map(|d| {
            Rect::from_min_size(
                pos2(d.x as f32, d.y as f32),
                vec2(d.width as f32, d.height as f32),
            )
        })
    }

    /// No display is read here.
    #[cfg(not(all(
        any(target_os = "macos", target_os = "windows"),
        not(target_arch = "wasm32")
    )))]
    #[must_use]
    pub fn bounds(_: usize) -> Option<Rect> {
        None
    }
}

/// The system's displays as it lists them; none when they cannot be read.
#[cfg(all(
    any(target_os = "macos", target_os = "windows"),
    not(target_arch = "wasm32")
))]
fn listed() -> Vec<display_info::DisplayInfo> {
    display_info::DisplayInfo::all().unwrap_or_else(|why| {
        log::warn!("the displays could not be read: {why}");
        Vec::new()
    })
}

/// Where a show put the app's window, and what the window goes back to after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShowWindow {
    /// The place it was put last.
    at: WindowScreen,
    /// Whether it was in full screen before it was put anywhere.
    was_full: bool,
    /// Whether it was put on a display by its index since, for which it leaves the full screen
    /// it was in.
    moved: bool,
}

impl ShowWindow {
    /// The place the window was put last.
    #[must_use]
    pub fn at(&self) -> WindowScreen {
        self.at
    }

    /// Puts the window where `screen` says when that is not where it was put last: back as the
    /// person placed it, on the whole of its display, or on the whole of the display at an
    /// index. A window that was in full screen goes back into it.
    pub fn place(&mut self, ui: &Ui, screen: WindowScreen) {
        if screen == self.at {
            return;
        }
        if self.at == WindowScreen::Window {
            self.was_full = ui.input(|i| i.viewport().fullscreen) == Some(true);
            self.moved = false;
        }
        self.at = screen;
        match screen {
            WindowScreen::Window => {
                if self.moved || !self.was_full {
                    ui.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                }
                if self.moved && self.was_full {
                    ui.send_viewport_cmd(ViewportCommand::Fullscreen(true));
                }
            }
            WindowScreen::Full => ui.send_viewport_cmd(ViewportCommand::Fullscreen(true)),
            WindowScreen::On(index) => {
                self.moved = true;
                ui.send_viewport_cmd(ViewportCommand::SetMonitor(index));
            }
        }
    }
}

/// The slide show in a viewport of its own on the display `monitor`, titled `title`, beside
/// the presenter view: ordered in front without taking the keyboard. `draw` draws it, given the
/// presenter view's viewport, to which its keys are handed back.
pub fn audience_viewport(
    ctx: &Context,
    title: &str,
    monitor: usize,
    mut draw: impl FnMut(&mut Ui, ViewportId),
) {
    let builder = ViewportBuilder::default()
        .with_title(title)
        .with_decorations(false)
        // The slide show is ordered in front without taking the keyboard: the presenter view
        // keeps it.
        .with_active(false)
        .with_monitor(monitor);
    let presenter = ctx.viewport_id();
    ctx.show_viewport_immediate(ViewportId::from_hash_of(AUDIENCE), builder, |ui, _| {
        draw(ui, presenter);
    });
}
