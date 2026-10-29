//! The system's displays for the viewer's slide show and presenter view
//! ([`slideglance_viewer::presenter::DisplayHost`]): each display's name and whether it is the
//! main one, in the order winit lists its monitors, which is the index a viewport is put on.
//!
//! macOS and Windows read them through `display-info`, which lists them as winit does
//! (`CGGetActiveDisplayList`, `EnumDisplayMonitors`) and names them as the system's display
//! settings do. Elsewhere no display is read: the presenter view stays in the window and the
//! slide show takes the whole of the window's display.

use slideglance_viewer::presenter::{DisplayHost, DisplayInfo};

/// The system's displays.
pub struct Displays;

impl DisplayHost for Displays {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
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

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn displays(&self) -> Vec<DisplayInfo> {
        Vec::new()
    }
}
