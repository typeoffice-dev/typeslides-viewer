//! What a view session follows besides the files: the program holding the write lock, a deck
//! folder that goes and comes back, and a PPTX file imported again when it changes; and the
//! states the screens draw of all of it.

use crate::common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use typeslides_doc::{DeckError, DeckModel};

use common::{deck_copy, deck_files};
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{CryptoError, ReadLimits};
use typecore_session::Session;
use typecore_session::SourcePatch;
use typecore_session::{BuildState, SourceState};
use typeslides_doc::ENTRY;
use typeslides_doc::export_pptx;
use typeslides_pptx::PptxError;
use typeslides_registry::kinds::SLIDE;
use typeslides_session::PRESENTATION_FOLDER;
use typeslides_session::SlidesSession;

const K: usize = 4;

/// Drains the session until `done` holds, for up to ten seconds; whether it held.
fn until(s: &mut Session, done: impl Fn(&Session) -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if done(s) {
            return true;
        }
        s.wait_for_changes(Duration::from_millis(200)).unwrap();
    }
    done(s)
}

/// Drains whatever the watch still reports late.
fn settle(s: &mut Session) {
    while s.wait_for_changes(Duration::from_millis(300)).unwrap() {}
}

/// Whether the watch holds a report within ten seconds.
fn reported(s: &Session) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if s.watch_pending().is_some_and(|n| n > 0) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn writer_pid(s: &Session) -> Option<u32> {
    s.state().writer.map(|h| h.pid)
}

#[test]
fn a_view_follows_the_writer_without_taking_the_lock_k_times() {
    let root = deck_copy("follow-writer");
    let mut view = Session::view(&root, None).unwrap();
    assert_eq!(view.state().writer, None);
    assert!(
        !root.join(PRESENTATION_FOLDER.lock_file()).exists(),
        "a view never makes the lock file"
    );
    let mut held = Vec::new();
    for round in 0..K {
        let writer = Session::open(&root, None).expect("the view holds no lock");
        assert!(
            until(&mut view, |v| writer_pid(v) == Some(std::process::id())),
            "round {round}: the writer was not read"
        );
        let program = view.state().writer.unwrap().program.clone();
        assert!(!program.is_empty());
        drop(writer);
        assert!(
            until(&mut view, |v| v.state().writer.is_none()),
            "round {round}: the writer's leaving was not read"
        );
        settle(&mut view);
        held.push((view.held_modules(), view.files().len()));
    }
    assert!(
        held.windows(2).all(|w| w[0] == w[1]),
        "held per round: {held:?}"
    );
}

#[test]
fn a_name_left_by_a_crashed_writer_names_no_one() {
    let root = deck_copy("follow-crashed-writer");
    let lock = root.join(PRESENTATION_FOLDER.lock_file());
    std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
    std::fs::write(&lock, "pid 1\nprogram gone\n").unwrap();
    let view = Session::view(&root, None).unwrap();
    assert_eq!(view.state().writer, None, "no one holds the lock");
    let writer = Session::open(&root, None).unwrap();
    let view = Session::view(&root, None).unwrap();
    assert_eq!(writer_pid(&view), Some(std::process::id()));
    drop(writer);
}

/// Moves the folder at `from` to `to`, as a file manager moving it to the trash does.
fn mv(from: &Path, to: &Path) {
    std::fs::rename(from, to).unwrap();
}

fn aside(root: &Path) -> PathBuf {
    let mut name = root.file_name().unwrap().to_os_string();
    name.push("-moved");
    let out = root.with_file_name(name);
    if out.exists() {
        std::fs::remove_dir_all(&out).unwrap();
    }
    out
}

#[test]
fn a_folder_moved_away_keeps_the_last_build_and_is_followed_again_when_back_k_times() {
    let root = deck_copy("follow-gone");
    let moved = aside(&root);
    let mut s = Session::view(&root, None).unwrap();
    let built = s.built().unwrap().clone();
    let files = s.files().len();
    let mut held = Vec::new();
    for round in 0..K {
        assert_eq!(s.state().source, SourceState::Followed);
        let builds = s.work().builds;
        mv(&root, &moved);
        assert!(
            until(&mut s, |s| s.state().source == SourceState::Gone),
            "round {round}: the folder's going was not reported"
        );
        assert_eq!(
            s.built(),
            Some(&built),
            "round {round}: the last build stays"
        );
        assert_eq!(
            s.files().len(),
            files,
            "round {round}: no file was taken away"
        );
        assert_eq!(s.state().build, BuildState::Built { parts: 2 });
        assert_eq!(s.watch_pending(), Some(0));
        assert!(!s.poll().unwrap(), "a gone folder changes nothing");

        mv(&moved, &root);
        assert!(
            until(&mut s, |s| s.state().source == SourceState::Followed),
            "round {round}: the folder's return was not reported"
        );
        assert_eq!(
            s.work().builds,
            builds,
            "round {round}: a folder that went and came back unchanged builds nothing"
        );
        // Watched again: a change made after the return is taken.
        let file = root.join("slides/two.tsx");
        let text = std::fs::read_to_string(&file).unwrap();
        let title = format!("Round {round}");
        let changed = text.replacen("지역별 현황", &title, 1);
        std::fs::write(&file, &changed).unwrap();
        assert!(
            until(&mut s, |s| {
                s.files()
                    .read("slides/two.tsx")
                    .is_ok_and(|b| *b == *changed.as_bytes())
            }),
            "round {round}: a change after the return was not taken"
        );
        std::fs::write(&file, &text).unwrap();
        assert!(until(&mut s, |s| s.built() == Some(&built)));
        settle(&mut s);
        held.push((s.held_modules(), s.files().len()));
    }
    assert!(
        held.windows(2).all(|w| w[0] == w[1]),
        "held per round: {held:?}"
    );
}

/// Waits up to ten seconds, without draining the session, until `woken` passes `from`;
/// whether it did.
fn woken_past(woken: &AtomicUsize, from: usize) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if woken.load(Ordering::Acquire) > from {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    woken.load(Ordering::Acquire) > from
}

#[test]
fn a_window_standing_still_is_woken_when_its_folder_goes() {
    let root = deck_copy("follow-woken");
    let moved = aside(&root);
    let mut s = Session::open(&root, None).unwrap();
    let woken = Arc::new(AtomicUsize::new(0));
    s.set_waker(Arc::new({
        let woken = Arc::clone(&woken);
        move || {
            woken.fetch_add(1, Ordering::AcqRel);
        }
    }));
    settle(&mut s);
    let before = woken.load(Ordering::Acquire);
    mv(&root, &moved);
    assert!(
        woken_past(&woken, before),
        "the window was not woken when the folder went"
    );
    assert!(
        s.needs_drain(),
        "the drain the wake asks for has the going to take"
    );
    assert!(!s.poll().unwrap());
    assert_eq!(s.state().source, SourceState::Gone);
    mv(&moved, &root);
}

#[test]
fn files_missing_with_their_folder_are_not_taken_from_the_deck() {
    let root = deck_copy("follow-sync-gone");
    let mut s = Session::view(&root, None).unwrap();
    let built = s.built().unwrap().clone();
    let files = s.files().len();
    std::fs::remove_dir_all(&root).unwrap();
    let paths = s.files().paths().map(str::to_string).collect();
    assert!(!s.sync(&paths).unwrap(), "nothing taken");
    assert_eq!(s.files().len(), files);
    assert_eq!(s.built(), Some(&built));
}

#[test]
fn a_folder_removed_is_reported_gone_with_the_last_build_shown() {
    let root = deck_copy("follow-removed");
    let mut s = Session::view(&root, None).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(until(&mut s, |s| s.state().source == SourceState::Gone));
    assert!(s.built().is_some());
    assert!(matches!(
        s.state().build,
        BuildState::Built { .. } | BuildState::Stale
    ));
}

/// The test deck with slide two's title set to `title`.
fn retitled(title: &str) -> Files {
    let mut files = deck_files();
    let two = files.get_mut("slides/two.tsx").unwrap();
    *two = String::from_utf8(two.clone())
        .unwrap()
        .replace("지역별 현황", title)
        .into_bytes();
    files
}

fn package(files: &Files) -> Vec<u8> {
    export_pptx(files, ENTRY, None).unwrap()
}

/// Writes `bytes` over `file` as a program saving it does: into another file, then renamed.
fn save(file: &Path, bytes: &[u8]) {
    let temp = file.with_extension("saving");
    std::fs::write(&temp, bytes).unwrap();
    std::fs::rename(&temp, file).unwrap();
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_viewed_pptx_is_imported_again_when_saved_and_builds_the_changed_slide_alone_k_times() {
    let dir = scratch("follow-pptx");
    let file = dir.join("talk.pptx");
    let packages = [package(&deck_files()), package(&retitled("Regions"))];
    std::fs::write(&file, &packages[0]).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(s.state().source, SourceState::Followed);
    assert_eq!(s.state().build, BuildState::Built { parts: 2 });
    s.take_drawn_changes();
    let keys: Vec<String> = DeckModel::of(s.built().unwrap())
        .deck
        .slides
        .iter()
        .map(|slide| slide.key.clone())
        .collect();
    let mut held = Vec::new();
    for round in 1..=2 * K {
        let bytes = &packages[round % 2];
        let before = s.work();
        save(&file, bytes);
        assert!(
            until(&mut s, |s| s.work().builds > before.builds),
            "round {round}: the saved file was not imported again"
        );
        settle(&mut s);
        let work = s.work();
        assert_eq!(
            work.parts.parts_built - before.parts.parts_built,
            1,
            "round {round}: the changed slide alone is built: {work:?}"
        );
        let drawn = s.take_drawn_changes();
        assert!(!drawn.all, "round {round}");
        assert_eq!(
            drawn.keys(SLIDE).collect::<Vec<_>>(),
            vec![keys[1].clone()],
            "round {round}: the changed slide alone is drawn again"
        );
        let full = Session::view_pptx(
            PackageOrigin::Memory(bytes.clone().into()),
            &ReadLimits::default(),
            None,
        )
        .unwrap();
        assert_eq!(
            s.built(),
            full.built(),
            "round {round}: the fast path equals a fresh import"
        );
        held.push((s.held_modules(), s.files().len()));
    }
    assert!(
        held.windows(2).all(|w| w[0] == w[1]),
        "held per round: {held:?}"
    );

    // Saved again unchanged: imported, nothing differs, nothing is built.
    let before = s.work();
    save(&file, &packages[0]);
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        s.wait_for_changes(Duration::from_millis(200)).unwrap();
    }
    assert_eq!(s.work(), before, "an unchanged save builds nothing");
}

/// What the system reports of a file that stands as it was read is no change from outside: a
/// save made before the session opened it and reported late, or a mark set on it since.
#[test]
fn a_viewed_pptx_reported_as_it_was_read_is_no_outside_change_k_times() {
    let dir = scratch("follow-pptx-as-read");
    let file = dir.join("talk.pptx");
    std::fs::write(&file, package(&deck_files())).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    let work = s.work();
    let marked = |round: usize| {
        // The file's mode changes: its bytes and its time stay.
        let mut mode = std::fs::metadata(&file).unwrap().permissions();
        mode.set_readonly(round.is_multiple_of(2));
        std::fs::set_permissions(&file, mode).unwrap();
    };
    for round in 0..K {
        marked(round);
        assert!(reported(&s), "round {round}: nothing was reported");
        assert!(!s.outside_change().unwrap(), "round {round}");
    }
    assert_eq!(s.work(), work, "nothing was imported again");

    // A save is a change still, and the file imported again is known as it was read then.
    save(&file, &package(&retitled("Saved")));
    assert!(reported(&s));
    assert!(s.outside_change().unwrap());
    let built = s.built().cloned();
    assert!(until(&mut s, |s| s.built() != built.as_ref()));
    settle(&mut s);
    let work = s.work();
    for round in 0..K {
        marked(round);
        assert!(reported(&s), "round {round}: nothing was reported");
        assert!(!s.outside_change().unwrap(), "round {round}");
    }
    assert_eq!(s.work(), work);
}

#[test]
fn a_viewed_pptx_removed_is_gone_and_imported_again_when_back() {
    let dir = scratch("follow-pptx-gone");
    let file = dir.join("talk.pptx");
    std::fs::write(&file, package(&deck_files())).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    let built = s.built().unwrap().clone();
    std::fs::remove_file(&file).unwrap();
    assert!(until(&mut s, |s| s.state().source == SourceState::Gone));
    assert_eq!(s.built(), Some(&built));
    std::fs::write(&file, package(&retitled("Back"))).unwrap();
    assert!(until(&mut s, |s| s.state().source == SourceState::Followed));
    assert!(
        until(&mut s, |s| s.built() != Some(&built)),
        "imported again"
    );
}

#[test]
fn a_viewed_pptx_saved_unreadable_keeps_the_deck_as_imported_before() {
    let dir = scratch("follow-pptx-unreadable");
    let file = dir.join("talk.pptx");
    std::fs::write(&file, package(&deck_files())).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    let built = s.built().unwrap().clone();
    save(&file, b"not a package");
    assert!(until(&mut s, |s| s.reimport_problem().is_some()));
    assert_eq!(s.built(), Some(&built));
    assert_eq!(s.problem().map(ToString::to_string), None);
    assert_eq!(s.state().build, BuildState::Built { parts: 2 });
    save(&file, &package(&retitled("Readable")));
    assert!(until(&mut s, |s| s.reimport_problem().is_none()));
    assert_ne!(s.built(), Some(&built), "imported again once readable");
}

/// `zip` encrypted with `password` as PowerPoint encrypts a package, its salts and keys filled
/// from `seed` up, so each package differs and every run makes the same ones.
fn encrypted(zip: &[u8], password: &str, seed: u8) -> Vec<u8> {
    let mut next = seed;
    let mut random = |bytes: &mut [u8]| {
        for b in bytes {
            next = next.wrapping_mul(31).wrapping_add(7);
            *b = next;
        }
    };
    typeslides_pptx::encrypt(zip, password, &mut random).unwrap()
}

/// Whether the import refused a package with a reading error `is` takes.
fn refused(result: Result<Session, DocError>, is: impl Fn(&PptxError) -> bool) -> bool {
    match result {
        Err(e) => match e.product::<DeckError>() {
            Some(DeckError::Read(read)) => is(read),
            _ => panic!("refused by something else: {e}"),
        },
        Ok(_) => panic!("opened"),
    }
}

/// A PPTX file encrypted with a password opens only with it, and a save of the file encrypted
/// again is imported again with the password the session was opened with, its changed slide
/// alone built, equal to a fresh import of the package unencrypted.
#[test]
fn an_encrypted_pptx_opens_with_its_password_and_is_imported_again_with_it_k_times() {
    let dir = scratch("follow-pptx-encrypted");
    let file = dir.join("talk.pptx");
    let zips = [package(&deck_files()), package(&retitled("Regions"))];
    std::fs::write(&file, encrypted(&zips[0], "tika", 1)).unwrap();
    let origin = || PackageOrigin::File(file.clone());
    let limits = ReadLimits::default();

    assert!(refused(
        Session::view_pptx(origin(), &limits, None),
        |e| matches!(e, PptxError::Encrypted)
    ));
    assert!(refused(
        Session::view_pptx_unlocked(origin(), &limits, &Unlocking::password("wrong"), None, None),
        |e| matches!(e, PptxError::Encryption(CryptoError::WrongPassword))
    ));

    let mut s =
        Session::view_pptx_unlocked(origin(), &limits, &Unlocking::password("tika"), None, None)
            .unwrap();
    assert_eq!(s.state().source, SourceState::Followed);
    assert_eq!(s.state().build, BuildState::Built { parts: 2 });
    for round in 1..=2 * K {
        let zip = &zips[round % 2];
        let before = s.work();
        save(&file, &encrypted(zip, "tika", round as u8 + 1));
        assert!(
            until(&mut s, |s| s.work().builds > before.builds),
            "round {round}: the saved file was not imported again: {:?}",
            s.reimport_problem().map(ToString::to_string)
        );
        settle(&mut s);
        assert_eq!(
            s.work().parts.parts_built - before.parts.parts_built,
            1,
            "round {round}: the changed slide alone is built"
        );
        let full = Session::view_pptx(
            PackageOrigin::Memory(zip.clone().into()),
            &ReadLimits::default(),
            None,
        )
        .unwrap();
        assert_eq!(s.built(), full.built(), "round {round}");
        assert!(s.reimport_problem().is_none());
    }
}

/// `bytes` with one character of the keyed hash its descriptor holds changed, the package left
/// as it was: the right password opens it only when its integrity check is waived.
fn failing_its_check(bytes: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let attribute = b"encryptedHmacValue=\"";
    let at = bytes
        .windows(attribute.len())
        .position(|w| w == attribute)
        .expect("the agile descriptor names its keyed hash")
        + attribute.len();
    bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
    bytes
}

/// A package whose integrity check does not match is refused after the right password unless
/// it is opened unverified, as the person answers PowerPoint's question.
#[test]
fn an_encrypted_pptx_failing_its_integrity_check_opens_only_unverified() {
    let bytes = failing_its_check(&encrypted(&package(&deck_files()), "tika", 9));
    let origin = || PackageOrigin::Memory(bytes.clone().into());
    let limits = ReadLimits::default();
    assert!(refused(
        Session::view_pptx_unlocked(origin(), &limits, &Unlocking::password("tika"), None, None),
        |e| matches!(e, PptxError::Encryption(CryptoError::Integrity))
    ));
    let unverified = Unlocking {
        password: Some("tika".into()),
        open_unverified: true,
        ..Unlocking::default()
    };
    let s = Session::view_pptx_unlocked(origin(), &limits, &unverified, None, None).unwrap();
    assert_eq!(s.state().build, BuildState::Built { parts: 2 });
}

/// The answer to the integrity question is for the bytes the file had. A save with the same
/// bytes keeps it; a file that changed and fails its check again is not imported and says so,
/// once, the unlocking kept holds the password alone, and a file that changed and passes its
/// check is imported without a question.
#[test]
fn a_waived_integrity_check_holds_for_the_bytes_it_was_given_for_k_times() {
    let dir = scratch("follow-pptx-waived");
    let file = dir.join("talk.pptx");
    let zips = [package(&deck_files()), package(&retitled("Regions"))];
    let waived = failing_its_check(&encrypted(&zips[0], "tika", 9));
    std::fs::write(&file, &waived).unwrap();
    let limits = ReadLimits::default();
    let unverified = Unlocking {
        password: Some("tika".into()),
        open_unverified: true,
        ..Unlocking::default()
    };
    let mut s = Session::view_pptx_unlocked(
        PackageOrigin::File(file.clone()),
        &limits,
        &unverified,
        None,
        None,
    )
    .unwrap();
    let (_, kept) = s.package_file().expect("a PPTX file is viewed");
    assert_eq!(kept.password.as_deref(), Some("tika"));
    assert!(!kept.open_unverified, "an answer is bound to its bytes");
    let first =
        Session::view_pptx(PackageOrigin::Memory(zips[0].clone().into()), &limits, None).unwrap();
    assert_eq!(s.built(), first.built());

    for round in 1..=K {
        // The same bytes saved again: the answer holds, nothing is asked.
        save(&file, &waived);
        settle(&mut s);
        assert!(s.take_reimport_problem().is_none(), "round {round}");
        assert!(s.reimport_problem().is_none(), "round {round}");

        // Other bytes failing the check: not imported, asked once.
        let other = failing_its_check(&encrypted(&zips[1], "tika", 20 + round as u8));
        save(&file, &other);
        assert!(
            until(&mut s, |s| s.reimport_problem().is_some()),
            "round {round}: the file that fails its check was imported"
        );
        assert!(
            matches!(
                s.take_reimport_problem()
                    .and_then(DocError::product::<DeckError>),
                Some(DeckError::Read(PptxError::Encryption(
                    CryptoError::Integrity
                )))
            ),
            "round {round}"
        );
        assert!(s.take_reimport_problem().is_none(), "asked once");
        settle(&mut s);
        assert_eq!(
            s.built(),
            first.built(),
            "round {round}: the deck shown stays"
        );
        assert!(!s.package_file().unwrap().1.open_unverified);

        // The first bytes again: the answer holds for them.
        save(&file, &waived);
        assert!(
            until(&mut s, |s| s.reimport_problem().is_none()),
            "round {round}: the bytes answered for were refused"
        );
        settle(&mut s);
        assert_eq!(s.built(), first.built(), "round {round}");
    }

    // Other bytes that pass the check open without a question.
    let before = s.work();
    save(&file, &encrypted(&zips[1], "tika", 99));
    assert!(
        until(&mut s, |s| s.work().builds > before.builds),
        "the file that passes its check was not imported: {:?}",
        s.reimport_problem().map(ToString::to_string)
    );
    assert!(s.take_reimport_problem().is_none());
    assert_ne!(s.built(), first.built());
}

#[test]
fn a_package_in_memory_is_fixed() {
    let s = Session::view_pptx(
        PackageOrigin::Memory(package(&deck_files()).into()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(s.state().source, SourceState::Fixed);
    assert_eq!(s.watch_pending(), None);
}

#[test]
fn the_build_states_are_read_from_the_session() {
    let mut s = Session::from_files(deck_files(), ENTRY, None);
    let state = s.state();
    assert_eq!(state.build, BuildState::Built { parts: 2 });
    assert_eq!(state.source, SourceState::Fixed);
    assert_eq!(state.writer, None);

    let deck = String::from_utf8(s.files().read(ENTRY).unwrap().to_vec()).unwrap();
    let at = deck.find("<Two />").unwrap();
    s.edit(&[SourcePatch {
        file: ENTRY.into(),
        range: at..at + "<Two />".len(),
        text: "<Two".into(),
    }])
    .unwrap();
    assert_eq!(s.state().build, BuildState::Stale, "the last build stays");
    assert!(s.built().is_some() && s.problem().is_some());

    let mut broken = deck_files();
    broken.insert(ENTRY.into(), b"export default (<Presentation".to_vec());
    let failed = Session::view_files(broken, ENTRY, None);
    assert_eq!(failed.state().build, BuildState::Failed);

    let mut empty = deck_files();
    let text = String::from_utf8(empty[ENTRY].clone())
        .unwrap()
        .replace("<One />", "")
        .replace("<Two />", "");
    empty.insert(ENTRY.into(), text.into_bytes());
    let none = Session::view_files(empty, ENTRY, None);
    assert_eq!(none.state().build, BuildState::Built { parts: 0 });
}
