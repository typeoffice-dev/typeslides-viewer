//! The writing session over a browser folder, run in a browser
//! (`testing/browser-session/run.sh`): it reads the folder and builds, writes each edit's files
//! into it, refuses a second tab through the deck's Web Locks lock with the holding tab named,
//! and on a local folder reads what another program changed as a change from outside.
#![cfg(target_arch = "wasm32")]

use js_sys::{Date, Promise};
use typecore_doc::Files;
use typecore_session::Session;
use typecore_session::{BrowserFolder, SessionError};
use typecore_session::{Origin, SourcePatch};
use typeslides_registry::kinds::SLIDE;
use typeslides_session::{PRESENTATION_FOLDER, document_dir};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
use web_sys::{FileSystemDirectoryHandle, FileSystemRemoveOptions, window};

wasm_bindgen_test_configure!(run_in_browser);

/// The session tests' deck, as its folder holds it.
fn deck() -> Files {
    let mut files = Files::new();
    let text = [
        ("deck.tsx", include_str!("deck/deck.tsx")),
        ("theme.ts", include_str!("deck/theme.ts")),
        (
            "masters/corporate.tsx",
            include_str!("deck/masters/corporate.tsx"),
        ),
        ("slides/one.tsx", include_str!("deck/slides/one.tsx")),
        ("slides/two.tsx", include_str!("deck/slides/two.tsx")),
    ];
    for (path, source) in text {
        files.insert(path.to_owned(), source.as_bytes().to_vec());
    }
    files.insert(
        "img/a.png".to_owned(),
        include_bytes!("deck/img/a.png").to_vec(),
    );
    files
}

/// A private folder of its own holding the deck.
async fn seeded(name: &str) -> BrowserFolder {
    let name = format!("{name}-{}", Date::now() as u64);
    let folder = BrowserFolder::private(&name, &PRESENTATION_FOLDER)
        .await
        .unwrap();
    folder.put(&deck()).await.unwrap();
    folder
}

/// Waits `ms` milliseconds, so a file written after carries a later modification time.
async fn pause(ms: i32) {
    let promise = Promise::new(&mut |resolve, _| {
        window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    JsFuture::from(promise).await.unwrap();
}

fn retitle(s: &Session, title: &str) -> SourcePatch {
    let file = "slides/two.tsx";
    let text = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let start = text.find("<Title>").unwrap() + "<Title>".len();
    let end = start + text[start..].find("</Title>").unwrap();
    SourcePatch {
        file: file.to_owned(),
        range: start..end,
        text: title.to_owned(),
    }
}

#[wasm_bindgen_test]
async fn an_edit_is_written_into_the_folder_it_was_read_from() {
    let folder = seeded("edit").await;
    let mut s = Session::open_browser(folder.clone(), None, None)
        .await
        .unwrap();
    assert_eq!(s.built().unwrap().deck.slides.len(), 2);
    assert!(s.take_writes().unwrap().is_none(), "opening writes nothing");
    s.edit(&[retitle(&s, "Written")]).unwrap();
    let writes = s
        .take_writes()
        .unwrap()
        .expect("the edit waits to be written");
    assert_eq!(writes.paths().collect::<Vec<_>>(), ["slides/two.tsx"]);
    assert!(writes.write().await.is_ok());
    let read = BrowserFolder::private(folder.name(), &PRESENTATION_FOLDER)
        .await
        .unwrap()
        .read_all()
        .await
        .unwrap();
    let text = String::from_utf8(read["slides/two.tsx"].clone()).unwrap();
    assert!(text.contains("<Title>Written</Title>"), "{text}");
    assert!(s.take_writes().unwrap().is_none(), "taken once");
}

#[wasm_bindgen_test]
async fn a_second_tab_is_refused_with_the_holder_named_until_the_first_lets_go() {
    let folder = seeded("lock").await;
    let first = Session::open_browser(folder.clone(), None, None)
        .await
        .unwrap();
    match Session::open_browser(folder.clone(), None, None).await {
        Err(SessionError::Locked { holder: Some(h) }) => {
            assert!(h.tab_opened.is_some(), "{h:?}");
            assert!(h.to_string().contains("browser tab"), "{h}");
        }
        Err(e) => panic!("refused for another reason: {e}"),
        Ok(_) => panic!("a second writer opened the deck"),
    }
    drop(first);
    // The lock lets go when the callback's promise settles, a task later.
    pause(20).await;
    assert!(Session::open_browser(folder, None, None).await.is_ok());
}

#[wasm_bindgen_test]
async fn a_local_folder_changed_from_outside_rebuilds_the_slide_it_changed() {
    let private = seeded("outside").await;
    let folder = BrowserFolder::local(private.handle().clone(), &PRESENTATION_FOLDER);
    let mut s = Session::open_browser(folder, None, None).await.unwrap();
    s.take_drawn_changes();
    // The session's own write is no change from outside.
    s.edit(&[retitle(&s, "Own")]).unwrap();
    s.take_writes()
        .unwrap()
        .unwrap()
        .write()
        .await
        .ok()
        .unwrap();
    s.take_drawn_changes();
    let seen = s.outside_poll().unwrap().read().await.unwrap();
    assert!(seen.is_empty(), "{:?}", seen.keys().collect::<Vec<_>>());
    pause(20).await;
    let text = String::from_utf8(s.files().read("slides/two.tsx").unwrap().to_vec()).unwrap();
    let outside = Files::from([(
        "slides/two.tsx".to_owned(),
        text.replace("<Title>Own</Title>", "<Title>Outside</Title>")
            .into_bytes(),
    )]);
    BrowserFolder::local(private.handle().clone(), &PRESENTATION_FOLDER)
        .put(&outside)
        .await
        .unwrap();
    let changed = s.outside_poll().unwrap().read().await.unwrap();
    assert_eq!(changed.keys().collect::<Vec<_>>(), ["slides/two.tsx"]);
    assert!(s.take_outside(changed).unwrap());
    assert_eq!(
        s.take_drawn_changes().keys(SLIDE).collect::<Vec<_>>(),
        ["two"]
    );
    assert_eq!(
        s.history().entries().last().map(|e| e.origin.clone()),
        Some(Origin::External)
    );
}

#[wasm_bindgen_test]
async fn a_file_written_aside_is_none_of_the_documents() {
    let private = seeded("aside").await;
    let folder = BrowserFolder::local(private.handle().clone(), &PRESENTATION_FOLDER);
    let s = Session::open_browser(folder.clone(), None, None)
        .await
        .unwrap();
    let settings = ".typeslides/batch.json";
    assert_eq!(folder.read_aside(settings).await.unwrap(), None);
    folder.write_aside(settings, b"{}").await.unwrap();
    assert_eq!(
        folder.read_aside(settings).await.unwrap(),
        Some(b"{}".to_vec())
    );
    let seen = s.outside_poll().unwrap().read().await.unwrap();
    assert!(seen.is_empty(), "{:?}", seen.keys().collect::<Vec<_>>());
    let names = folder.names().await.unwrap();
    for name in [".typeslides", "deck.tsx", "slides"] {
        assert!(names.contains(name), "{name}: {names:?}");
    }
}

#[wasm_bindgen_test]
async fn the_products_own_files_stand_beside_the_document_and_are_no_change_of_it() {
    const NOTES: &str = concat!(document_dir!(), "/notes");
    const ASIDE: &str = concat!(document_dir!(), "/notes-1");
    let private = seeded("own").await;
    let folder = BrowserFolder::local(private.handle().clone(), &PRESENTATION_FOLDER);
    let mut s = Session::open_browser(folder.clone(), None, None)
        .await
        .unwrap();
    let files = s.files().paths().count();
    let (first, second) = (format!("{NOTES}/a.txt"), format!("{NOTES}/in/b.txt"));
    assert_eq!(folder.read_aside(&first).await.unwrap(), None);
    assert_eq!(folder.list_aside(NOTES).await.unwrap(), []);
    // An addition makes the file, then goes after what it holds.
    folder.append_aside(&first, b"one\n").await.unwrap();
    folder.append_aside(&first, b"two\n").await.unwrap();
    assert_eq!(
        folder.read_aside(&first).await.unwrap().unwrap(),
        b"one\ntwo\n"
    );
    folder.write_aside(&first, b"3").await.unwrap();
    folder.write_aside(&second, b"four").await.unwrap();
    assert_eq!(folder.read_aside(&first).await.unwrap().unwrap(), b"3");
    assert_eq!(
        folder.list_aside(NOTES).await.unwrap(),
        [("a.txt".to_owned(), 1)]
    );
    // The folder moves with everything in it, and never onto another.
    assert!(folder.move_aside(NOTES, ASIDE).await.unwrap());
    assert_eq!(folder.list_aside(NOTES).await.unwrap(), []);
    let moved = folder
        .read_aside(&format!("{ASIDE}/in/b.txt"))
        .await
        .unwrap();
    assert_eq!(moved.unwrap(), b"four");
    folder.write_aside(&first, b"5").await.unwrap();
    assert!(!folder.move_aside(NOTES, ASIDE).await.unwrap());
    assert_eq!(folder.read_aside(&first).await.unwrap().unwrap(), b"5");
    folder.remove_aside(&first).await.unwrap();
    folder.remove_aside(&first).await.unwrap();
    assert_eq!(folder.read_aside(&first).await.unwrap(), None);
    // The session and the look at its folder know nothing of them.
    let seen = s.outside_poll().unwrap().read().await.unwrap();
    assert!(seen.is_empty(), "{:?}", seen.keys().collect::<Vec<_>>());
    assert!(s.take_writes().unwrap().is_none());
    assert_eq!(s.files().paths().count(), files);
}

#[wasm_bindgen_test]
async fn a_private_folder_is_written_by_its_tab_alone() {
    let folder = seeded("private").await;
    let s = Session::open_browser(folder, None, None).await.unwrap();
    assert!(s.outside_poll().is_none());
}

#[wasm_bindgen_test]
async fn the_private_decks_are_listed_until_one_is_removed() {
    let folder = seeded("listed").await;
    let name = folder.name().to_owned();
    let names = BrowserFolder::private_names(&PRESENTATION_FOLDER)
        .await
        .unwrap();
    assert!(names.contains(&name), "{names:?}");
    assert!(names.windows(2).all(|w| w[0] <= w[1]), "in name order");
    BrowserFolder::remove_private(&name, &PRESENTATION_FOLDER)
        .await
        .unwrap();
    assert!(
        !BrowserFolder::private_names(&PRESENTATION_FOLDER)
            .await
            .unwrap()
            .contains(&name)
    );
    // A folder already gone is removed.
    BrowserFolder::remove_private(&name, &PRESENTATION_FOLDER)
        .await
        .unwrap();
}

#[wasm_bindgen_test]
async fn a_write_the_folder_refuses_is_answered_with_its_reason() {
    let folder = seeded("refused").await;
    let mut s = Session::open_browser(folder.clone(), None, None)
        .await
        .unwrap();
    // The folder taken away under the session: its handle writes nothing.
    assert!(
        remove_private(folder.name()).await,
        "the folder was removed"
    );
    s.edit(&[retitle(&s, "Lost")]).unwrap();
    let failure = s
        .take_writes()
        .unwrap()
        .unwrap()
        .write()
        .await
        .expect_err("the folder is gone");
    assert!(matches!(failure.reason, SessionError::Browser { .. }));
    s.refuse_writes(failure.folder).unwrap();
    assert!(
        s.history().entries().is_empty(),
        "the history no longer follows"
    );
}

/// Removes the private deck folder `name` with everything in it.
async fn remove_private(name: &str) -> bool {
    let root: FileSystemDirectoryHandle =
        JsFuture::from(window().unwrap().navigator().storage().get_directory())
            .await
            .unwrap()
            .unchecked_into();
    let decks: FileSystemDirectoryHandle = JsFuture::from(root.get_directory_handle("typeslides"))
        .await
        .unwrap()
        .unchecked_into();
    let options = FileSystemRemoveOptions::new();
    options.set_recursive(true);
    JsFuture::from(decks.remove_entry_with_options(name, &options))
        .await
        .is_ok()
}

/// K edits written and K opens let go hold nothing: no path waits to be written, the folder
/// reads no change of the session's own, no holder record is left, and the lock is free.
#[wasm_bindgen_test]
async fn k_edits_and_k_opens_leave_nothing_held() {
    let private = seeded("k-times").await;
    let folder = BrowserFolder::local(private.handle().clone(), &PRESENTATION_FOLDER);
    let mut s = Session::open_browser(folder.clone(), None, None)
        .await
        .unwrap();
    for k in 0..10 {
        s.edit(&[retitle(&s, &format!("Edit {k}"))]).unwrap();
        let writes = s.take_writes().unwrap().unwrap();
        assert!(writes.write().await.is_ok());
    }
    assert!(s.take_writes().unwrap().is_none(), "nothing waits");
    let seen = s.outside_poll().unwrap().read().await.unwrap();
    assert!(seen.is_empty(), "the session's own writes are no change");
    drop(s);
    let key = format!(
        "typeslides-lock-holder:typeslides-deck:local:{}",
        folder.name()
    );
    for _ in 0..5 {
        pause(20).await;
        let again = Session::open_browser(folder.clone(), None, None)
            .await
            .unwrap();
        drop(again);
    }
    pause(20).await;
    let storage = window().unwrap().local_storage().unwrap().unwrap();
    assert_eq!(
        storage.get_item(&key).unwrap(),
        None,
        "no holder record left"
    );
}
