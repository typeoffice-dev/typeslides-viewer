//! What the viewer gives the desktop's window host: its app as a window's app, the menu bar
//! over its command table, a window's viewport, the file dialogs that open presentations, and
//! its sentences.

use std::sync::Arc;

use eframe::egui::Context;
use typecore_desktop::dialogs::Rfd;
use typecore_desktop::host::{DesktopProduct, MenuSlot, Seams};
#[cfg(target_os = "macos")]
use typecore_desktop::menu::{MenuBar, MenuTable};
#[cfg(target_os = "macos")]
use typecore_l10n::Message;
use typeslides_panels::keys::VIEWER_FONTS_INSTALLED_ONLY;
use typeslides_viewer::commands::ViewerCommand;
#[cfg(target_os = "macos")]
use typeslides_viewer::commands::{MENU_BAR, system_label};
use typeslides_viewer::keys::VIEWER_MENU_FAILED;
use typeslides_viewer::settings::Settings;
use typeslides_viewer::{IMAGE_BUDGET, ImageCache, VIEWER, Viewer};

use crate::desktop;

/// The extension of a presentation folder's deck module, which the open dialogs of the desktops
/// that pick a file or a folder, not both, pick to open its folder.
const ENTRY_EXTENSION: &str = "tsx";

/// The viewer as the desktop's window host takes it: each window holds a [`Viewer`].
pub struct ViewerDesktop;

impl DesktopProduct for ViewerDesktop {
    type App = Viewer;
    type Settings = Settings;

    fn settings(app: &Viewer) -> &Settings {
        app.settings()
    }

    fn installed_fonts_wanted(app: &Viewer) -> bool {
        app.settings().installed_fonts
    }

    type Images = ImageCache;

    fn images() -> ImageCache {
        ImageCache::new(IMAGE_BUDGET)
    }

    fn share_images(app: &mut Viewer, images: Arc<ImageCache>) {
        app.share_images(images);
    }

    fn press_counts(app: &mut Viewer, counts: Vec<u32>) {
        app.press_counts(counts);
    }

    fn follows_pointer_path(app: &Viewer) -> bool {
        app.follows_pointer_path()
    }

    fn reread_app_data(app: &mut Viewer) {
        app.reread_app_data();
    }

    fn installed_fonts_changed(app: &mut Viewer) {
        app.installed_fonts_changed();
    }
}

/// The system's: the menu bar of the platform, the viewer of [`desktop::configured`], its
/// window viewport and the dialogs that open presentations.
#[must_use]
pub fn system() -> Seams<ViewerDesktop> {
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
