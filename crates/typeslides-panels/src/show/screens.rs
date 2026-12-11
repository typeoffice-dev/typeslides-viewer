//! Where a show stands on the system's displays (viewer.md 「두 디스플레이」), shared by the apps
//! that run the show: the displays read ([`SystemDisplays`]), the app's window put where the view
//! shown stands ([`place_window`]), and the slide show in a viewport of its own on the audience's
//! display ([`audience_viewport`]).
//!
//! macOS and Windows read the displays through `display-info`, which lists them as winit does
//! (`CGGetActiveDisplayList`, `EnumDisplayMonitors`) and names them as the system's display
//! settings do. Elsewhere no display is read: the presenter view stays in the window and the
//! slide show takes the whole of the window's display.

use egui::{Context, Ui, ViewportBuilder, ViewportCommand, ViewportId};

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
        match display_info::DisplayInfo::all() {
            Ok(all) => all
                .into_iter()
                .map(|d| DisplayInfo {
                    name: match d.friendly_name.is_empty() {
                        true => d.name,
                        false => d.friendly_name,
                    },
                    main: d.is_primary,
                })
                .collect(),
            Err(why) => {
                log::warn!("the displays could not be read: {why}");
                Vec::new()
            }
        }
    }

    #[cfg(not(all(
        any(target_os = "macos", target_os = "windows"),
        not(target_arch = "wasm32")
    )))]
    fn displays(&self) -> Vec<DisplayInfo> {
        Vec::new()
    }
}

/// Puts the window where `screen` says when it differs from `last`, the place it was put last:
/// back as the person placed it, on the whole of its display, or on the whole of the display
/// at an index.
pub fn place_window(ui: &Ui, screen: WindowScreen, last: &mut WindowScreen) {
    if screen == *last {
        return;
    }
    *last = screen;
    let command = match screen {
        WindowScreen::Window => ViewportCommand::Fullscreen(false),
        WindowScreen::Full => ViewportCommand::Fullscreen(true),
        WindowScreen::On(index) => ViewportCommand::SetMonitor(index),
    };
    ui.send_viewport_cmd(command);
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
