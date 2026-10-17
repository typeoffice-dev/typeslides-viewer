//! The SlideGlance viewer on the desktop: `slideglance-viewer <deck folder>` shows the deck
//! and follows the changes its writer makes. It takes no write lock, so the editor or the
//! author's own tools keep writing the deck while it is shown. The app font set is read from
//! `$SLIDEGLANCE_FONTS`; without it the slides are drawn with no words.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    use std::path::PathBuf;
    use std::sync::Arc;

    use slideglance_font::{AppFonts, DirectorySource};
    use slideglance_session::Session;
    use slideglance_viewer::Viewer;

    struct App {
        viewer: Viewer,
    }

    impl eframe::App for App {
        fn logic(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
            self.viewer.logic(ctx);
        }

        fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
            self.viewer.show(ui);
        }
    }

    let mut viewer = Viewer::default();
    let (fonts, font_failure) = match std::env::var_os("SLIDEGLANCE_FONTS") {
        Some(dir) => match AppFonts::new(DirectorySource::new(dir)) {
            Ok(fonts) => (Some(Arc::new(fonts)), None),
            Err(e) => (None, Some(format!("The app font set: {e}"))),
        },
        None => (None, None),
    };
    match std::env::args_os().nth(1).map(PathBuf::from) {
        Some(root) => match Session::view(&root, fonts) {
            Ok(session) => viewer.open(session),
            Err(e) => viewer.fail(format!("{}: {e}", root.display())),
        },
        None => viewer.fail("usage: slideglance-viewer <deck folder>"),
    }
    if let Some(failure) = font_failure {
        viewer.fail(failure);
    }
    eframe::run_native(
        "SlideGlance Viewer",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(App { viewer }))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
