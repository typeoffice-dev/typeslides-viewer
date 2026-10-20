//! `slideglance-viewer [<presentation folder or PPTX file>]`: the viewer in a desktop window.
//! Without an argument it shows the start page: the open dialog, the drop sentence and the
//! recent presentations, kept in the app data folder the editor shares. A presentation folder
//! is shown as its writer changes it on disk, without taking the write lock, so whoever writes
//! it keeps writing it; a PPTX file is imported in memory, read-only. The app font set is the
//! directory `$SLIDEGLANCE_FONTS` names; without one the slides are drawn with no words.
//! 「Export PDF」 writes `<presentation name>.pdf` beside the folder or file, outside what the
//! watch follows. The UI language is the first of the system's languages the viewer supports.
//! The window draws in the look the viewer and the editor share (`slideglance-look`), its UI
//! fonts from the same app font set the slides use.

#[cfg(not(target_arch = "wasm32"))]
use eframe::egui::ViewportBuilder;
#[cfg(not(target_arch = "wasm32"))]
use eframe::{NativeOptions, Result as RunResult};

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> RunResult {
    let (viewer, fonts) = desktop::viewer(
        std::env::args_os().nth(1),
        std::env::var_os("SLIDEGLANCE_FONTS"),
    );
    let title = viewer.window_title();
    let options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(title.as_str())
            .with_inner_size([1280.0, 800.0])
            .with_drag_and_drop(true),
        ..NativeOptions::default()
    };
    eframe::run_native(
        "slideglance-viewer",
        options,
        Box::new(|creation| {
            Ok(Box::new(desktop::Window::new(
                &creation.egui_ctx,
                viewer,
                fonts,
            )))
        }),
    )
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf, absolute};
    use std::sync::Arc;

    use eframe::egui::{Context, Ui, ViewportCommand};
    use eframe::{App, Frame};
    use slideglance_font::{AppFonts, DirectorySource};
    use slideglance_l10n::{Args, Message, choose};
    use slideglance_viewer::app_data::AppData;
    use slideglance_viewer::keys::{
        VIEWER_OPEN_DIALOG_FILTER, VIEWER_OPEN_DIALOG_TITLE, VIEWER_PDF_NO_FOLDER,
        VIEWER_PDF_SAVED, VIEWER_PDF_SAVED_PARTLY, VIEWER_PDF_WRITE_FAILED,
    };
    use slideglance_viewer::recent::RecentKind;
    use slideglance_viewer::{Viewer, readable_fonts, reason};

    /// The window: the viewer, drained of the writer's changes before each frame, with the
    /// open dialog it asks for, the PDF export it hands over, the title last given to the
    /// window and the app font set its UI fonts come from.
    pub struct Window {
        viewer: Viewer,
        title: String,
        fonts: Option<Arc<AppFonts>>,
    }

    impl Window {
        /// The window over `viewer`, the viewer's look applied to `ctx` once: the style, and
        /// the UI fonts of `fonts` in the viewer's UI language.
        pub fn new(ctx: &Context, mut viewer: Viewer, fonts: Option<Arc<AppFonts>>) -> Self {
            if let Some(app) = &fonts {
                let language = viewer.language();
                viewer.look_mut().set_fonts(ctx, app, language);
            }
            viewer.look().apply(ctx);
            let title = viewer.window_title().as_str().to_owned();
            Window {
                viewer,
                title,
                fonts,
            }
        }
    }

    impl App for Window {
        fn logic(&mut self, ctx: &Context, _frame: &mut Frame) {
            self.viewer.logic(ctx);
            // The UI fonts follow the UI language: made again only when it changed.
            let language = self.viewer.language();
            if let Some(app) = &self.fonts
                && self.viewer.look().fonts().map(|(l, _)| l) != Some(language)
            {
                self.viewer.look_mut().set_fonts(ctx, app, language);
            }
        }

        fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
            self.viewer.show(ui);
            let title = self.viewer.window_title();
            if title.as_str() != self.title {
                self.title = title.as_str().to_owned();
                ui.send_viewport_cmd(ViewportCommand::Title(self.title.clone()));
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
                    let file = name_of(&path);
                    let folder = path.parent().map(name_of).unwrap_or_default();
                    let args = Args::new().text("file", &file).text("folder", folder);
                    match std::fs::write(&path, &out.pdf) {
                        Ok(()) if out.undrawn.is_empty() => Message::new(VIEWER_PDF_SAVED, args),
                        Ok(()) => Message::new(
                            VIEWER_PDF_SAVED_PARTLY,
                            args.number("kinds", out.undrawn.len() as f64),
                        ),
                        Err(e) => Message::new(
                            VIEWER_PDF_WRITE_FAILED,
                            Args::new()
                                .text("file", file)
                                .message("reason", reason::write_error(&e)),
                        ),
                    }
                }
                (Ok(_), None) => Message::from(VIEWER_PDF_NO_FOLDER),
                (Err(e), _) => e.message(),
            };
            self.viewer.notify(notice);
        }
    }

    /// The open dialog over the window `parent`: a presentation folder or a PPTX file, or
    /// `None` when it was cancelled. macOS picks either in one dialog. The other desktops'
    /// dialogs pick a file or a folder, not both, so they pick a file: a PPTX file, or a
    /// folder's deck module, which opens its folder ([`Viewer::open_path`]).
    fn open_dialog(viewer: &Viewer, parent: &Frame) -> Option<PathBuf> {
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

    /// The last component of `path`, the name a message calls a file or a folder by.
    fn name_of(path: &Path) -> String {
        absolute(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The viewer with its words in the app font set under `fonts` and the app data of this
    /// system, showing the presentation at `path`, or the start page without one, and the font
    /// set, which the UI fonts come from too; what could not be read is shown in its status
    /// line.
    pub fn viewer(
        path: Option<OsString>,
        fonts: Option<OsString>,
    ) -> (Viewer, Option<Arc<AppFonts>>) {
        let mut viewer = Viewer::default();
        let system = sys_locale::get_locales().collect::<Vec<_>>();
        viewer.set_language(choose(system.iter().map(String::as_str)));
        let set = fonts.map(|dir| readable_fonts(AppFonts::new(DirectorySource::new(dir))));
        let (fonts, unread) = match set {
            Some(Ok(set)) => (Some(set), None),
            Some(Err(why)) => (None, Some(why)),
            None => (None, None),
        };
        viewer.set_app_fonts(fonts.clone());
        if let Some(data) = AppData::system() {
            viewer.set_app_data(data);
        }
        if let Some(path) = path {
            viewer.open_path(Path::new(&path));
        }
        if let Some(message) = unread {
            viewer.fail(message);
        }
        (viewer, fonts)
    }
}
