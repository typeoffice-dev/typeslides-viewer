//! The store answers a missing shipped file as missing and a missing fetched one as waiting,
//! takes only the bytes the lock pins, and forgets a fetched group whole.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;

use slideglance_font::AppFontSource;

use super::FontStore;
use crate::font_fetch::FetchFailure;

/// The app font set every test reads its bytes from, from `$SLIDEGLANCE_FONTS`.
fn app_fonts_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set")
}

/// An empty folder of its own in the system's temporary folder.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "slideglance-font-store-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder is made");
    dir
}

#[test]
fn a_missing_shipped_file_is_missing_and_a_missing_fetched_one_waits() {
    let store = FontStore::desktop(
        Some(scratch("shipped-empty")),
        Some(scratch("fetched-empty")),
    )
    .expect("the lock reads");
    let base = store.group("base").expect("the lock has a base group");
    assert!(base.essential);
    let err = store.read(&base.files[0]).expect_err("nothing is shipped");
    assert_eq!(err.kind(), ErrorKind::NotFound);
    let jp = store.group("sans-jp").expect("the lock has sans-jp");
    assert!(!jp.essential);
    let err = store.read(&jp.files[0]).expect_err("nothing is fetched");
    assert_eq!(err.kind(), ErrorKind::WouldBlock);
    assert!(!store.holds_group("sans-jp"));
    assert_eq!(store.missing_of("sans-jp").len(), jp.files.len());
}

#[test]
fn the_browser_waits_for_the_essential_files_too() {
    let store = FontStore::browser().expect("the lock reads");
    let base = store.group("base").expect("the lock has a base group");
    let err = store.read(&base.files[0]).expect_err("nothing has arrived");
    assert_eq!(err.kind(), ErrorKind::WouldBlock);
}

#[test]
fn a_taken_file_reads_and_counts_its_arrival() {
    let fetched = scratch("fetched-take");
    let store = FontStore::desktop(None, Some(fetched.clone())).expect("the lock reads");
    let file = store.group("sans-jp").expect("sans-jp").files[0].clone();
    let bytes = std::fs::read(app_fonts_dir().join(&file)).expect("the app font set holds it");
    assert_eq!(store.generation(), 0);
    store
        .take(&file, Arc::new(bytes.clone()))
        .expect("the pinned bytes are taken");
    assert_eq!(store.generation(), 1);
    assert!(store.has_arrived(&file));
    assert_eq!(
        store.read(&file).expect("it reads").as_slice(),
        bytes.as_slice()
    );
    assert_eq!(
        std::fs::read(fetched.join(&file)).expect("it is kept"),
        bytes
    );
    // No temporary copy is left beside it.
    let names: Vec<String> = std::fs::read_dir(&fetched)
        .expect("the folder reads")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, vec![file.clone()]);
    let _ = std::fs::remove_dir_all(&fetched);
}

/// A file is written through a temporary copy renamed over its name, so a write that fails
/// leaves the file that was there as it was, whole, and no temporary copy: the temporary copy's
/// own name is taken by a folder, so it cannot be written.
#[test]
fn a_write_that_fails_leaves_the_file_there_whole_and_no_temporary_copy() {
    let fetched = scratch("fetched-rename");
    let store = FontStore::desktop(None, Some(fetched.clone())).expect("the lock reads");
    let file = store.group("sans-jp").expect("sans-jp").files[0].clone();
    let bytes = std::fs::read(app_fonts_dir().join(&file)).expect("the app font set holds it");
    std::fs::write(fetched.join(&file), b"the file that was there").expect("written");
    let temporary = fetched.join(format!(".{file}.{}.tmp", std::process::id()));
    std::fs::create_dir_all(&temporary).expect("a folder in the way");
    assert_eq!(
        store.take(&file, Arc::new(bytes.clone())),
        Err(FetchFailure::Write)
    );
    assert_eq!(store.generation(), 0, "no arrival is counted");
    assert_eq!(
        std::fs::read(fetched.join(&file)).expect("it reads"),
        b"the file that was there",
        "the file that was there is whole"
    );
    std::fs::remove_dir_all(&temporary).expect("the folder goes");
    store
        .take(&file, Arc::new(bytes.clone()))
        .expect("the pinned bytes are taken");
    assert_eq!(std::fs::read(fetched.join(&file)).expect("it reads"), bytes);
    let names: Vec<String> = std::fs::read_dir(&fetched)
        .expect("the folder reads")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, vec![file], "no temporary copy is left");
    let _ = std::fs::remove_dir_all(&fetched);
}

#[test]
fn bytes_that_are_not_the_pinned_file_are_refused() {
    let fetched = scratch("fetched-corrupt");
    let store = FontStore::desktop(None, Some(fetched.clone())).expect("the lock reads");
    let file = store.group("sans-jp").expect("sans-jp").files[0].clone();
    assert_eq!(
        store.take(&file, Arc::new(b"not a font".to_vec())),
        Err(FetchFailure::Corrupt)
    );
    assert_eq!(
        store.take("not-in-the-lock.otf", Arc::new(Vec::new())),
        Err(FetchFailure::Corrupt)
    );
    assert_eq!(store.generation(), 0);
    assert!(!fetched.join(&file).exists());
    let _ = std::fs::remove_dir_all(&fetched);
}

#[test]
fn a_forgotten_group_is_removed_and_waits_again() {
    let fetched = scratch("fetched-forget");
    let store = FontStore::desktop(None, Some(fetched.clone())).expect("the lock reads");
    let files = store.group("sans-jp").expect("sans-jp").files.clone();
    for file in &files {
        std::fs::copy(app_fonts_dir().join(file), fetched.join(file)).expect("copied");
    }
    assert!(store.fetched_group("sans-jp"));
    assert_eq!(
        store.fetched_bytes(),
        store.group("sans-jp").expect("sans-jp").bytes
    );
    store.forget_group("sans-jp").expect("removed");
    assert!(!store.holds_group("sans-jp"));
    assert_eq!(store.fetched_bytes(), 0);
    assert_eq!(
        store.read(&files[0]).expect_err("gone").kind(),
        ErrorKind::WouldBlock
    );
    // A shipped group is never removed.
    store.forget_group("base").expect("nothing to do");
    let _ = std::fs::remove_dir_all(&fetched);
}
