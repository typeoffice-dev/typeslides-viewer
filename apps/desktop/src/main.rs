//! `slideglance-viewer <deck folder>`: the viewer in a desktop window. It shows the deck and
//! follows what its writer changes on disk without taking the write lock, so whoever writes
//! the deck keeps writing it. The app font set is the directory `$SLIDEGLANCE_FONTS` names;
//! without one the slides are drawn with no words. The PDF export writes `<deck folder>.pdf`
//! beside the deck folder, outside what the watch follows. The UI language is the first of
//! the system's languages the viewer supports. The window draws in the look the viewer and the
//! editor share (`slideglance-look`), its UI fonts from the same app font set the slides use.

#[cfg(not(target_arch = "wasm32"))]
use eframe::egui::ViewportBuilder;
#[cfg(not(target_arch = "wasm32"))]
use eframe::{NativeOptions, Result as RunResult};

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> RunResult {
    let (viewer, pdf, fonts) = desktop::viewer(
        std::env::args_os().nth(1),
        std::env::var_os("SLIDEGLANCE_FONTS"),
    );
    let title = viewer
        .localizer()
        .text(slideglance_viewer::keys::VIEWER_WINDOW_TITLE);
    let options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(title.as_str())
            .with_inner_size([1280.0, 800.0]),
        ..NativeOptions::default()
    };
    eframe::run_native(
        "slideglance-viewer",
        options,
        Box::new(|creation| {
            Ok(Box::new(desktop::Window::new(
                &creation.egui_ctx,
                viewer,
                pdf,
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

    use eframe::egui::{Context, Ui};
    use eframe::{App, Frame};
    use slideglance_font::{AppFonts, DirectorySource};
    use slideglance_l10n::{Args, Message, choose};
    use slideglance_session::Session;
    use slideglance_viewer::keys::{
        VIEWER_OPEN_FAILED_FOLDER, VIEWER_PDF_NO_FOLDER, VIEWER_PDF_SAVED, VIEWER_PDF_SAVED_PARTLY,
        VIEWER_PDF_WRITE_FAILED, VIEWER_USAGE,
    };
    use slideglance_viewer::{Viewer, readable_fonts, reason};

    /// The window: the viewer, drained of the writer's changes before each frame, where its
    /// PDF export is written, and the app font set its UI fonts come from.
    pub struct Window {
        viewer: Viewer,
        pdf: Option<PathBuf>,
        fonts: Option<Arc<AppFonts>>,
    }

    impl Window {
        /// The window over `viewer`, the viewer's look applied to `ctx` once: the style, and
        /// the UI fonts of `fonts` in the viewer's UI language.
        pub fn new(
            ctx: &Context,
            mut viewer: Viewer,
            pdf: Option<PathBuf>,
            fonts: Option<Arc<AppFonts>>,
        ) -> Self {
            if let Some(app) = &fonts {
                let language = viewer.language();
                viewer.look_mut().set_fonts(ctx, app, language);
            }
            viewer.look().apply(ctx);
            Window { viewer, pdf, fonts }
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

        fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
            self.viewer.show(ui);
            let Some(exported) = self.viewer.take_pdf() else {
                return;
            };
            let notice = match (exported, &self.pdf) {
                (Ok(out), Some(path)) => {
                    let file = name_of(path);
                    let folder = path.parent().map(name_of).unwrap_or_default();
                    let args = Args::new().text("file", &file).text("folder", folder);
                    match std::fs::write(path, &out.pdf) {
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

    /// The last component of `path`, the name a message calls a file or a folder by.
    fn name_of(path: &Path) -> String {
        absolute(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The viewer over the deck folder `deck`, its words in the app font set under `fonts`,
    /// the file its PDF export is written to, and the font set, which the UI fonts come from
    /// too; what could not be opened is shown in its status line.
    pub fn viewer(
        deck: Option<OsString>,
        fonts: Option<OsString>,
    ) -> (Viewer, Option<PathBuf>, Option<Arc<AppFonts>>) {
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
            return (viewer, None, fonts);
        };
        let pdf = root.file_name().map(|name| {
            let mut file = name.to_os_string();
            file.push(".pdf");
            root.with_file_name(file)
        });
        match Session::view(&root, fonts.clone()) {
            Ok(session) => viewer.open(session),
            Err(e) => viewer.fail(Message::new(
                VIEWER_OPEN_FAILED_FOLDER,
                Args::new()
                    .text("name", name_of(&root))
                    .message("reason", reason::session_error(&e)),
            )),
        }
        if let Some(message) = unread {
            viewer.fail(message);
        }
        (viewer, pdf, fonts)
    }
}
