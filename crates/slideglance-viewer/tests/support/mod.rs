//! What the viewer's integration tests share: scratch folders, the canvas's test deck as a
//! folder and as a PPTX file, a viewer whose app data is in a scratch folder, and what the PDF
//! export's tests share ([`export`]).
#![allow(dead_code)]

use std::path::{Path, PathBuf};

#[path = "../../../slideglance-canvas/tests/common/mod.rs"]
pub mod common;
pub mod export;

use slideglance_doc::ENTRY;
use slideglance_viewer::Viewer;
use slideglance_viewer::app_data::AppData;

/// A folder of its own for the test `name`, emptied first.
pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The folder `from` copied to `to` with everything in it.
pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The canvas's test deck copied into `dir` as the presentation folder `name`.
pub fn deck_in(dir: &Path, name: &str) -> PathBuf {
    let deck = dir.join(name);
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck"),
        &deck,
    );
    std::fs::canonicalize(&deck).unwrap()
}

/// The canvas's test deck exported as the PPTX file `name` in `dir`.
pub fn pptx_in(dir: &Path, name: &str) -> PathBuf {
    let files = slideglance_doc::read_folder(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck"),
    )
    .unwrap();
    let bytes = slideglance_doc::export_pptx(&files, ENTRY, Some(&common::app_fonts())).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    std::fs::canonicalize(&path).unwrap()
}

/// A viewer that opens with the app font set and keeps its recent list in `dir`, its 「열기」
/// answered as the desktop answers it.
pub fn viewer_in(dir: &Path) -> Viewer {
    let mut v = Viewer::default();
    v.set_app_fonts(Some(common::app_fonts()));
    v.set_app_data(app_data(dir));
    v.answer_open();
    v
}

/// The app data folder of the viewers [`viewer_in`] makes in `dir`.
pub fn app_data(dir: &Path) -> AppData {
    AppData::new(dir.join("app-data"))
}

/// How many slides the presentation `v` shows has.
pub fn slides(v: &Viewer) -> usize {
    v.session()
        .and_then(|s| s.built())
        .map_or(0, |b| b.deck.slides.len())
}
