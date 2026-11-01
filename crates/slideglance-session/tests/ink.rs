//! A slide's ink kept, changed and taken out by a session that views its deck: the change is
//! written where the deck lives (the deck folder's source and InkML file under its write lock,
//! the PPTX file's slide part, relationships, content types and ink part, or memory), the deck
//! is built again through the fast path with the one slide built again, and the session's own
//! write is no change from outside.

mod common;
#[path = "common/signed.rs"]
mod signed;

use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::deck_files;
use slideglance_doc::{Built, ENTRY, Files, InkEdit, InkEditError, import_pptx};
use slideglance_model::ink::{InkBrush, InkPoint, InkTrace};
use slideglance_model::schema::p;
use slideglance_pptx::{PackageOrigin, ReadLimits};
use slideglance_session::{Event, Opening, Saved, Session, SessionError, SessionThread};

/// The test deck imported from the package it exports: modules carrying the import marker,
/// which a content part is written in.
fn imported() -> Files {
    let package = slideglance_doc::export_pptx(&deck_files(), ENTRY, None).unwrap();
    import_pptx(&package).unwrap().files
}

/// A folder holding `files` under the test's temporary directory.
fn folder_of(name: &str, files: &Files) -> PathBuf {
    let root = scratch(name);
    for (path, bytes) in files {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    root
}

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

fn stroke(y: f64) -> InkTrace {
    let at = |x: f64, y: f64| InkPoint {
        x,
        y,
        pressure: None,
    };
    InkTrace {
        brush: InkBrush {
            color: [0xD1, 0x34, 0x38],
            width: 19_080.0,
            height: 19_080.0,
            ..InkBrush::default()
        },
        points: vec![
            at(2_540_160.0, y),
            at(3_810_240.0, y + 1_270_080.0),
            at(5_080_320.0, y),
        ],
    }
}

/// The number of content parts each slide of the build holds.
fn parts(built: Option<&Built>) -> Vec<usize> {
    built
        .unwrap()
        .deck
        .slides
        .iter()
        .map(|s| content_parts(&s.slide))
        .collect()
}

fn content_parts(slide: &p::Slide) -> usize {
    slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .map_or(0, |t| {
            t.choice
                .iter()
                .filter(|c| matches!(c, p::GroupShapeChoiceChoice::ContentPart(_)))
                .count()
        })
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn entries(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut v = Vec::new();
            f.read_to_end(&mut v).unwrap();
            (f.name().unwrap().into_owned(), v)
        })
        .collect()
}

fn differing(a: &[u8], b: &[u8]) -> BTreeSet<String> {
    let (a, b) = (entries(a), entries(b));
    a.keys()
        .chain(b.keys())
        .filter(|k| a.get(*k) != b.get(*k))
        .cloned()
        .collect()
}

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

#[test]
fn a_viewed_pptx_takes_ink_in_its_slide_parts_alone_and_is_not_imported_again_for_it() {
    let dir = scratch("ink-pptx");
    let file = dir.join("talk.pptx");
    let original = slideglance_doc::export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(parts(s.built()), vec![0, 0]);
    let kept = s
        .set_slide_ink(
            1,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0), stroke(3_810_240.0)],
            }],
        )
        .unwrap();
    assert_eq!(kept.saved, Saved::File);
    let asset = kept.added[0].clone();
    assert_eq!(parts(s.built()), vec![0, 1]);
    equals_full_build(&s);
    let written = std::fs::read(&file).unwrap();
    let changed = differing(&original, &written);
    assert_eq!(changed.len(), 4, "{changed:?}");
    assert!(changed.contains(&format!("ppt/{asset}")));
    assert!(changed.contains("[Content_Types].xml"));
    // Its own write is not imported again.
    let work = s.work();
    assert!(!drained_for(&mut s, Duration::from_millis(800)));
    assert!(!s.outside_change().unwrap());
    assert_eq!(s.work().evaluations, work.evaluations);

    // One stroke taken out: the part holds the other; the last one taken out takes the part.
    s.set_slide_ink(
        1,
        &[InkEdit::Replace {
            asset: asset.clone(),
            traces: vec![stroke(3_810_240.0)],
        }],
    )
    .unwrap();
    assert_eq!(parts(s.built()), vec![0, 1]);
    equals_full_build(&s);
    let one = std::fs::read(&file).unwrap();
    assert_eq!(
        differing(&written, &one),
        BTreeSet::from([format!("ppt/{asset}"), slide_part(&one, 1)])
    );
    s.set_slide_ink(1, &[InkEdit::Remove { asset }]).unwrap();
    assert_eq!(parts(s.built()), vec![0, 0]);
    equals_full_build(&s);
    assert!(differing(&original, &std::fs::read(&file).unwrap()).is_empty());
}

/// The part name of the slide at `index` of the package's slide list.
fn slide_part(package: &[u8], index: usize) -> String {
    let e = entries(package);
    let pres = String::from_utf8_lossy(&e["ppt/presentation.xml"]).into_owned();
    let rels = String::from_utf8_lossy(&e["ppt/_rels/presentation.xml.rels"]).into_owned();
    let id = pres
        .split("<p:sldId ")
        .nth(index + 1)
        .unwrap()
        .split("r:id=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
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
    format!("ppt/{}", target.trim_start_matches("/ppt/"))
}

#[test]
fn ink_in_a_signed_pptx_drops_its_signature_and_says_so() {
    let dir = scratch("ink-signed");
    let file = dir.join("talk.pptx");
    let original = slideglance_doc::export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, signed::signed(&original)).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    let kept = s
        .set_slide_ink(
            1,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap();
    assert_eq!(kept.saved, Saved::FileSignatureDropped);
    let zip = zip::ZipArchive::new(Cursor::new(std::fs::read(&file).unwrap())).unwrap();
    assert!(
        !zip.file_names()
            .any(|n| n.unwrap().starts_with("_xmlsignatures/")),
        "the signature parts are still in the file"
    );
}

#[test]
fn a_viewed_folder_writes_the_ink_file_and_the_slide_source() {
    let root = folder_of("ink-folder", &imported());
    let mut s = Session::view(&root, None).unwrap();
    let kept = s
        .set_slide_ink(
            0,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap();
    assert_eq!(kept.saved, Saved::File);
    let asset = &kept.added[0];
    assert!(root.join(asset).exists());
    assert_eq!(parts(s.built()), vec![1, 0]);
    equals_full_build(&s);
    s.set_slide_ink(
        0,
        &[InkEdit::Remove {
            asset: asset.clone(),
        }],
    )
    .unwrap();
    assert!(!root.join(asset).exists());
    assert_eq!(parts(s.built()), vec![0, 0]);
    equals_full_build(&s);
}

#[test]
fn a_deck_in_memory_keeps_ink_in_memory_and_a_writer_records_a_step() {
    let mut viewed = Session::view_files(imported(), ENTRY, None);
    let kept = viewed
        .set_slide_ink(
            0,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap();
    assert_eq!(kept.saved, Saved::Memory);
    assert_eq!(parts(viewed.built()), vec![1, 0]);
    let mut writer = Session::from_files(imported(), ENTRY, None);
    writer
        .set_slide_ink(
            0,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap();
    assert_eq!(parts(writer.built()), vec![1, 0]);
    assert!(writer.undo().unwrap());
    assert_eq!(parts(writer.built()), vec![0, 0]);
    equals_full_build(&writer);
}

#[test]
fn a_slide_written_in_an_authored_module_is_refused() {
    let mut s = Session::view_files(deck_files(), ENTRY, None);
    let err = s
        .set_slide_ink(
            0,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap_err();
    assert!(
        matches!(err, SessionError::Ink(InkEditError::Authored(0))),
        "{err}"
    );
    assert_eq!(parts(s.built()), vec![0, 0]);
}

fn describe(error: &slideglance_doc::DocError) -> String {
    error.to_string()
}

#[test]
fn a_thread_answers_where_the_ink_was_kept_and_builds_it() {
    let root = folder_of("ink-thread", &imported());
    let thread = SessionThread::start(Opening::Folder(root), None, describe).unwrap();
    let patience = Duration::from_secs(30);
    assert!(matches!(
        thread.wait_event(patience),
        Some(Event::Opened(Ok(_)))
    ));
    thread.set_slide_ink(
        1,
        vec![InkEdit::Add {
            traces: vec![stroke(2_540_160.0)],
        }],
    );
    match thread.wait_event(patience) {
        Some(Event::Ink { slide, result, .. }) => {
            assert_eq!(slide, 1);
            assert_eq!(result.unwrap().saved, Saved::File);
        }
        _ => panic!("no answer"),
    }
    match thread.wait_event(patience) {
        Some(Event::Built(snapshot)) => {
            let snapshot: slideglance_session::Snapshot<String> = snapshot;
            let deck = snapshot.deck.unwrap();
            assert_eq!(content_parts(&deck.slides[1].slide), 1);
        }
        _ => panic!("no build"),
    }
}
