//! What the viewer gives the desktop's window host: its app as a window's app, the menu bar
//! over its command table, a window's viewport, the file dialogs that open presentations, and
//! its sentences.

use std::sync::Arc;

use crate::host::{DesktopProduct, MenuSlot, Seams};
use eframe::egui::Context;
use slideglance_viewer::commands::ViewerCommand;
#[cfg(target_os = "macos")]
use slideglance_viewer::commands::{MENU_BAR, system_label};
use slideglance_viewer::keys::{VIEWER_FONTS_INSTALLED_ONLY, VIEWER_MENU_FAILED};
use slideglance_viewer::settings::Settings;
use slideglance_viewer::{IMAGE_BUDGET, ImageCache, VIEWER, Viewer};
use typecore_desktop::dialogs::Rfd;
#[cfg(target_os = "macos")]
use typecore_desktop::menu::{MenuBar, MenuTable};
#[cfg(target_os = "macos")]
use typecore_l10n::Message;

use crate::desktop;

/// The extension of a presentation folder's deck module, which the open dialogs of the desktops
/// that pick a file or a folder, not both, pick to open its folder.
const ENTRY_EXTENSION: &str = "tsx";

impl DesktopProduct for Viewer {
    type Settings = Settings;

    fn settings(&self) -> &Settings {
        Viewer::settings(self)
    }

    fn installed_fonts_wanted(&self) -> bool {
        Viewer::settings(self).installed_fonts
    }

    type Images = ImageCache;

    fn images() -> ImageCache {
        ImageCache::new(IMAGE_BUDGET)
    }

    fn share_images(&mut self, images: Arc<ImageCache>) {
        Viewer::share_images(self, images);
    }

    fn press_counts(&mut self, counts: Vec<u32>) {
        Viewer::press_counts(self, counts);
    }

    fn follows_pointer_path(&self) -> bool {
        Viewer::follows_pointer_path(self)
    }

    fn reread_app_data(&mut self) {
        Viewer::reread_app_data(self);
    }

    fn installed_fonts_changed(&mut self) {
        Viewer::installed_fonts_changed(self);
    }
}

/// The system's: the menu bar of the platform, the viewer of [`desktop::configured`], its
/// window viewport and the dialogs that open presentations.
#[must_use]
pub fn system() -> Seams<Viewer> {
    Seams {
        menu: system_menu,
        app: desktop::configured,
        viewport: desktop::viewport,
        dialogs: Rfd::new(VIEWER.open_extensions, ENTRY_EXTENSION),
        installed_only: VIEWER_FONTS_INSTALLED_ONLY,
        menu_failed: VIEWER_MENU_FAILED,
    }
}

/// The macOS menu bar built over `first` and made the app's; when it cannot be, the app runs
/// without it and `first` says why in its status line.
#[cfg(target_os = "macos")]
fn system_menu(ctx: &Context, first: &mut Viewer) -> MenuSlot<ViewerCommand> {
    let table = MenuTable {
        bar: MENU_BAR,
        system_label,
    };
    match MenuBar::new(ctx, &*first, table) {
        Ok(menu) => Some(menu),
        Err(_) => {
            first.notify(Message::from(VIEWER_MENU_FAILED));
            None
        }
    }
}

/// Other systems have no menu bar of the app's own.
#[cfg(not(target_os = "macos"))]
fn system_menu(_ctx: &Context, _first: &mut Viewer) -> MenuSlot<ViewerCommand> {
    MenuSlot::default()
}
