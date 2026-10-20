//! `slideglance-viewer [<presentation folder or PPTX file>]`: the viewer in a desktop window.
//! Without an argument it shows the start page: the open dialog, the drop sentence and the
//! recent presentations, kept in the app data folder the editor shares. A presentation folder
//! is shown as its writer changes it on disk, without taking the write lock, so whoever writes
//! it keeps writing it; a PPTX file is imported in memory, read-only. The app font set is the
//! directory `$SLIDEGLANCE_FONTS` names; without one the slides are drawn with no words.
//! 「Export PDF」 writes `<presentation name>.pdf` beside the folder or file, outside what the
//! watch follows. The UI language is the first of the system's languages the viewer supports.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let viewer = desktop::viewer(
        std::env::args_os().nth(1),
        std::env::var_os("SLIDEGLANCE_FONTS"),
    );
    let title = viewer.window_title();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(title.as_str())
            .with_inner_size([1280.0, 800.0])
            .with_drag_and_drop(true),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "slideglance-viewer",
        options,
        Box::new(|_creation| {
            Ok(Box::new(desktop::Window {
                viewer,
                title: title.as_str().to_owned(),
            }))
        }),
    )
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use eframe::egui;
    use slideglance_font::{AppFonts, DirectorySource};
    use slideglance_l10n::{Args, Message, choose};
    use slideglance_viewer::app_data::AppData;
    use slideglance_viewer::keys::{
        VIEWER_OPEN_DIALOG_FILTER, VIEWER_OPEN_DIALOG_TITLE, VIEWER_PDF_FAILED,
        VIEWER_PDF_NO_FOLDER, VIEWER_PDF_SAVED, VIEWER_PDF_SAVED_PARTLY, VIEWER_PDF_WRITE_FAILED,
    };
    use slideglance_viewer::recent::RecentKind;
    use slideglance_viewer::{Viewer, readable_fonts};

    /// The window: the viewer, drained of the writer's changes before each frame, with the
    /// open dialog it asks for and the PDF export it hands over.
    pub struct Window {
        pub viewer: Viewer,
        /// The title last given to the window.
        pub title: String,
    }

    impl eframe::App for Window {
        fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            self.viewer.logic(ctx);
        }

        fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
            self.viewer.show(ui);
            let title = self.viewer.window_title();
            if title.as_str() != self.title {
                self.title = title.as_str().to_owned();
                ui.send_viewport_cmd(egui::ViewportCommand::Title(self.title.clone()));
            }
            if self.viewer.take_open_request()
                && let Some(path) = open_dialog(&self.viewer, frame)
            {
                self.viewer.open_path(&path);
            }
            let Some(exported) = self.viewer.take_pdf() else {
                return;
            };
            let notice = match (exported, pdf_path(&self.viewer)) {
                (Ok(out), Some(path)) => {
                    let args = Args::new().text("path", path.display());
                    match std::fs::write(&path, &out.pdf) {
                        Ok(()) if out.undrawn.is_empty() => Message::new(VIEWER_PDF_SAVED, args),
                        Ok(()) => Message::new(
                            VIEWER_PDF_SAVED_PARTLY,
                            args.number("kinds", out.undrawn.len() as f64),
                        ),
                        Err(e) => Message::new(VIEWER_PDF_WRITE_FAILED, args.text("error", e)),
                    }
                }
                (Ok(_), None) => Message::from(VIEWER_PDF_NO_FOLDER),
                (Err(e), _) => Message::new(VIEWER_PDF_FAILED, Args::new().text("error", e)),
            };
            self.viewer.notify(notice);
        }
    }

    /// The open dialog over the window `parent`: a presentation folder or a PPTX file, or
    /// `None` when it was cancelled. macOS picks either in one dialog. The other desktops'
    /// dialogs pick a file or a folder, not both, so they pick a file: a PPTX file, or a
    /// folder's deck module, which opens its folder ([`Viewer::open_path`]).
    fn open_dialog(viewer: &Viewer, parent: &eframe::Frame) -> Option<PathBuf> {
        let l10n = viewer.localizer();
        let dialog = rfd::FileDialog::new()
            .set_title(l10n.text(VIEWER_OPEN_DIALOG_TITLE).as_str())
            .set_parent(parent);
        #[cfg(target_os = "macos")]
        let picked = dialog
            .add_filter(l10n.text(VIEWER_OPEN_DIALOG_FILTER).as_str(), &["pptx"])
            .pick_file_or_folder();
        #[cfg(not(target_os = "macos"))]
        let picked = dialog
            .add_filter(
                l10n.text(VIEWER_OPEN_DIALOG_FILTER).as_str(),
                &["pptx", "tsx"],
            )
            .pick_file();
        picked
    }

    /// Where the PDF of the presentation shown is written: `<name>.pdf` beside its folder or
    /// file.
    fn pdf_path(viewer: &Viewer) -> Option<PathBuf> {
        let (path, kind) = viewer.opened()?;
        let mut file = match kind {
            RecentKind::Folder => path.file_name()?.to_os_string(),
            RecentKind::Pptx => path.file_stem()?.to_os_string(),
        };
        file.push(".pdf");
        Some(path.with_file_name(file))
    }

    /// The viewer with its words in the app font set under `fonts` and the recent list of
    /// the app data folder, showing the presentation at `path`, or the start page without
    /// one; what could not be read is shown in its status line.
    pub fn viewer(path: Option<OsString>, fonts: Option<OsString>) -> Viewer {
        let mut viewer = Viewer::default();
        let system = sys_locale::get_locales().collect::<Vec<_>>();
        viewer.set_language(choose(system.iter().map(String::as_str)));
        let set = fonts.map(|dir| readable_fonts(AppFonts::new(DirectorySource::new(dir))));
        let (fonts, unread) = match set {
            Some(Ok(set)) => (Some(set), None),
            Some(Err(why)) => (None, Some(why)),
            None => (None, None),
        };
        viewer.set_app_fonts(fonts);
        if let Some(data) = AppData::system() {
            viewer.set_app_data(data);
        }
        if let Some(path) = path {
            viewer.open_path(Path::new(&path));
        }
        if let Some(message) = unread {
            viewer.fail(message);
        }
        viewer
    }
}
