//! Hiding slides from the slide show, the one change a session that views its deck makes: the
//! slide's state is written where the deck lives (the deck folder's source under its write lock,
//! the PPTX file's slide part, or memory), the deck is built again through the fast path with
//! the one slide built again, and the session's own write is no change from outside.

mod common;
#[path = "common/signed.rs"]
mod signed;

use slideglance_session::SlidesSession;
use slideglance_session::SlidesSnapshotOf;
use slideglance_session::SlidesThread;
use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{deck_copy, deck_files};
use slideglance_doc::{DeckModel, ENTRY, HiddenError};
use slideglance_session::{Opening, SlidesError, SlidesEvent};
use typecore_doc::Built;
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_session::SessionError;
use typecore_session::{Event, Saved, Session, SessionThread, Snapshot};

fn hidden(built: Option<&Built>) -> Vec<usize> {
    let deck = &DeckModel::of(built.unwrap()).deck;
    (0..deck.slides.len())
        .filter(|i| deck.slides[*i].slide.show == Some(false))
        .collect()
}

/// The session's build is the one the full path makes from its files.
fn equals_full_build(s: &Session) {
    let full = slideglance_doc::build(s.files(), ENTRY, None).unwrap();
    assert!(
        s.problem().is_none(),
        "{:?}",
        s.problem().map(ToString::to_string)
    );
    assert!(
        s.built() == Some(&full),
        "the fast path's build differs from the full path's"
    );
}

/// Drains the watch until `span` passes; says whether any drain built again.
fn drained_for(s: &mut Session, span: Duration) -> bool {
    let end = Instant::now() + span;
    let mut built = false;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        built |= s
            .wait_for_changes(left.min(Duration::from_millis(100)))
            .unwrap();
    }
    built
}

fn slide_two(root: &Path) -> String {
    std::fs::read_to_string(root.join("slides/two.tsx")).unwrap()
}

#[test]
fn a_viewed_folder_hides_a_slide_in_its_source_and_builds_that_slide_alone() {
    let root = deck_copy("hidden-folder");
    let before = slide_two(&root);
    let mut s = Session::view(&root, None).unwrap();
    assert!(s.is_viewing());
    let work = s.work();
    let saved = s.set_slides_hidden(&BTreeSet::from([1]), true).unwrap();
    assert_eq!(saved, Saved::File);
    assert_eq!(hidden(s.built()), vec![1]);
    assert!(
        slide_two(&root).contains("<Slide hidden"),
        "{}",
        slide_two(&root)
    );
    equals_full_build(&s);
    let after = s.work();
    assert_eq!(
        after.parts.parts_built - work.parts.parts_built,
        1,
        "{after:?}"
    );
    assert!(
        after.parts.parts_reused > work.parts.parts_reused,
        "{after:?}"
    );
    assert!(s.history().entries().is_empty(), "a view keeps no history");
    assert!(
        !drained_for(&mut s, Duration::from_millis(800)),
        "its own write changes nothing"
    );
    s.set_slides_hidden(&BTreeSet::from([1]), false).unwrap();
    assert_eq!(hidden(s.built()), Vec::<usize>::new());
    assert_eq!(
        slide_two(&root),
        before,
        "shown again, the source is as it was written"
    );
    equals_full_build(&s);
}

#[test]
fn a_folder_another_session_writes_refuses_with_its_holder_named() {
    let root = deck_copy("hidden-locked");
    let _writer = Session::open(&root, None).unwrap();
    let mut s = Session::view(&root, None).unwrap();
    let err = s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap_err();
    assert!(
        matches!(&err, SessionError::Locked { holder: Some(h) } if h.pid == std::process::id()),
        "{err}"
    );
    assert_eq!(hidden(s.built()), Vec::<usize>::new(), "nothing changed");
}

#[test]
fn a_writing_session_records_the_change_as_a_step_it_undoes() {
    let root = deck_copy("hidden-writer");
    let before = slide_two(&root);
    let mut s = Session::open(&root, None).unwrap();
    s.set_slides_hidden(&BTreeSet::from([1]), true).unwrap();
    assert_eq!(hidden(s.built()), vec![1]);
    assert_eq!(s.history().entries().len(), 1);
    assert!(s.undo().unwrap());
    assert_eq!(hidden(s.built()), Vec::<usize>::new());
    assert_eq!(slide_two(&root), before);
    equals_full_build(&s);
}

#[test]
fn a_slide_out_of_the_deck_is_refused_and_one_in_memory_is_kept_in_memory() {
    let mut s = Session::view_files(deck_files(), ENTRY, None);
    let err = s.set_slides_hidden(&BTreeSet::from([5]), true).unwrap_err();
    assert!(
        matches!(
            err.product(),
            Some(SlidesError::Hidden(HiddenError::NoSlide(5)))
        ),
        "{err}"
    );
    assert_eq!(
        s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap(),
        Saved::Memory
    );
    assert_eq!(hidden(s.built()), vec![0]);
    equals_full_build(&s);
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The `show` attribute of the root of each slide part, in the order of the slide list.
fn package_shows(file: &Path) -> Vec<Option<String>> {
    let bytes = std::fs::read(file).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut read = |name: &str| {
        let mut text = String::new();
        zip.by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    };
    let presentation = read("ppt/presentation.xml");
    let rels = read("ppt/_rels/presentation.xml.rels");
    presentation
        .split("<p:sldId ")
        .skip(1)
        .map(|s| {
            s.split("r:id=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_string()
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|id| {
            let rel = rels
                .split("<Relationship ")
                .find(|r| r.contains(&format!("Id=\"{id}\"")))
                .unwrap();
            let target = rel
                .split("Target=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap();
            let xml = read(&format!("ppt/{}", target.trim_start_matches("/ppt/")));
            let root = &xml[xml.find("<p:sld ").unwrap()..];
            let root = &root[..root.find('>').unwrap()];
            root.split(" show=\"")
                .nth(1)
                .map(|v| v.split('"').next().unwrap().to_string())
        })
        .collect()
}

/// The names of the entries of the package `file`.
fn package_entries(file: &Path) -> Vec<String> {
    let zip = zip::ZipArchive::new(Cursor::new(std::fs::read(file).unwrap())).unwrap();
    zip.file_names().map(|n| n.unwrap().to_string()).collect()
}

#[test]
fn hiding_a_slide_of_a_signed_pptx_drops_its_signature_and_says_so() {
    let dir = scratch("hidden-signed");
    let file = dir.join("talk.pptx");
    let original = slideglance_doc::export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, signed::signed(&original)).unwrap();
    assert!(package_entries(&file).contains(&"_xmlsignatures/sig1.xml".to_string()));
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(
        s.set_slides_hidden(&BTreeSet::from([1]), true).unwrap(),
        Saved::FileSignatureDropped
    );
    assert_eq!(package_shows(&file), vec![None, Some("0".to_string())]);
    assert!(
        !package_entries(&file)
            .iter()
            .any(|n| n.starts_with("_xmlsignatures/")),
        "{:?}",
        package_entries(&file)
    );
    // Showing it again writes an unsigned package: nothing is lost.
    assert_eq!(
        s.set_slides_hidden(&BTreeSet::from([1]), false).unwrap(),
        Saved::File
    );
}

#[test]
fn a_viewed_pptx_takes_show_0_in_its_slide_part_and_is_not_imported_again_for_it() {
    let dir = scratch("hidden-pptx");
    let file = dir.join("talk.pptx");
    let original = slideglance_doc::export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(
        s.set_slides_hidden(&BTreeSet::from([1]), true).unwrap(),
        Saved::File
    );
    assert_eq!(package_shows(&file), vec![None, Some("0".to_string())]);
    assert_eq!(hidden(s.built()), vec![1]);
    equals_full_build(&s);
    let work = s.work();
    assert!(
        !drained_for(&mut s, Duration::from_millis(800)),
        "its own write is not imported"
    );
    assert!(!s.outside_change().unwrap());
    assert_eq!(
        s.work().evaluations,
        work.evaluations,
        "nothing was built again"
    );
    s.set_slides_hidden(&BTreeSet::from([1]), false).unwrap();
    assert_eq!(package_shows(&file), vec![None, None]);
    assert_eq!(hidden(s.built()), Vec::<usize>::new());
    // A save from outside is still taken.
    let hidden_elsewhere = slideglance_pptx::set_slides_hidden(
        &std::fs::read(&file).unwrap(),
        &BTreeSet::from([0]),
        true,
        &ReadLimits::default(),
    )
    .unwrap();
    let temp = file.with_extension("saving");
    std::fs::write(&temp, &hidden_elsewhere.bytes).unwrap();
    std::fs::rename(&temp, &file).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while hidden(s.built()) != vec![0] && Instant::now() < end {
        s.wait_for_changes(Duration::from_millis(200)).unwrap();
    }
    assert_eq!(
        hidden(s.built()),
        vec![0],
        "a save from outside is imported again"
    );
}

const PATIENCE: Duration = Duration::from_secs(30);

fn describe(error: &typecore_doc::DocError) -> String {
    error.to_string()
}

#[test]
fn a_thread_answers_where_the_change_was_kept_and_builds_it_and_its_own_write_is_no_change() {
    let root = deck_copy("hidden-thread");
    let thread = SessionThread::start(Opening::Folder(root.clone()), None, describe).unwrap();
    assert!(matches!(
        thread.wait_event(PATIENCE),
        Some(Event::Opened(Ok(_)))
    ));
    // Held, as during a show: the own write is still not a change that waits.
    thread.hold(true);
    thread.set_slides_hidden(BTreeSet::from([0, 1]), true);
    match thread.wait_event(PATIENCE) {
        Some(Event::Product(product)) => match SlidesEvent::of(product).unwrap() {
            SlidesEvent::Hidden {
                slides,
                hidden,
                result,
            } => {
                assert_eq!(slides, BTreeSet::from([0, 1]));
                assert!(hidden);
                assert_eq!(result.unwrap(), Saved::File);
            }
            other => panic!("not the answer: {other:?}"),
        },
        Some(Event::Built(_)) => panic!("built before the answer"),
        Some(Event::Waiting) => panic!("waiting before the answer"),
        Some(Event::Failed(e)) => panic!("failed: {e}"),
        _ => panic!("no answer"),
    }
    let built: Snapshot<String> = match thread.wait_event(PATIENCE) {
        Some(Event::Built(snapshot)) => snapshot,
        _ => panic!("no build"),
    };
    let deck = built.deck().cloned().unwrap();
    assert!(deck.slides.iter().all(|s| s.slide.show == Some(false)));
    let end = Instant::now() + Duration::from_millis(1500);
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if let Some(event) = thread.wait_event(left) {
            panic!(
                "the own write made an event: {}",
                match event {
                    Event::Waiting => "waiting",
                    Event::Built(_) => "built",
                    _ => "other",
                }
            );
        }
    }
}
