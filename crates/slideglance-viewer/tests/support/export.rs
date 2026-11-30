//! What the tests of the PDF export share: a host that records what the viewer asks of the
//! system, the canvas's test deck opened as a viewer, and the screenshots of the frames.
#![allow(dead_code)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::Theme;
use egui_kittest::Harness;
use slideglance_doc::ENTRY;
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_session::SlidesSession;
use slideglance_viewer::Viewer;
use typecore_app::AppCore;
use typecore_app::export::ExportDefaults;
use typecore_app::export::ExportHost;
use typecore_l10n::Language;
use typecore_session::Session;

use super::drawn;

/// The window the frames are drawn in.
pub const WINDOW: [f32; 2] = [1280.0, 800.0];

/// A host standing in for the system: it writes down every file shown or opened.
pub struct RecordingHost {
    pub defaults: ExportDefaults,
    pub revealed: Mutex<Vec<PathBuf>>,
    pub opened: Mutex<Vec<PathBuf>>,
    pub fail_system_calls: bool,
}

impl RecordingHost {
    pub fn new(document_name: &str, folder: Option<&Path>) -> Arc<Self> {
        Arc::new(RecordingHost {
            defaults: ExportDefaults {
                document_name: document_name.to_string(),
                folder: folder.map(Path::to_path_buf),
            },
            revealed: Mutex::new(Vec::new()),
            opened: Mutex::new(Vec::new()),
            fail_system_calls: false,
        })
    }
}

impl ExportHost for RecordingHost {
    fn defaults(&self) -> ExportDefaults {
        self.defaults.clone()
    }

    fn reveal(&self, file: &Path) -> io::Result<()> {
        self.revealed.lock().unwrap().push(file.to_path_buf());
        match self.fail_system_calls {
            true => Err(io::Error::other("no file manager")),
            false => Ok(()),
        }
    }

    fn open(&self, file: &Path) -> io::Result<()> {
        self.opened.lock().unwrap().push(file.to_path_buf());
        match self.fail_system_calls {
            true => Err(io::Error::other("no PDF app")),
            false => Ok(()),
        }
    }
}

/// The canvas's test deck (three slides, the third hidden from the show) as a viewer showing
/// Korean.
pub fn viewer_over(deck: &Path, app: Arc<slideglance_font::AppFonts>) -> Viewer {
    let files = slideglance_doc::read_folder(deck).unwrap();
    let mut viewer = Viewer::new(Session::view_files(files, ENTRY, Some(app)));
    viewer.set_language(Language::Korean);
    viewer
}

/// A window around `viewer`, drawn in its own look with the UI fonts made from the app font
/// set: the Korean face draws Latin too, so every text of both languages has its glyphs. Its
/// slides are drawn when it returns.
pub fn window(viewer: Viewer) -> Harness<'static, Viewer> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    let app = AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads");
    let mut viewer = viewer;
    let language = viewer.language();
    let made = viewer
        .look_mut()
        .set_fonts(&egui::Context::default(), &app, language)
        .definitions
        .clone();
    viewer.look().apply(&egui::Context::default());
    let mut window = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(egui::vec2(WINDOW[0], WINDOW[1]))
        .with_context_setup(move |ctx| ctx.set_fonts(made.clone()))
        .wgpu()
        .build_ui_state(|ui, viewer: &mut Viewer| viewer.show(ui), viewer);
    // A press and its release are two frames of the harness: a slide landing in either of them
    // would swallow the click, so every test starts from a window whose slides are drawn.
    drawn::settle(&mut window, |viewer| viewer);
    window
}

/// A window around `viewer` drawn with `fonts`, which the viewer's own look leaves alone: the
/// look counts as applied to another context first, so the frame does not apply it over them.
pub fn window_in_fonts(
    viewer: Viewer,
    size: [f32; 2],
    fonts: egui::FontDefinitions,
) -> Harness<'static, Viewer> {
    viewer.look().apply(&egui::Context::default());
    // The look's bold family has the faces of the regular one when the fonts name none.
    let mut fonts = fonts;
    let regular = fonts.families[&egui::FontFamily::Proportional].clone();
    fonts
        .families
        .entry(typecore_look::fonts::bold())
        .or_insert(regular);
    Harness::builder()
        .with_theme(Theme::Light)
        .with_size(egui::vec2(size[0], size[1]))
        .with_context_setup(move |ctx| ctx.set_fonts(fonts.clone()))
        .build_ui_state(|ui, viewer: &mut Viewer| viewer.show(ui), viewer)
}

/// Writes the frame `window` shows to `<target>/kittest-screenshots/viewer/<name>.png`, for
/// review. A machine with no graphics adapter cannot render, and the frame is then checked by
/// its tree alone.
pub fn shot(window: &mut Harness<'_, Viewer>, name: &str) {
    window.run();
    let image = match window.render() {
        Ok(image) => image,
        Err(why) => {
            eprintln!("no screenshot of {name}: {why}");
            return;
        }
    };
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    let folder = target.join("kittest-screenshots/viewer");
    std::fs::create_dir_all(&folder).unwrap();
    image.save(folder.join(format!("{name}.png"))).unwrap();
}
