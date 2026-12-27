//! A slide's ink kept, changed and taken out by a session that views its deck: the change is
//! written where the deck lives (the deck folder's source and InkML file under its write lock,
//! the PPTX file's slide part, relationships, content types and ink part, or memory), the deck
//! is built again through the fast path with the one slide built again, and the session's own
//! write is no change from outside.

use crate::common;
use crate::signed;

use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::deck_files;
use typecore_doc::Built;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_session::SessionError;
use typecore_session::{Event, Saved, Session, SessionThread};
use typeslides_doc::{DeckModel, ENTRY, InkEdit, InkEditError, import_pptx};
use typeslides_doc::{build, export_pptx};
use typeslides_model::schema::p;
use typeslides_registry::kinds::SLIDE;
use typeslides_session::SlidesSession;
use typeslides_session::SlidesSnapshotOf;
use typeslides_session::SlidesThread;
use typeslides_session::{Opening, SlidesError, SlidesEvent};

/// The test deck imported from the package it exports: modules carrying the import marker,
/// which a content part is written in.
fn imported() -> Files {
    let package = export_pptx(&deck_files(), ENTRY, None).unwrap();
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
    let full = build(s.files(), ENTRY, None).unwrap();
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
        at: None,
    }
}

/// The number of content parts each slide of the build holds.
fn parts(built: Option<&Built>) -> Vec<usize> {
    DeckModel::of(built.unwrap())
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
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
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

#[test]
fn a_stroke_kept_with_its_time_has_it_in_the_file() {
    let dir = scratch("ink-time");
    let file = dir.join("talk.pptx");
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    let (first, second) = (1_793_409_431_413.0, 1_793_409_433_247.0);
    let mut early = stroke(2_540_160.0);
    early.at = Some(first);
    let mut late = stroke(3_810_240.0);
    late.at = Some(second);
    let kept = s
        .set_slide_ink(
            1,
            &[InkEdit::Add {
                traces: vec![late, early],
            }],
        )
        .unwrap();
    let written = entries(&std::fs::read(&file).unwrap());
    let inkml = &written[&format!("ppt/{}", kept.added[0])];
    let text = String::from_utf8_lossy(inkml);
    assert!(
        text.contains(r#"<inkml:timestamp xml:id="ts0" timeString="2026-10-31T01:17:11.413"/>"#),
        "{text}"
    );
    let read = typecore_model::ink::read_inkml(inkml, 100_000);
    assert_eq!(
        read.iter().map(|t| t.at).collect::<Vec<_>>(),
        [Some(second), Some(first)]
    );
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
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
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

/// The slide's timing appears the ink: with the ink taken out the timing leaves the module, and
/// the deck builds.
#[test]
fn ink_an_effect_plays_on_is_taken_out_with_the_effect() {
    let add = InkEdit::Add {
        traces: vec![stroke(2_540_160.0)],
    };
    let mut viewed = Session::view_files(imported(), ENTRY, None);
    let asset = viewed.set_slide_ink(0, &[add]).unwrap().added[0].clone();
    let mut files = viewed.files().to_files().unwrap();
    let naming = |source: &[u8]| {
        let source = str::from_utf8(source).unwrap();
        let from = source.find("<ContentPart key=\"")? + "<ContentPart key=\"".len();
        source[from..].split('"').next().map(str::to_string)
    };
    let (module, key) = files
        .iter()
        .filter(|(path, _)| path.ends_with(".tsx"))
        .find_map(|(path, source)| Some((path.clone(), naming(source)?)))
        .unwrap();
    let source = String::from_utf8(files[&module].clone()).unwrap();
    let timing = format!(
        r#"<Slide timing={{{{ tnLst: {{ par: {{ cTn: {{ id: 1, nodeType: "tmRoot", childTnLst: {{ set: {{ cBhvr: {{ cTn: {{ dur: 1 }}, tgtEl: {{ spTgt: {{ spid: "{key}" }} }} }}, to: {{ strVal: {{ val: "visible" }} }} }} }} }} }} }} }}}}"#
    );
    assert_eq!(source.matches("<Slide ").count(), 1);
    let source = source.replace("<Slide ", &format!("{timing} "));
    files.insert(module.clone(), source.into_bytes());
    let mut viewed = Session::view_files(files, ENTRY, None);
    assert_eq!(parts(viewed.built()), vec![1, 0]);
    viewed
        .set_slide_ink(0, &[InkEdit::Remove { asset }])
        .unwrap();
    assert_eq!(parts(viewed.built()), vec![0, 0]);
    equals_full_build(&viewed);
    let files = viewed.files().to_files().unwrap();
    let left = str::from_utf8(&files[&module]).unwrap();
    assert!(!left.contains(&key) && !left.contains("timing="), "{left}");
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
        matches!(
            err.product(),
            Some(SlidesError::Ink(InkEditError::Authored(0)))
        ),
        "{err}"
    );
    assert_eq!(parts(s.built()), vec![0, 0]);
}

fn describe(error: &DocError) -> String {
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
        Some(Event::Product(product)) => match SlidesEvent::of(product).unwrap() {
            SlidesEvent::Ink { slide, result, .. } => {
                assert_eq!(slide, 1);
                assert_eq!(result.unwrap().saved, Saved::File);
            }
            other => panic!("not the answer: {other:?}"),
        },
        _ => panic!("no answer"),
    }
    match thread.wait_event(patience) {
        Some(Event::Built(snapshot)) => {
            let snapshot: typecore_session::Snapshot<String> = snapshot;
            let deck = snapshot.deck().cloned().unwrap();
            assert_eq!(content_parts(&deck.slides[1].slide), 1);
        }
        _ => panic!("no build"),
    }
}

/// A PPTX file in a scratch folder holding the test deck, viewed with its ink written in the
/// background; `done` is called after each write.
fn viewed_in_background(name: &str, done: typecore_session::Waker) -> (Session, PathBuf, Vec<u8>) {
    let dir = scratch(name);
    let file = dir.join("talk.pptx");
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    s.write_ink_in_background(done);
    (s, file, original)
}

fn add(s: &mut Session, slide: usize, y: f64) -> typeslides_session::InkSaved {
    s.set_slide_ink(
        slide,
        &[InkEdit::Add {
            traces: vec![stroke(y)],
        }],
    )
    .unwrap()
}

#[test]
fn ink_written_in_the_background_is_the_ink_written_in_turn() {
    let (mut later, file, original) =
        viewed_in_background("ink-background-same", std::sync::Arc::new(|| {}));
    let first = add(&mut later, 1, 2_540_160.0);
    let second = add(&mut later, 0, 3_810_240.0);
    let third = later
        .set_slide_ink(
            1,
            &[InkEdit::Replace {
                asset: first.added[0].clone(),
                traces: vec![stroke(5_080_320.0)],
            }],
        )
        .unwrap();
    assert_eq!(
        [first.ticket, second.ticket, third.ticket],
        [1, 2, 3],
        "the edits are numbered in the order they were made"
    );
    later.finish_ink_writes();
    assert!(later.take_ink_lost().is_none());
    assert_eq!(later.unwritten_ink(), 0);
    assert_eq!(parts(later.built()), vec![1, 1]);
    equals_full_build(&later);

    let dir = scratch("ink-background-turn");
    let turn_file = dir.join("talk.pptx");
    std::fs::write(&turn_file, &original).unwrap();
    let mut turn = Session::view_pptx(
        PackageOrigin::File(turn_file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    let a = turn
        .set_slide_ink(
            1,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap();
    turn.set_slide_ink(
        0,
        &[InkEdit::Add {
            traces: vec![stroke(3_810_240.0)],
        }],
    )
    .unwrap();
    turn.set_slide_ink(
        1,
        &[InkEdit::Replace {
            asset: a.added[0].clone(),
            traces: vec![stroke(5_080_320.0)],
        }],
    )
    .unwrap();
    assert_eq!(
        entries(&std::fs::read(&file).unwrap()),
        entries(&std::fs::read(&turn_file).unwrap()),
        "the file the writer wrote holds what the edits written one by one hold"
    );
    // Its own writes are no change from outside, whatever the thread's timing.
    let work = later.work();
    assert!(!drained_for(&mut later, Duration::from_millis(800)));
    assert!(!later.outside_change().unwrap());
    assert_eq!(later.work().evaluations, work.evaluations);
}

#[test]
fn the_edits_that_come_while_a_write_runs_are_written_as_one() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, mpsc};

    let writes = Arc::new(AtomicUsize::new(0));
    let (started, started_rx) = mpsc::channel::<()>();
    let (release, gate) = mpsc::channel::<()>();
    let gate = Arc::new(Mutex::new(gate));
    let done: typecore_session::Waker = {
        let writes = Arc::clone(&writes);
        Arc::new(move || {
            // The first write holds the thread here until the test has queued its edits.
            if writes.fetch_add(1, Ordering::SeqCst) == 0 {
                let _ = started.send(());
                let _ = gate.lock().unwrap().recv_timeout(Duration::from_secs(20));
            }
        })
    };
    let (mut s, file, original) = viewed_in_background("ink-background-batch", done);
    add(&mut s, 1, 2_540_160.0);
    started_rx
        .recv_timeout(Duration::from_secs(60))
        .expect("the first write ended");
    let mut tickets = Vec::new();
    for i in 0..3 {
        tickets.push(add(&mut s, 1, 3_810_240.0 + f64::from(i) * 254_016.0).ticket);
    }
    assert_eq!(tickets, [2, 3, 4]);
    // The first edit is in the file, the three that came after it wait.
    assert_eq!(s.unwritten_ink(), 3);
    release.send(()).unwrap();
    s.finish_ink_writes();
    assert_eq!(s.unwritten_ink(), 0);
    assert_eq!(
        writes.load(Ordering::SeqCst),
        2,
        "the first edit was written alone and the three that waited together"
    );
    assert!(s.take_ink_lost().is_none());
    let written = std::fs::read(&file).unwrap();
    let added: Vec<String> = differing(&original, &written)
        .into_iter()
        .filter(|p| p.starts_with("ppt/ink/"))
        .collect();
    assert_eq!(added.len(), 4, "{added:?}");
    assert_eq!(parts(s.built()), vec![0, 4]);
    equals_full_build(&s);
}

/// Makes the folder of `file` unwritable, so the file beside which a write is made cannot be
/// created, and puts it back when dropped.
#[cfg(unix)]
struct Unwritable(PathBuf);

#[cfg(unix)]
impl Unwritable {
    fn new(file: &Path) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = file.parent().unwrap().to_path_buf();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        Unwritable(dir)
    }
}

#[cfg(unix)]
impl Drop for Unwritable {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

#[cfg(unix)]
#[test]
fn a_write_that_fails_takes_back_every_edit_not_written() {
    let (mut s, file, original) =
        viewed_in_background("ink-background-fails", std::sync::Arc::new(|| {}));
    let unwritable = Unwritable::new(&file);
    let tickets: Vec<u64> = (0..3)
        .map(|i| add(&mut s, 1, 2_540_160.0 + f64::from(i) * 254_016.0).ticket)
        .collect();
    s.finish_ink_writes();
    let lost = s.take_ink_lost().expect("the write failed");
    assert_eq!(
        lost.from, tickets[0],
        "the first edit that is not in the file"
    );
    assert!(
        matches!(lost.reason, SessionError::Io { .. }),
        "{:?}",
        lost.reason
    );
    assert_eq!(s.unwritten_ink(), 0);
    assert_eq!(parts(s.built()), vec![0, 0], "no edit is left in the build");
    equals_full_build(&s);
    drop(unwritable);
    assert_eq!(std::fs::read(&file).unwrap(), original);

    // The writer takes edits again once the sources are rolled back.
    let again = add(&mut s, 1, 2_540_160.0);
    assert!(again.ticket > tickets[2]);
    s.finish_ink_writes();
    assert!(s.take_ink_lost().is_none());
    assert_eq!(parts(s.built()), vec![0, 1]);
    assert_eq!(
        differing(&original, &std::fs::read(&file).unwrap()).len(),
        4
    );
}

#[test]
fn ink_written_in_the_background_to_a_signed_pptx_says_once_that_the_signature_went() {
    let dir = scratch("ink-background-signed");
    let file = dir.join("talk.pptx");
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, signed::signed(&original)).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    s.write_ink_in_background(std::sync::Arc::new(|| {}));
    // Answered before the file is written, so the answer cannot say what the write found.
    assert_eq!(add(&mut s, 1, 2_540_160.0).saved, Saved::File);
    s.finish_ink_writes();
    assert!(s.take_ink_signature_dropped());
    assert!(!s.take_ink_signature_dropped());
    let zip = zip::ZipArchive::new(Cursor::new(std::fs::read(&file).unwrap())).unwrap();
    assert!(
        !zip.file_names()
            .any(|n| n.unwrap().starts_with("_xmlsignatures/")),
        "the signature parts are still in the file"
    );
    // The signature is gone: the next write has none to drop.
    add(&mut s, 1, 3_810_240.0);
    s.finish_ink_writes();
    assert!(!s.take_ink_signature_dropped());
    assert!(s.take_ink_lost().is_none());
}

#[test]
fn hiding_a_slide_waits_for_the_ink_written_in_the_background() {
    let (mut s, file, original) =
        viewed_in_background("ink-background-hide", std::sync::Arc::new(|| {}));
    let asset = add(&mut s, 1, 2_540_160.0).added[0].clone();
    s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap();
    let written = std::fs::read(&file).unwrap();
    assert!(entries(&written).contains_key(&format!("ppt/{asset}")));
    let slide = String::from_utf8_lossy(&entries(&written)[&slide_part(&written, 0)]).into_owned();
    assert!(
        slide.contains("show=\"0\""),
        "the slide is hidden in the file"
    );
    assert_ne!(written, original);
    equals_full_build(&s);
    assert_eq!(s.unwritten_ink(), 0);
}

#[test]
fn taking_the_changes_of_the_file_waits_for_the_ink_written_in_the_background() {
    let (mut s, file, original) =
        viewed_in_background("ink-background-poll", std::sync::Arc::new(|| {}));
    add(&mut s, 1, 2_540_160.0);
    // The file is imported as the ink makes it, never before.
    s.poll().unwrap();
    assert_eq!(s.unwritten_ink(), 0);
    assert_ne!(std::fs::read(&file).unwrap(), original);
    assert_eq!(parts(s.built()), vec![0, 1]);
    equals_full_build(&s);
}

/// `package` with the entry `name` of `bytes` added.
fn with_entry(package: &[u8], name: &str, bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in entries(package) {
        out.start_file(name, options).unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.start_file(
        name,
        options.compression_method(zip::CompressionMethod::Stored),
    )
    .unwrap();
    out.write_all(bytes).unwrap();
    out.finish().unwrap().into_inner()
}

/// `package` with an entry of `megabytes` of bytes that do not compress added: a file whose
/// write takes long enough that a test can tell a close that waits for it from one that does not.
fn with_ballast(package: &[u8], megabytes: usize) -> Vec<u8> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let noise: Vec<u8> = (0..megabytes << 20)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect();
    with_entry(package, "docProps/ballast.dat", &noise)
}

#[test]
fn an_ink_part_never_takes_the_name_of_a_part_the_file_gained_from_outside() {
    let dir = scratch("ink-names-outside");
    let file = dir.join("talk.pptx");
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    let first = s
        .set_slide_ink(
            1,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap();
    assert_eq!(first.added, ["ink/ink1.xml"]);
    s.set_slide_ink(
        1,
        &[InkEdit::Remove {
            asset: first.added[0].clone(),
        }],
    )
    .unwrap();
    // Another program saves the file with a part of that name no slide relates.
    std::fs::write(
        &file,
        with_entry(&original, "ppt/ink/ink1.xml", b"<inkml/>"),
    )
    .unwrap();
    // The file is imported again; the deck it holds is the one the session has.
    drained_for(&mut s, Duration::from_secs(2));
    let again = s
        .set_slide_ink(
            1,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap();
    assert_eq!(again.added, ["ink/ink2.xml"]);
}

#[test]
fn a_thread_answers_ink_at_once_and_a_dropped_thread_leaves_it_written() {
    let dir = scratch("ink-thread-pptx");
    let file = dir.join("talk.pptx");
    let original = with_ballast(&export_pptx(&deck_files(), ENTRY, None).unwrap(), 48);
    std::fs::write(&file, &original).unwrap();
    let thread = SessionThread::start(
        Opening::Pptx(file.clone(), ReadLimits::default()),
        None,
        describe,
    )
    .unwrap();
    let patience = Duration::from_secs(60);
    assert!(matches!(
        thread.wait_event(patience),
        Some(Event::Opened(Ok(_)))
    ));
    for i in 0..3_u32 {
        thread.set_slide_ink(
            1,
            vec![InkEdit::Add {
                traces: vec![stroke(2_540_160.0 + f64::from(i) * 254_016.0)],
            }],
        );
        match thread.wait_event(patience) {
            Some(Event::Product(product)) => match SlidesEvent::of(product).unwrap() {
                SlidesEvent::Ink { result, .. } => {
                    assert_eq!(result.unwrap().ticket, u64::from(i) + 1);
                }
                other => panic!("not the answer: {other:?}"),
            },
            _ => panic!("no answer"),
        }
        assert!(matches!(thread.wait_event(patience), Some(Event::Built(_))));
    }
    // Closing waits for the edits answered and not yet written.
    drop(thread);
    let written = std::fs::read(&file).unwrap();
    assert_eq!(
        differing(&original, &written)
            .iter()
            .filter(|p| p.starts_with("ppt/ink/"))
            .count(),
        3
    );
}

/// Closing waits for an edit asked and not yet answered too: the thread takes it, answers it
/// to nobody and has written it when the close returns.
#[test]
fn a_thread_dropped_with_an_edit_asked_leaves_it_written() {
    let dir = scratch("ink-thread-asked");
    let file = dir.join("talk.pptx");
    let original = with_ballast(&export_pptx(&deck_files(), ENTRY, None).unwrap(), 48);
    std::fs::write(&file, &original).unwrap();
    let thread = SessionThread::start(
        Opening::Pptx(file.clone(), ReadLimits::default()),
        None,
        describe,
    )
    .unwrap();
    assert!(matches!(
        thread.wait_event(Duration::from_secs(60)),
        Some(Event::Opened(Ok(_)))
    ));
    thread.set_slide_ink(
        1,
        vec![InkEdit::Add {
            traces: vec![stroke(2_540_160.0)],
        }],
    );
    drop(thread);
    let written = std::fs::read(&file).unwrap();
    assert_eq!(
        differing(&original, &written)
            .iter()
            .filter(|p| p.starts_with("ppt/ink/"))
            .count(),
        1,
        "the edit asked is in the file"
    );
}

#[cfg(unix)]
#[test]
fn a_thread_says_which_ink_the_file_could_not_take() {
    let dir = scratch("ink-thread-unsaved");
    let file = dir.join("talk.pptx");
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, &original).unwrap();
    let thread = SessionThread::start(
        Opening::Pptx(file.clone(), ReadLimits::default()),
        None,
        describe,
    )
    .unwrap();
    let patience = Duration::from_secs(60);
    assert!(matches!(
        thread.wait_event(patience),
        Some(Event::Opened(Ok(_)))
    ));
    let unwritable = Unwritable::new(&file);
    thread.set_slide_ink(
        1,
        vec![InkEdit::Add {
            traces: vec![stroke(2_540_160.0)],
        }],
    );
    // The answer comes before the write is known to fail; the loss follows with the build
    // without the stroke.
    let (mut answered, mut unsaved, mut last_parts) = (false, None, None);
    while unsaved.is_none() || last_parts != Some(0) {
        match thread.wait_event(patience) {
            Some(Event::Product(product)) => match SlidesEvent::of(product).unwrap() {
                SlidesEvent::Ink { result, .. } => {
                    assert_eq!(result.unwrap().ticket, 1);
                    answered = true;
                }
                SlidesEvent::InkUnsaved { from, .. } => unsaved = Some(from),
                other => panic!("an event the test does not expect: {other:?}"),
            },
            Some(Event::Built(snapshot)) => {
                let snapshot: typecore_session::Snapshot<String> = snapshot;
                last_parts = Some(content_parts(&snapshot.deck().unwrap().slides[1].slide));
            }
            _ => panic!("an event the test does not expect"),
        }
    }
    assert!(answered);
    assert_eq!(unsaved, Some(1));
    drop(unwritable);
    assert_eq!(std::fs::read(&file).unwrap(), original);
}

#[test]
fn edits_coming_faster_than_the_writer_writes_never_wait_for_it_past_the_bound() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let dir = scratch("ink-background-bound");
    let file = dir.join("talk.pptx");
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut s2 = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    // A writer held after its first write until the test lets it go, so the edits pile up.
    let open = Arc::new(AtomicBool::new(false));
    let held = Arc::clone(&open);
    s2.write_ink_in_background(Arc::new(move || {
        let end = Instant::now() + Duration::from_secs(30);
        while !held.load(Ordering::Acquire) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
    }));
    // The writer is let go when the edits stand still, which is when one waits for it.
    let edits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let releaser = {
        let (open, edits) = (Arc::clone(&open), Arc::clone(&edits));
        std::thread::spawn(move || {
            let (mut last, end) = (0, Instant::now() + Duration::from_secs(60));
            while Instant::now() < end {
                std::thread::sleep(Duration::from_millis(400));
                let now = edits.load(Ordering::Acquire);
                if now > 0 && now == last {
                    break;
                }
                last = now;
            }
            open.store(true, Ordering::Release);
        })
    };
    let mut top = 0;
    for round in 0..(3 * typeslides_session::UNWRITTEN_LIMIT) {
        let saved = add(&mut s2, 1, 2_540_160.0 + (round % 7) as f64 * 127_008.0);
        edits.fetch_add(1, Ordering::Release);
        s2.set_slide_ink(
            1,
            &[InkEdit::Remove {
                asset: saved.added[0].clone(),
            }],
        )
        .unwrap();
        edits.fetch_add(1, Ordering::Release);
        top = top.max(s2.unwritten_ink());
    }
    releaser.join().unwrap();
    assert!(
        top <= typeslides_session::UNWRITTEN_LIMIT,
        "{top} edits waited for the writer"
    );
    assert!(
        top >= typeslides_session::UNWRITTEN_LIMIT - 2,
        "the writer kept up ({top}): the bound was not tried"
    );
    s2.finish_ink_writes();
    assert_eq!(s2.unwritten_ink(), 0);
    assert!(s2.take_ink_lost().is_none());
    equals_full_build(&s2);
}

/// `package` with the entry `name` replaced by `bytes`.
fn with_replaced(package: &[u8], name: &str, bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (entry, content) in entries(package) {
        out.start_file(&entry, options).unwrap();
        out.write_all(if entry == name { bytes } else { &content })
            .unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// `package` with its first two slides' places in the slide list exchanged.
fn with_first_two_slides_swapped(package: &[u8]) -> Vec<u8> {
    let pres = String::from_utf8(entries(package)["ppt/presentation.xml"].clone()).unwrap();
    let element = |at: usize| -> (usize, usize) {
        let start = pres.match_indices("<p:sldId ").nth(at).unwrap().0;
        let end = start + pres[start..].find("/>").unwrap() + 2;
        (start, end)
    };
    let (a, b) = (element(0), element(1));
    let swapped = format!(
        "{}{}{}{}{}",
        &pres[..a.0],
        &pres[b.0..b.1],
        &pres[a.1..b.0],
        &pres[a.0..a.1],
        &pres[b.1..]
    );
    with_replaced(package, "ppt/presentation.xml", swapped.as_bytes())
}

/// Ink belongs to its slide: hiding slides and another program reordering them leave each
/// stroke on the slide it was drawn on.
#[test]
fn ink_stays_on_its_slide_when_slides_are_hidden_or_reordered() {
    let dir = scratch("ink-stays-with-slide");
    let file = dir.join("talk.pptx");
    let original = export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut s = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    add(&mut s, 1, 2_540_160.0);
    assert_eq!(parts(s.built()), vec![0, 1]);
    s.set_slides_hidden(&BTreeSet::from([0, 1]), true).unwrap();
    assert_eq!(parts(s.built()), vec![0, 1], "hiding keeps the ink");
    // Another program saves the file with its first two slides exchanged.
    let written = std::fs::read(&file).unwrap();
    std::fs::write(&file, with_first_two_slides_swapped(&written)).unwrap();
    drained_for(&mut s, Duration::from_secs(2));
    assert_eq!(
        parts(s.built()),
        vec![1, 0],
        "the ink went with its slide to the other place"
    );
}

/// A folder another session writes (the editor) takes no ink from a session that views it: the
/// edit is refused with the writer named and keeps nothing; once the writer lets go it is taken.
#[test]
fn ink_written_into_a_folder_another_session_writes_is_refused_with_the_holder_named() {
    let root = folder_of("ink-folder-locked", &imported());
    let editor = Session::open(&root, None).unwrap();
    let mut viewer = Session::view(&root, None).unwrap();
    let asked = [InkEdit::Add {
        traces: vec![stroke(2_540_160.0)],
    }];
    match viewer.set_slide_ink(0, &asked) {
        Err(SessionError::Locked { holder: Some(h) }) => {
            assert_eq!(h.pid, std::process::id());
        }
        Err(e) => panic!("refused for another reason: {e}"),
        Ok(_) => panic!("ink was written into a folder another session writes"),
    }
    assert_eq!(parts(viewer.built()), vec![0, 0], "nothing was kept");
    assert!(
        !root.join("ink").exists()
            || std::fs::read_dir(root.join("ink"))
                .unwrap()
                .next()
                .is_none(),
        "no ink file was written"
    );
    drop(editor);
    viewer.set_slide_ink(0, &asked).unwrap();
    assert_eq!(parts(viewer.built()), vec![1, 0]);
}

/// The ink part the editor's session changes is read again by the session that views the
/// folder as an outside edit of that slide alone, which the window forgets that slide's history
/// for.
#[test]
fn an_ink_part_the_editor_changes_is_read_again_as_an_outside_edit_of_its_slide() {
    let root = folder_of("ink-folder-outside", &imported());
    let mut editor = Session::open(&root, None).unwrap();
    let mut viewer = Session::view(&root, None).unwrap();
    assert_eq!(parts(viewer.built()), vec![0, 0]);
    viewer.take_changes();
    editor
        .set_slide_ink(
            1,
            &[InkEdit::Add {
                traces: vec![stroke(2_540_160.0)],
            }],
        )
        .unwrap();
    assert!(
        drained_for(&mut viewer, Duration::from_secs(5)) || parts(viewer.built()) == vec![0, 1],
        "the viewing session builds again"
    );
    assert_eq!(
        parts(viewer.built()),
        vec![0, 1],
        "the slide holds the editor's ink"
    );
    let changes = viewer.take_changes();
    let key = &DeckModel::of(viewer.built().unwrap()).deck.slides[1].key;
    assert!(
        changes.all || changes.contains(SLIDE, key),
        "the changed slide is reported: {changes:?}"
    );
    equals_full_build(&viewer);
}

/// The show's ink kept on several slides of a deck a session writes is one step of its
/// history, built once, each slide changed as keeping its ink alone changes it; one undo takes
/// the whole keep back.
#[test]
fn ink_kept_on_several_slides_is_one_step_and_each_slide_as_kept_alone() {
    let first = [InkEdit::Add {
        traces: vec![stroke(2_540_160.0)],
    }];
    let second = [InkEdit::Add {
        traces: vec![stroke(3_810_240.0), stroke(5_080_320.0)],
    }];
    let mut s = Session::from_files(imported(), ENTRY, None);
    let (steps, work) = (s.history().entries().len(), s.work());
    let added = s
        .set_ink_of_slides(&[(0, &first[..]), (1, &second[..])])
        .unwrap();
    assert_eq!(added.len(), 2, "one part per slide: {added:?}");
    assert_eq!(parts(s.built()), vec![1, 1]);
    assert_eq!(s.history().entries().len(), steps + 1, "one step");
    let after = s.work();
    assert_eq!(after.builds - work.builds, 1, "built once");
    assert_eq!(
        after.parts.parts_built - work.parts.parts_built,
        2,
        "the two slides with strokes"
    );
    equals_full_build(&s);

    // Each slide alone, kept one after the other, writes the same files.
    let mut alone = Session::from_files(imported(), ENTRY, None);
    alone.set_slide_ink(0, &first).unwrap();
    alone.set_slide_ink(1, &second).unwrap();
    let mut paths: Vec<&str> = s.files().paths().collect();
    paths.sort_unstable();
    let mut alone_paths: Vec<&str> = alone.files().paths().collect();
    alone_paths.sort_unstable();
    assert_eq!(paths, alone_paths);
    for path in paths {
        assert_eq!(
            s.files().read(path).unwrap().to_vec(),
            alone.files().read(path).unwrap().to_vec(),
            "{path}"
        );
    }

    assert!(s.undo().unwrap());
    assert_eq!(parts(s.built()), vec![0, 0], "one undo takes both back");
    equals_full_build(&s);
}

/// The changes a keep makes, asked for without making them, are the ones the keep makes: an
/// owner that makes them one step of its own history writes the same files. Asking changes
/// nothing, and a session that views its deck is refused as the keep is.
#[test]
fn the_changes_of_a_keep_are_asked_for_without_making_them() {
    let first = [InkEdit::Add {
        traces: vec![stroke(2_540_160.0)],
    }];
    let second = [InkEdit::Add {
        traces: vec![stroke(3_810_240.0)],
    }];
    let slides = [(0, &first[..]), (1, &second[..])];
    let mut s = Session::from_files(imported(), ENTRY, None);
    let (steps, work) = (s.history().entries().len(), s.work());
    let changes = s.ink_edit_changes(&slides).unwrap();
    assert!(!changes.is_empty());
    assert_eq!(parts(s.built()), vec![0, 0], "asking keeps nothing");
    assert_eq!(s.history().entries().len(), steps);
    assert_eq!(s.work(), work, "asking builds nothing");
    s.edit_changes(&changes).unwrap();
    assert_eq!(parts(s.built()), vec![1, 1]);
    equals_full_build(&s);

    let mut kept = Session::from_files(imported(), ENTRY, None);
    kept.set_ink_of_slides(&slides).unwrap();
    let mut paths: Vec<&str> = s.files().paths().collect();
    paths.sort_unstable();
    let mut kept_paths: Vec<&str> = kept.files().paths().collect();
    kept_paths.sort_unstable();
    assert_eq!(paths, kept_paths);
    for path in paths {
        assert_eq!(
            s.files().read(path).unwrap().to_vec(),
            kept.files().read(path).unwrap().to_vec(),
            "{path}"
        );
    }

    let mut viewer = Session::view_files(imported(), ENTRY, None);
    assert!(matches!(
        viewer.ink_edit_changes(&slides),
        Err(SessionError::Viewing)
    ));
}

/// A keep one slide of which cannot take changes nothing, and a session that views its deck
/// keeps ink slide by slide.
#[test]
fn ink_kept_on_several_slides_is_refused_whole() {
    let edits = [InkEdit::Add {
        traces: vec![stroke(2_540_160.0)],
    }];
    let mut s = Session::from_files(imported(), ENTRY, None);
    let steps = s.history().entries().len();
    let refused = s.set_ink_of_slides(&[(0, &edits[..]), (9, &edits[..])]);
    assert!(
        matches!(&refused, Err(e) if matches!(e.product(), Some(SlidesError::Ink(InkEditError::NoSlide(9))))),
        "{refused:?}"
    );
    assert_eq!(parts(s.built()), vec![0, 0], "nothing kept");
    assert_eq!(s.history().entries().len(), steps);

    let mut viewer = Session::view_files(imported(), ENTRY, None);
    assert!(matches!(
        viewer.set_ink_of_slides(&[(0, &edits[..])]),
        Err(SessionError::Viewing)
    ));
}

/// A slide named twice in one keep takes both lists of edits in the order given, as keeping the
/// two lists together on the slide does.
#[test]
fn a_slide_named_twice_takes_both_lists_of_edits() {
    let first = [InkEdit::Add {
        traces: vec![stroke(2_540_160.0)],
    }];
    let second = [InkEdit::Add {
        traces: vec![stroke(3_810_240.0)],
    }];
    let mut twice = Session::from_files(imported(), ENTRY, None);
    twice
        .set_ink_of_slides(&[(0, &first[..]), (0, &second[..])])
        .unwrap();
    let mut together = Session::from_files(imported(), ENTRY, None);
    let both: Vec<InkEdit> = first.iter().chain(&second).cloned().collect();
    together.set_ink_of_slides(&[(0, &both[..])]).unwrap();
    let mut paths: Vec<&str> = twice.files().paths().collect();
    paths.sort_unstable();
    for path in paths {
        assert_eq!(
            twice.files().read(path).unwrap().to_vec(),
            together.files().read(path).unwrap().to_vec(),
            "{path}"
        );
    }
    assert_eq!(twice.history().entries().len(), 1);
    equals_full_build(&twice);
}
