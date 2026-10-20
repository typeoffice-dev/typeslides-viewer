//! What the tests of the PDF export share: a host that records what the viewer asks of the
//! system, the canvas's test deck opened as a viewer, and the screenshots of the frames.
#![allow(dead_code)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use slideglance_doc::ENTRY;
use slideglance_l10n::Language;
use slideglance_session::Session;
use slideglance_viewer::{ExportDefaults, ExportHost, Viewer};

/// The window the frames are drawn in.
pub const WINDOW: [f32; 2] = [1280.0, 800.0];

/// A host standing in for the system: it answers the save dialog with what the test chose,
/// and writes down every file shown or opened.
pub struct RecordingHost {
    pub defaults: ExportDefaults,
    pub chosen: Mutex<Option<PathBuf>>,
    pub asked: Mutex<Vec<(String, Option<PathBuf>, String)>>,
    pub revealed: Mutex<Vec<PathBuf>>,
    pub opened: Mutex<Vec<PathBuf>>,
    pub fail_system_calls: bool,
}

impl RecordingHost {
    pub fn new(deck_name: &str, folder: Option<&Path>) -> Arc<Self> {
        Arc::new(RecordingHost {
            defaults: ExportDefaults {
                deck_name: deck_name.to_string(),
                folder: folder.map(Path::to_path_buf),
            },
            chosen: Mutex::new(None),
            asked: Mutex::new(Vec::new()),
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

    fn choose_location(
        &self,
        title: &str,
        folder: Option<&Path>,
        file_name: &str,
    ) -> Option<PathBuf> {
        self.asked.lock().unwrap().push((
            title.to_string(),
            folder.map(Path::to_path_buf),
            file_name.to_string(),
        ));
        self.chosen.lock().unwrap().clone()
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

/// The face the window's text is drawn in: the Korean face of the app font set, which also
/// draws Latin, so every text of both languages has its glyphs.
fn ui_fonts() -> egui::FontDefinitions {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    let bytes = std::fs::read(dir.join("NotoSansCJKkr-Regular.otf"))
        .expect("the app font set holds Noto Sans CJK KR Regular");
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert(
        "ui".to_string(),
        Arc::new(egui::FontData::from_owned(bytes)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.insert(family, vec!["ui".to_string()]);
    }
    fonts
}

/// A window around `viewer`.
pub fn window(viewer: Viewer) -> Harness<'static, Viewer> {
    Harness::builder()
        .with_size(egui::vec2(WINDOW[0], WINDOW[1]))
        .with_context_setup(|ctx| ctx.set_fonts(ui_fonts()))
        .wgpu()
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
