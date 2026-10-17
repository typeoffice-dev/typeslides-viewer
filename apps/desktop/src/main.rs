//! `slideglance-viewer <deck folder>`: the viewer in a desktop window. It shows the deck and
//! follows what its writer changes on disk without taking the write lock, so whoever writes
//! the deck keeps writing it. The app font set is the directory `$SLIDEGLANCE_FONTS` names;
//! without one the slides are drawn with no words. 「Export PDF」 writes `<deck folder>.pdf`
//! beside the deck folder, outside what the watch follows.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let (viewer, pdf) = desktop::viewer(
        std::env::args_os().nth(1),
        std::env::var_os("SLIDEGLANCE_FONTS"),
    );
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("SlideGlance Viewer")
            .with_inner_size([1280.0, 800.0]),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "slideglance-viewer",
        options,
        Box::new(|_creation| Ok(Box::new(desktop::Window { viewer, pdf }))),
    )
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::sync::Arc;

    use eframe::egui;
    use slideglance_font::{AppFonts, DirectorySource};
    use slideglance_session::Session;
    use slideglance_viewer::Viewer;

    /// The window: the viewer, drained of the writer's changes before each frame, and where
    /// its PDF export is written.
    pub struct Window {
        pub viewer: Viewer,
        pub pdf: Option<PathBuf>,
    }

    impl eframe::App for Window {
        fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            self.viewer.logic(ctx);
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            self.viewer.show(ui);
            let Some(exported) = self.viewer.take_pdf() else {
                return;
            };
            let notice = match (exported, &self.pdf) {
                (Ok(out), Some(path)) => match std::fs::write(path, &out.pdf) {
                    Ok(()) if out.undrawn.is_empty() => format!("Saved {}", path.display()),
                    Ok(()) => format!(
                        "Saved {}; {} kinds of content left out of some pages",
                        path.display(),
                        out.undrawn.len()
                    ),
                    Err(e) => format!("{}: {e}", path.display()),
                },
                (Ok(_), None) => "No deck folder to save the PDF beside".to_string(),
                (Err(e), _) => format!("The PDF: {e}"),
            };
            self.viewer.notify(notice);
        }
    }

    /// The viewer over the deck folder `deck`, its words in the app font set under `fonts`,
    /// and the file its PDF export is written to; what could not be opened is shown in its
    /// status line.
    pub fn viewer(deck: Option<OsString>, fonts: Option<OsString>) -> (Viewer, Option<PathBuf>) {
        let mut viewer = Viewer::default();
        let (fonts, unread) = match fonts.map(|dir| AppFonts::new(DirectorySource::new(dir))) {
            Some(Ok(set)) => (Some(Arc::new(set)), None),
            Some(Err(e)) => (None, Some(format!("The app font set: {e}"))),
            None => (None, None),
        };
        let Some(root) = deck.map(PathBuf::from) else {
            viewer.fail("Give the deck folder: slideglance-viewer <deck folder>");
            return (viewer, None);
        };
        let pdf = root.file_name().map(|name| {
            let mut file = name.to_os_string();
            file.push(".pdf");
            root.with_file_name(file)
        });
        match Session::view(&root, fonts) {
            Ok(session) => viewer.open(session),
            Err(e) => viewer.fail(format!("{}: {e}", root.display())),
        }
        if let Some(message) = unread {
            viewer.fail(message);
        }
        (viewer, pdf)
    }
}
