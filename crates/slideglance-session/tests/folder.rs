//! A deck opened from a folder: one writer per deck with the holder named, edits written to
//! the files, and changes made from outside taken through the file watch into the same history.

mod common;

use slideglance_session::SlidesSession;
use std::path::Path;
use std::time::{Duration, Instant};

use common::deck_copy;
use slideglance_doc::DeckModel;
use typecore_model::assets::AssetId;
use typecore_session::Session;
use typecore_session::SessionError;
use typecore_session::{Change, Entry, SourcePatch};

/// Waits until the watch has reported a change the session took, for up to ten seconds.
fn take_outside_change(s: &mut Session) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if s.wait_for_changes(Duration::from_millis(500)).unwrap() {
            return true;
        }
    }
    false
}

#[test]
fn a_second_writer_is_refused_with_the_holder_named() {
    let root = deck_copy("second-writer");
    let first = Session::open(&root, None).unwrap();
    match Session::open(&root, None) {
        Err(SessionError::Locked { holder: Some(h) }) => {
            assert_eq!(h.pid, std::process::id());
            assert!(!h.program.is_empty());
            let message = SessionError::Locked { holder: Some(h) }.to_string();
            assert!(
                message.contains(&std::process::id().to_string()),
                "{message}"
            );
        }
        Err(e) => panic!("refused for another reason: {e}"),
        Ok(_) => panic!("a second session opened the deck for writing"),
    }
    drop(first);
    let again = Session::open(&root, None).unwrap();
    assert!(again.problem().is_none());
    assert!(
        !again.files().paths().iter().any(|k| k.starts_with('.')),
        "the lock file is not a file of the deck"
    );
}

#[test]
fn an_edit_is_written_to_the_file_and_undo_writes_it_back() {
    let root = deck_copy("edit-written");
    let mut s = Session::open(&root, None).unwrap();
    let file = root.join("slides/one.tsx");
    let original = std::fs::read(&file).unwrap();
    let source = std::str::from_utf8(&original).unwrap();
    let at = source.find("분기 보고").unwrap();
    s.edit(&[SourcePatch {
        file: "slides/one.tsx".into(),
        range: at..at + "분기 보고".len(),
        text: "연간 보고".into(),
    }])
    .unwrap();
    let written = std::fs::read(&file).unwrap();
    assert!(std::str::from_utf8(&written).unwrap().contains("연간 보고"));
    // The watch reports the session's own write; it differs from nothing held.
    s.wait_for_changes(Duration::from_secs(2)).unwrap();
    assert_eq!(
        s.history().depth(),
        (1, 0),
        "its own write is not an outside change"
    );

    s.undo().unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), original);
    s.redo().unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), written);
}

#[test]
fn a_change_made_from_outside_enters_the_history_and_builds() {
    let root = deck_copy("outside-change");
    let mut s = Session::open(&root, None).unwrap();
    let before = DeckModel::of(s.built().unwrap()).deck.clone();
    let file = root.join("slides/two.tsx");
    let original = std::fs::read(&file).unwrap();
    let changed = String::from_utf8(original.clone())
        .unwrap()
        .replace("지역별 현황", "Regions");
    std::fs::write(&file, &changed).unwrap();

    assert!(take_outside_change(&mut s), "the watch reported no change");
    assert_eq!(
        &*s.files().read("slides/two.tsx").unwrap(),
        changed.as_bytes()
    );
    assert_ne!(
        DeckModel::of(s.built().unwrap()).deck,
        before,
        "the change was built"
    );
    assert_eq!(s.history().depth(), (1, 0));
    let entry = size_of::<Entry>() + size_of::<Change>();
    assert!(
        s.history().size() < entry + 64,
        "kept as the smallest patch"
    );

    // Undo takes the outside change back like any other step, on disk as well.
    s.undo().unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), original);
    assert_eq!(DeckModel::of(s.built().unwrap()).deck, before);
}

#[test]
fn an_edit_to_the_deck_config_is_taken_and_builds() {
    let root = deck_copy("deck-config");
    let mut s = Session::open(&root, None).unwrap();
    let config = root.join(".slideglance/config.json");
    for (i, text) in [
        r#"{ "imported": [] }"#,
        r#"{ "imported": ["slides/*.tsx"] }"#,
    ]
    .into_iter()
    .enumerate()
    {
        let builds = s.work().builds;
        std::fs::write(&config, text).unwrap();
        assert!(take_outside_change(&mut s), "the watch reported no change");
        assert_eq!(
            &*s.files().read(".slideglance/config.json").unwrap(),
            text.as_bytes(),
            "edit {i}"
        );
        assert!(s.work().builds > builds, "edit {i} built the deck again");
        assert_eq!(s.history().depth(), (i + 1, 0));
    }
    // The lock beside it is not a file of the deck.
    assert!(!s.files().contains_key(".slideglance/lock"));
}

#[test]
fn an_edit_to_the_plan_file_is_taken_and_evaluates() {
    let root = deck_copy("deck-plan");
    let mut s = Session::open(&root, None).unwrap();
    let plan = root.join(".slideglance/plan.json");
    std::fs::create_dir_all(plan.parent().unwrap()).unwrap();
    for (i, text) in [
        r#"{ "slides": [] }"#,
        r#"{ "slides": [{ "key": "one", "title": "Revenue" }] }"#,
    ]
    .into_iter()
    .enumerate()
    {
        let evaluations = s.work().evaluations;
        std::fs::write(&plan, text).unwrap();
        assert!(take_outside_change(&mut s), "the watch reported no change");
        assert_eq!(
            &*s.files().read(".slideglance/plan.json").unwrap(),
            text.as_bytes(),
            "edit {i}"
        );
        // The build reads the plan through the queries; the session evaluates again.
        assert!(
            s.work().evaluations > evaluations,
            "edit {i} reached the build"
        );
        assert_eq!(s.history().depth(), (i + 1, 0));
    }
}

#[test]
fn an_edit_to_the_glossary_file_is_taken_and_builds_nothing() {
    let root = deck_copy("deck-glossary");
    let mut s = Session::open(&root, None).unwrap();
    let glossary = root.join(".slideglance/glossary.json");
    std::fs::create_dir_all(glossary.parent().unwrap()).unwrap();
    for (i, text) in [
        r#"{ "terms": [] }"#,
        r#"{ "terms": [{ "use": "Revenue", "avoid": ["Sales"] }] }"#,
    ]
    .into_iter()
    .enumerate()
    {
        let builds = s.work().builds;
        std::fs::write(&glossary, text).unwrap();
        assert!(take_outside_change(&mut s), "the watch reported no change");
        assert_eq!(
            &*s.files().read(".slideglance/glossary.json").unwrap(),
            text.as_bytes(),
            "edit {i}"
        );
        // The glossary is read by the queries only: no build input changed.
        assert_eq!(s.work().builds, builds, "edit {i} built the deck again");
        assert_eq!(s.history().depth(), (i + 1, 0));
    }
}

#[test]
fn an_outside_change_to_a_released_picture_is_taken_and_clears_the_history() {
    let root = deck_copy("released-outside");
    let mut s = Session::open(&root, None).unwrap();
    let one = String::from_utf8(s.files().read("slides/one.tsx").unwrap().to_vec()).unwrap();
    let at = one.find("분기 보고").unwrap();
    s.edit(&[SourcePatch {
        file: "slides/one.tsx".into(),
        range: at..at + "분기 보고".len(),
        text: "연간 보고".into(),
    }])
    .unwrap();
    s.set_asset_budget(0);
    assert_eq!(s.history().depth(), (1, 0));
    // The bytes the session held of the picture are gone from the folder too.
    let blue = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/blue.png")).unwrap();
    std::fs::write(root.join("img/a.png"), &blue).unwrap();
    assert!(take_outside_change(&mut s), "the watch reported no change");
    assert_eq!(s.files().id("img/a.png"), Some(AssetId::of(&blue)));
    assert!(s.problem().is_none());
    assert_eq!(
        s.history().depth(),
        (0, 0),
        "a step that cannot be undone ends the history"
    );
}

#[test]
fn a_viewing_session_takes_no_lock_takes_outside_changes_and_refuses_its_own() {
    let root = deck_copy("viewing");
    let mut viewer = Session::view(&root, None).unwrap();
    assert!(viewer.is_viewing());
    // The session that writes the deck still opens it.
    let mut writer = Session::open(&root, None).unwrap();
    let one = String::from_utf8(writer.files().read("slides/one.tsx").unwrap().to_vec()).unwrap();
    let at = one.find("분기 보고").unwrap();
    let patch = SourcePatch {
        file: "slides/one.tsx".into(),
        range: at..at + "분기 보고".len(),
        text: "연간 보고".into(),
    };
    assert!(matches!(
        viewer.edit(std::slice::from_ref(&patch)),
        Err(SessionError::Viewing)
    ));
    assert!(matches!(
        viewer.set_file("notes.txt", Some(b"x".to_vec())),
        Err(SessionError::Viewing)
    ));
    assert!(matches!(viewer.undo(), Err(SessionError::Viewing)));
    assert!(matches!(viewer.redo(), Err(SessionError::Viewing)));
    assert!(!root.join("notes.txt").exists(), "nothing written");

    writer.edit(&[patch]).unwrap();
    assert!(
        take_outside_change(&mut viewer),
        "the watch reported no change"
    );
    assert!(
        std::str::from_utf8(&viewer.files().read("slides/one.tsx").unwrap())
            .unwrap()
            .contains("연간 보고")
    );
    assert_eq!(
        viewer.history().depth(),
        (0, 0),
        "a viewer keeps no history"
    );
}

#[cfg(unix)]
#[test]
fn a_deck_file_linked_out_of_the_deck_is_refused_on_open_and_on_sync() {
    let root = deck_copy("linked-out");
    let outside = root.with_file_name("linked-out-secret.txt");
    std::fs::write(&outside, "secret").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("leak.txt")).unwrap();
    match Session::open(&root, None) {
        Err(e) => {
            let message = e.to_string();
            assert!(
                message.contains("leak.txt") && message.contains("outside the document folder"),
                "{message}"
            );
        }
        Ok(_) => panic!("a deck with a file linked out of it opened"),
    }

    std::fs::remove_file(root.join("leak.txt")).unwrap();
    let mut s = Session::open(&root, None).unwrap();
    std::fs::rename(
        root.join("slides/one.tsx"),
        root.with_file_name("linked-out-one.tsx"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        root.with_file_name("linked-out-one.tsx"),
        root.join("slides/one.tsx"),
    )
    .unwrap();
    let paths = ["slides/one.tsx".to_string()].into_iter().collect();
    let error = s
        .sync(&paths)
        .expect_err("a file linked out of the deck is read");
    assert!(
        error.to_string().contains("outside the document folder"),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn an_edit_to_a_file_replaced_by_a_link_out_of_the_deck_is_not_written_outside() {
    let root = deck_copy("write-linked-out");
    let mut s = Session::open(&root, None).unwrap();
    let file = root.join("slides/one.tsx");
    let original = std::fs::read(&file).unwrap();
    let outside = root.with_file_name("write-linked-out-one.tsx");
    std::fs::write(&outside, &original).unwrap();
    std::fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(&outside, &file).unwrap();

    let source = std::str::from_utf8(&original).unwrap();
    let at = source.find("분기 보고").unwrap();
    let error = s
        .edit(&[SourcePatch {
            file: "slides/one.tsx".into(),
            range: at..at + "분기 보고".len(),
            text: "연간 보고".into(),
        }])
        .expect_err("the write through the link is refused");
    assert!(
        error.to_string().contains("outside the document folder"),
        "{error}"
    );
    assert_eq!(
        std::fs::read(&outside).unwrap(),
        original,
        "nothing written outside"
    );
}
