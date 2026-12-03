//! The recent list's file as the apps write it: `recent.json` beside this test holds a folder
//! entry and a PPTX entry as the viewer writes them, and the apps read it to the same entries
//! and write it again byte for byte. The names the product's data is kept under are pinned with
//! it.
#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};

use typecore_apphost::app_data::AppData;
use typecore_apphost::recent::{RECENT_FILE, RecentList};
use typeslides_session::{FOLDER, PPTX, PRESENTATION_FOLDER, SLIDEGLANCE, TYPESLIDES};

/// The file as the viewer writes it.
fn written() -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recent.json"))
        .expect("tests/recent.json is beside this test")
}

/// An empty app data folder of `name` for this run.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "typeslides-recent-file-{name}-{}",
        std::process::id()
    ));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_recent_list_the_viewer_writes_reads_to_its_entries_and_is_written_again_byte_for_byte() {
    let dir = scratch("read");
    std::fs::write(dir.join(RECENT_FILE), written()).unwrap();
    let loaded = AppData::new(TYPESLIDES, dir.clone()).load::<RecentList>();
    assert!(loaded.fallback.is_none(), "{:?}", loaded.fallback);
    let entries = loaded.value.entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries[0].path,
        Path::new("/Users/someone/Slides/매출 보고")
    );
    assert_eq!(entries[0].kind, FOLDER);
    assert_eq!(entries[0].opened, 1_760_940_200);
    assert_eq!(
        entries[1].path,
        Path::new("/Users/someone/Slides/quarterly.pptx")
    );
    assert_eq!(entries[1].kind, PPTX);
    assert_eq!(entries[1].opened, 1_760_940_100);

    let again = scratch("again");
    AppData::new(TYPESLIDES, again.clone())
        .save(&loaded.value)
        .unwrap();
    assert_eq!(std::fs::read(again.join(RECENT_FILE)).unwrap(), written());
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&again).unwrap();
}

/// The names the product's data is kept under: the app data folder (and the browser's app data keys, `TypeSlides/<name>`), the folder a presentation
/// keeps its lock in, and the browser's storage names.
#[test]
fn the_product_keeps_its_data_under_its_names() {
    assert_eq!(TYPESLIDES.data_folder, "TypeSlides");
    assert_eq!(TYPESLIDES.earlier, [SLIDEGLANCE]);
    assert_eq!(SLIDEGLANCE.data_folder, "SlideGlance");
    assert_eq!(SLIDEGLANCE.document_dir, ".slideglance");
    assert_eq!(TYPESLIDES.document_dir, ".typeslides");
    assert_eq!(TYPESLIDES.default_stem, "deck");
    assert_eq!(PRESENTATION_FOLDER.lock_file(), ".typeslides/lock");
    assert_eq!(PRESENTATION_FOLDER.storage_prefix(), "typeslides");
    assert_eq!(
        PRESENTATION_FOLDER.earlier_storage_prefixes(),
        ["slideglance"]
    );
    assert_eq!(
        TYPESLIDES
            .recent_kinds
            .iter()
            .map(|kind| (kind.name, kind.folder))
            .collect::<Vec<_>>(),
        [("folder", true), ("pptx", false)]
    );
}
