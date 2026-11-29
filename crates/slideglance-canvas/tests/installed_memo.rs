//! The memo edit mode draws through is cleared when the installed faces the chain reads are read
//! again and changed, while the chain stands (`DeckFonts::edit_options`).
#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use slideglance_canvas::DeckFonts;
use slideglance_doc::{DeckModel, ENTRY};
use slideglance_font::{AppFonts, DirectorySource, InstalledFonts};
use slideglance_render::{RenderOptions, render_slide};
use slideglance_session::SlidesSession;
use typecore_session::Session;

fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    )
}

#[test]
fn installed_faces_read_again_clear_the_memo() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("installed-memo");
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    let installed = Arc::new(InstalledFonts::in_directories(vec![folder.clone()]));
    let app = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir()))
            .unwrap()
            .with_installed(Arc::clone(&installed)),
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/composing");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let session = Session::view_files(files, ENTRY, Some(app));
    let deck = &DeckModel::of(session.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    let draw = |fonts: &DeckFonts| {
        let options = RenderOptions {
            edit_geometry: true,
            ..fonts.edit_options()
        };
        render_slide(deck, 0, &options).unwrap();
    };
    draw(&fonts);
    assert!(fonts.memo().bytes() > 0, "the drawing filled the memo");
    // A face is installed while the chain stands, and the host reads the folders again.
    let file = "LiberationMono-Regular.ttf";
    std::fs::copy(font_dir().join(file), folder.join(file)).unwrap();
    assert!(installed.refresh(), "the installed faces changed");
    let _ = fonts.edit_options();
    assert_eq!(
        fonts.memo().bytes(),
        0,
        "the options after it clear the memo"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}
