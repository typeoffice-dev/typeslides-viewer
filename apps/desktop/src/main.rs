//! `slideglance-viewer <deck folder>`: the viewer in a desktop window. It shows the deck and
//! follows what its writer changes on disk without taking the write lock, so whoever writes
//! the deck keeps writing it. The app font set is the directory `$SLIDEGLANCE_FONTS` names;
//! without one the slides are drawn with no words. 「Export PDF」 opens the viewer's dialog,
//! which starts at the deck folder's name and the folder beside it; the save dialog, showing
//! the file in the Finder and opening it are the system's, through the `export` module. The UI
//! language is the first of the system's languages the viewer supports.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let viewer = desktop::viewer(
        std::env::args_os().nth(1),
        std::env::var_os("SLIDEGLANCE_FONTS"),
    );
    let title = viewer
        .localizer()
        .text(slideglance_viewer::keys::VIEWER_WINDOW_TITLE);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(title.as_str())
            .with_inner_size([1280.0, 800.0]),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "slideglance-viewer",
        options,
        Box::new(|_creation| Ok(Box::new(desktop::Window { viewer }))),
    )
}

#[cfg(not(target_arch = "wasm32"))]
mod export;

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::sync::Arc;

    use eframe::egui;
    use slideglance_font::{AppFonts, DirectorySource};
    use slideglance_l10n::{Args, Message, choose};
    use slideglance_session::Session;
    use slideglance_viewer::keys::{VIEWER_OPEN_FAILED, VIEWER_USAGE};
    use slideglance_viewer::{Viewer, readable_fonts};

    use crate::export::Host;

    /// The window: the viewer, drained of the writer's changes before each frame.
    pub struct Window {
        pub viewer: Viewer,
    }

    impl eframe::App for Window {
        fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            self.viewer.logic(ctx);
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            self.viewer.show(ui);
        }
    }

    /// The viewer over the deck folder `deck`, its words in the app font set under `fonts`,
    /// and its PDF export started from the deck folder; what could not be opened is shown in
    /// its status line.
    pub fn viewer(deck: Option<OsString>, fonts: Option<OsString>) -> Viewer {
        let mut viewer = Viewer::default();
        let system = sys_locale::get_locales().collect::<Vec<_>>();
        viewer.set_language(choose(system.iter().map(String::as_str)));
        let set = fonts.map(|dir| readable_fonts(AppFonts::new(DirectorySource::new(dir))));
        let (fonts, unread) = match set {
            Some(Ok(set)) => (Some(set), None),
            Some(Err(why)) => (None, Some(why)),
            None => (None, None),
        };
        let Some(root) = deck.map(PathBuf::from) else {
            viewer.fail(VIEWER_USAGE);
            return viewer;
        };
        viewer.set_export_host(Arc::new(Host::new(root.clone())));
        match Session::view(&root, fonts) {
            Ok(session) => viewer.open(session),
            Err(e) => viewer.fail(Message::new(
                VIEWER_OPEN_FAILED,
                Args::new().text("path", root.display()).text("error", e),
            )),
        }
        if let Some(message) = unread {
            viewer.fail(message);
        }
        viewer
    }
}
