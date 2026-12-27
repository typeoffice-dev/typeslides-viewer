//! The time a package the session writes says it was saved at: the one on the clock the app gives,
//! in the file followed and in the package exported from memory; without a clock, and where
//! nothing was saved, the package keeps the time it states.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::deck_files;
use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
use typecore_package::deferred::PackageOrigin;
use typecore_package::{ReadLimits, Unlocking};
use typecore_session::{Opener, Session, SessionThread};
use typeslides_doc::{
    DeckModel, ENTRY, InkEdit, Properties, SavedAt, build, import_pptx, write_pptx_at,
};
use typeslides_pptx::{encrypt, unlock};
use typeslides_session::{Opening, SlidesSession, SlidesThread};

const MADE: &str = "2021-02-03T00:00:00Z";
const NOW: &str = "2026-01-02T03:04:05Z";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The clock these tests give a session.
fn clock() -> Option<SavedAt> {
    SavedAt::new((2026, 1, 2), (3, 4, 5))
}

/// The test deck as a package made and saved at [`MADE`].
fn package() -> Vec<u8> {
    let built = build(&deck_files(), ENTRY, None).unwrap();
    write_pptx_at(&built, SavedAt::new((2021, 2, 3), (0, 0, 0)))
        .unwrap()
        .bytes
}

/// The times `package` states: when it was made and when it was saved last.
fn times(package: &[u8]) -> (Option<String>, Option<String>) {
    let files = import_pptx(package).unwrap().files;
    let built = build(&files, ENTRY, None).unwrap();
    let stated = Properties::of(&DeckModel::of(&built).deck).unwrap_or_default();
    (stated.created, stated.modified)
}

fn stated(created: &str, modified: &str) -> (Option<String>, Option<String>) {
    (Some(created.to_owned()), Some(modified.to_owned()))
}

fn stroke() -> InkEdit {
    let at = |x: f64, y: f64| InkPoint {
        x,
        y,
        pressure: None,
    };
    InkEdit::Add {
        traces: vec![InkTrace {
            brush: InkBrush {
                color: [0xD1, 0x34, 0x38],
                width: 19_080.0,
                height: 19_080.0,
                ..InkBrush::default()
            },
            points: vec![at(2_540_160.0, 2_540_160.0), at(3_810_240.0, 3_810_240.0)],
            at: None,
        }],
    }
}

fn counter() -> impl FnMut(&mut [u8]) {
    let mut n = 0u8;
    move |bytes: &mut [u8]| {
        for b in bytes {
            n = n.wrapping_add(7);
            *b = n;
        }
    }
}

/// A session following the package written to a file of its own, by the clock.
fn followed(name: &str) -> (Session, PathBuf) {
    let file = scratch(name).join("talk.pptx");
    std::fs::write(&file, package()).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    s.date_saves(clock);
    (s, file)
}

/// A session over `package` in memory, opened as `unlocking` answers, by the clock.
fn in_memory(package: Vec<u8>, unlocking: &Unlocking) -> Session {
    let mut s = Session::view_pptx_unlocked(
        PackageOrigin::Memory(package.into()),
        &ReadLimits::default(),
        unlocking,
        None,
        None,
    )
    .unwrap();
    s.date_saves(clock);
    s
}

#[test]
fn a_slide_hidden_in_a_file_states_when_it_was_saved() {
    let (mut s, file) = followed("saved-at-hidden");
    assert_eq!(
        times(&std::fs::read(&file).unwrap()),
        stated(MADE, MADE),
        "opened, not saved"
    );
    s.set_slides_hidden(&BTreeSet::from([1]), true).unwrap();
    assert_eq!(times(&std::fs::read(&file).unwrap()), stated(MADE, NOW));
}

#[test]
fn ink_kept_in_a_file_states_when_it_was_saved() {
    let (mut s, file) = followed("saved-at-ink");
    s.set_slide_ink(1, &[stroke()]).unwrap();
    assert_eq!(times(&std::fs::read(&file).unwrap()), stated(MADE, NOW));
}

#[test]
fn ink_written_in_the_background_states_when_it_was_saved() {
    let (mut s, file) = followed("saved-at-background");
    s.write_ink_in_background(Arc::new(|| {}));
    s.set_slide_ink(1, &[stroke()]).unwrap();
    s.finish_ink_writes();
    assert!(s.take_ink_lost().is_none());
    assert_eq!(times(&std::fs::read(&file).unwrap()), stated(MADE, NOW));
}

/// The app's way: the session opened on its thread is given the clock as it is opened.
#[test]
fn a_session_on_its_thread_states_when_it_saved() {
    let file = scratch("saved-at-thread").join("talk.pptx");
    std::fs::write(&file, package()).unwrap();
    let open = Opening::Pptx(file.clone(), ReadLimits::default()).opener(None);
    let dated: Opener = Box::new(move |progress| {
        let mut session = open(progress)?;
        session.date_saves(clock);
        Ok(session)
    });
    let thread = SessionThread::spawn(dated, ToString::to_string).unwrap();
    thread.set_slide_ink(1, vec![stroke()]);
    // Its end waits for the edits answered and not yet written.
    drop(thread);
    assert_eq!(times(&std::fs::read(&file).unwrap()), stated(MADE, NOW));
}

#[test]
fn a_package_exported_states_when_it_was_exported() {
    let original = package();
    let mut s = in_memory(original.clone(), &Unlocking::default());
    assert_eq!(
        s.export_package(&mut counter()).unwrap().bytes,
        original,
        "nothing changed: the package comes back as it was opened"
    );
    s.set_slide_ink(1, &[stroke()]).unwrap();
    s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap();
    let exported = s.export_package(&mut counter()).unwrap();
    assert!(exported.warnings.is_empty(), "{:?}", exported.warnings);
    assert_eq!(times(&exported.bytes), stated(MADE, NOW));
}

#[test]
fn a_protected_package_exported_states_when_it_was_exported() {
    let protected = encrypt(&package(), "pw", &mut counter()).unwrap();
    let unlocking = Unlocking::password("pw");
    let mut s = in_memory(protected, &unlocking);
    s.set_slide_ink(1, &[stroke()]).unwrap();
    let exported = s.export_package(&mut counter()).unwrap();
    let zip = unlock(&exported.bytes, &unlocking).unwrap().zip;
    assert_eq!(times(&zip), stated(MADE, NOW));
}

/// A package repaired as it was opened is another file than the one read, so it states when it was
/// written though no slide changed.
#[test]
fn a_repaired_package_states_when_it_was_exported() {
    let mut damaged = package();
    let end = damaged
        .windows(4)
        .rposition(|w| w == [b'P', b'K', 5, 6])
        .unwrap();
    damaged.truncate(end);
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    let mut s = in_memory(damaged, &repair);
    let exported = s.export_package(&mut counter()).unwrap();
    assert_eq!(times(&exported.bytes), stated(MADE, NOW));
}

/// The session reads no clock of its own: without one, a write leaves the time the package states.
#[test]
fn without_a_clock_a_package_keeps_the_time_it_states() {
    let mut s = Session::view_pptx(
        PackageOrigin::Memory(package().into()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    s.set_slide_ink(1, &[stroke()]).unwrap();
    let exported = s.export_package(&mut counter()).unwrap();
    assert_eq!(times(&exported.bytes), stated(MADE, MADE));
}
