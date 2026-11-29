//! A PPTX package a session views from memory, written on request with the changes the session
//! holds in memory only: a slide's ink and the slides hidden from the show. The package written
//! is the one a file following the same changes holds, whatever order they were made and undone
//! in, and it is written as a file is: the signature a change breaks is dropped and said so.

mod common;
#[path = "common/signed.rs"]
mod signed;

use slideglance_session::SlidesSession;
use slideglance_session::SlidesSnapshotOf;
use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use common::deck_files;
use slideglance_doc::{DeckModel, ENTRY, InkEdit};
use slideglance_model::schema::p;
use slideglance_pptx::{encrypt, is_encrypted, unlock};
use slideglance_session::SlidesError;
use typecore_doc::Built;
use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_session::{Session, Snapshot};

fn package() -> Vec<u8> {
    slideglance_doc::export_pptx(&deck_files(), ENTRY, None).unwrap()
}

/// Bytes that differ from one call to the next, standing in for the platform's randomness.
fn counter() -> impl FnMut(&mut [u8]) {
    let mut n = 0u8;
    move |bytes: &mut [u8]| {
        for b in bytes {
            n = n.wrapping_add(7);
            *b = n;
        }
    }
}

fn viewed_protected(bytes: &[u8], password: &str) -> Session {
    Session::view_pptx_unlocked(
        PackageOrigin::Memory(bytes.to_vec().into()),
        &ReadLimits::default(),
        &Unlocking::password(password),
        None,
        None,
    )
    .unwrap()
}

/// The package a protected `file` holds, opened.
fn opened_with(file: &[u8], password: &str) -> Session {
    let zip = unlock(file, &Unlocking::password(password)).unwrap().zip;
    viewed(&zip)
}

fn viewed(bytes: &[u8]) -> Session {
    Session::view_pptx(
        PackageOrigin::Memory(bytes.to_vec().into()),
        &ReadLimits::default(),
        None,
    )
    .unwrap()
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

fn add(s: &mut Session, slide: usize, y: f64) -> String {
    s.set_slide_ink(
        slide,
        &[InkEdit::Add {
            traces: vec![stroke(y)],
        }],
    )
    .unwrap()
    .added[0]
        .clone()
}

fn replace(s: &mut Session, slide: usize, asset: &str, y: f64) {
    s.set_slide_ink(
        slide,
        &[InkEdit::Replace {
            asset: asset.to_string(),
            traces: vec![stroke(y), stroke(y + 1_270_080.0)],
        }],
    )
    .unwrap();
}

fn remove(s: &mut Session, slide: usize, asset: &str) {
    s.set_slide_ink(
        slide,
        &[InkEdit::Remove {
            asset: asset.to_string(),
        }],
    )
    .unwrap();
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

fn parts(built: Option<&Built>) -> Vec<usize> {
    DeckModel::of(built.unwrap())
        .deck
        .slides
        .iter()
        .map(|s| content_parts(&s.slide))
        .collect()
}

fn hidden(built: Option<&Built>) -> Vec<usize> {
    let deck = &DeckModel::of(built.unwrap()).deck;
    (0..deck.slides.len())
        .filter(|i| deck.slides[*i].slide.show == Some(false))
        .collect()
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

fn with_entry(package: &[u8], name: &str, bytes: &[u8]) -> Vec<u8> {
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

/// What the session following `file` and the one over its bytes in memory both do.
type Sequence = fn(&mut Session);

/// Runs `sequence` on a session following a file and on one over the same bytes in memory,
/// exports the second, and says whether both packages read as the same deck.
fn memory_equals_file(name: &str, sequence: Sequence) -> (Session, Session) {
    let original = package();
    let file = scratch(name).join("talk.pptx");
    std::fs::write(&file, &original).unwrap();
    let mut followed = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    sequence(&mut followed);
    let mut memory = viewed(&original);
    sequence(&mut memory);
    let exported = memory.export_package(&mut counter()).unwrap();
    assert!(exported.warnings.is_empty(), "{:?}", exported.warnings);
    let reopened = viewed(&exported.bytes);
    let written = viewed(&std::fs::read(&file).unwrap());
    assert!(
        reopened.built() == written.built(),
        "the exported package reads as another deck than the file the same changes wrote"
    );
    assert_eq!(parts(reopened.built()), parts(memory.built()));
    (memory, reopened)
}

#[test]
fn a_package_exported_holds_the_ink_drawn_in_memory_as_a_file_does() {
    let (memory, reopened) = memory_equals_file("export-ink", |s| {
        add(s, 1, 2_540_160.0);
        add(s, 1, 3_810_240.0);
        add(s, 0, 2_540_160.0);
    });
    assert_eq!(parts(memory.built()), vec![1, 2]);
    assert_eq!(parts(reopened.built()), vec![1, 2]);
}

#[test]
fn ink_changed_undone_and_drawn_again_exports_as_the_file_it_would_have_written() {
    let (_, reopened) = memory_equals_file("export-ink-history", |s| {
        let first = add(s, 1, 2_540_160.0);
        let second = add(s, 1, 3_810_240.0);
        replace(s, 1, &first, 5_080_320.0);
        replace(s, 1, &first, 6_350_400.0);
        // The part drawn and taken out was never in the package; the one added after it takes
        // its name again.
        remove(s, 1, &second);
        add(s, 1, 7_620_480.0);
        add(s, 0, 2_540_160.0);
    });
    assert_eq!(parts(reopened.built()), vec![1, 2]);
}

#[test]
fn ink_of_the_package_taken_out_and_drawn_again_exports_as_the_file_it_would_have_written() {
    let original = {
        let mut first = viewed(&package());
        add(&mut first, 1, 2_540_160.0);
        first.export_package(&mut counter()).unwrap().bytes
    };
    let file = scratch("export-ink-readd").join("talk.pptx");
    std::fs::write(&file, &original).unwrap();
    let sequence = |s: &mut Session| {
        // The package's own part taken out, then a new stroke that takes its name.
        remove(s, 1, "ink/ink1.xml");
        add(s, 1, 3_810_240.0);
        remove(s, 1, "ink/ink1.xml");
    };
    let mut followed = Session::view_pptx(
        PackageOrigin::File(file.clone()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(parts(followed.built()), vec![0, 1]);
    sequence(&mut followed);
    let mut memory = viewed(&original);
    sequence(&mut memory);
    let exported = memory.export_package(&mut counter()).unwrap();
    assert!(viewed(&exported.bytes).built() == viewed(&std::fs::read(&file).unwrap()).built());
    assert_eq!(parts(viewed(&exported.bytes).built()), vec![0, 0]);
}

#[test]
fn slides_hidden_in_memory_are_hidden_in_the_package_exported() {
    let (memory, reopened) = memory_equals_file("export-hidden", |s| {
        s.set_slides_hidden(&BTreeSet::from([1]), true).unwrap();
        s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap();
        s.set_slides_hidden(&BTreeSet::from([0]), false).unwrap();
    });
    assert_eq!(hidden(memory.built()), vec![1]);
    assert_eq!(hidden(reopened.built()), vec![1]);
}

/// The package an export would write against the one the last export wrote: an ink edit undone
/// and a slide hidden and shown again are no change, whatever order they were made in.
#[test]
fn a_change_taken_back_is_no_change() {
    let mut s = viewed(&package());
    assert!(!s.package_changed());
    let first = add(&mut s, 1, 2_540_160.0);
    assert!(s.package_changed());
    let second = add(&mut s, 1, 3_810_240.0);
    remove(&mut s, 1, &second);
    assert!(s.package_changed(), "one stroke is still drawn");
    remove(&mut s, 1, &first);
    assert!(!s.package_changed(), "every stroke was undone");

    s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap();
    assert!(s.package_changed());
    s.set_slides_hidden(&BTreeSet::from([0]), false).unwrap();
    assert!(!s.package_changed(), "the slide is shown again");

    // A slide the package hides: showing it is the change, hiding it again takes it back.
    let mut hiding = viewed(&package());
    hiding
        .set_slides_hidden(&BTreeSet::from([1]), true)
        .unwrap();
    let mut s = viewed(&hiding.export_package(&mut counter()).unwrap().bytes);
    assert_eq!(hidden(s.built()), vec![1]);
    assert!(!s.package_changed());
    s.set_slides_hidden(&BTreeSet::from([1]), false).unwrap();
    assert!(s.package_changed());
    s.set_slides_hidden(&BTreeSet::from([1]), true).unwrap();
    assert!(!s.package_changed());
}

/// What the last export wrote is the baseline: a change that takes back one the export wrote is
/// a change.
#[test]
fn an_export_is_the_baseline_of_what_changed() {
    let mut s = viewed(&package());
    let asset = add(&mut s, 1, 2_540_160.0);
    s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap();
    s.export_package(&mut counter()).unwrap();
    assert!(!s.package_changed());
    remove(&mut s, 1, &asset);
    assert!(s.package_changed(), "the exported stroke was taken out");
    s.set_slides_hidden(&BTreeSet::from([0]), false).unwrap();
    assert!(s.package_changed());
    let exported = s.export_package(&mut counter()).unwrap().bytes;
    assert!(!s.package_changed());
    assert_eq!(parts(viewed(&exported).built()), vec![0, 0]);
    assert_eq!(
        hidden(viewed(&exported).built()),
        hidden(viewed(&package()).built())
    );
}

#[test]
fn an_export_changes_nothing_but_the_slides_the_changes_reach() {
    let original = package();
    let mut s = viewed(&original);
    assert!(!s.package_changed());
    assert_eq!(s.export_package(&mut counter()).unwrap().bytes, original);
    add(&mut s, 1, 2_540_160.0);
    assert!(s.package_changed());
    let exported = s.export_package(&mut counter()).unwrap().bytes;
    assert!(!s.package_changed());
    let (before, after) = (entries(&original), entries(&exported));
    let changed: BTreeSet<&String> = before
        .keys()
        .chain(after.keys())
        .filter(|k| before.get(*k) != after.get(*k))
        .collect();
    assert_eq!(changed.len(), 4, "{changed:?}");
    assert!(changed.iter().any(|n| n.as_str() == "ppt/ink/ink1.xml"));
    // A second export is the same package, and a change after it is a change again.
    assert_eq!(s.export_package(&mut counter()).unwrap().bytes, exported);
    add(&mut s, 1, 3_810_240.0);
    assert!(s.package_changed());
}

#[test]
fn an_export_of_a_signed_package_drops_the_signature_and_says_so() {
    let mut s = viewed(&signed::signed(&package()));
    assert!(
        s.export_package(&mut counter())
            .unwrap()
            .warnings
            .is_empty()
    );
    add(&mut s, 1, 2_540_160.0);
    let exported = s.export_package(&mut counter()).unwrap();
    assert!(!exported.warnings.is_empty());
    let zip = zip::ZipArchive::new(Cursor::new(exported.bytes)).unwrap();
    assert!(
        !zip.file_names()
            .any(|n| n.unwrap().starts_with("_xmlsignatures/")),
        "the signature parts are still in the package"
    );
}

#[test]
fn an_ink_part_never_takes_the_name_of_a_part_the_package_holds_that_no_slide_relates() {
    let package = with_entry(&package(), "ppt/ink/ink1.xml", b"<inkml/>");
    let mut s = viewed(&package);
    assert_eq!(add(&mut s, 1, 2_540_160.0), "ink/ink2.xml");
    let exported = s.export_package(&mut counter()).unwrap();
    assert!(entries(&exported.bytes).contains_key("ppt/ink/ink2.xml"));
    assert_eq!(parts(viewed(&exported.bytes).built()), vec![0, 1]);
}

#[test]
fn a_session_that_read_no_package_from_memory_has_none_to_export() {
    let dir = scratch("export-none");
    let file = dir.join("talk.pptx");
    std::fs::write(&file, package()).unwrap();
    let mut followed =
        Session::view_pptx(PackageOrigin::File(file), &ReadLimits::default(), None).unwrap();
    assert!(matches!(
        followed.export_package(&mut counter()),
        Err(e) if matches!(e.product(), Some(SlidesError::NoPackage))
    ));
    assert!(!followed.package_changed());
    let mut folder = Session::view_files(deck_files(), ENTRY, None);
    assert!(matches!(
        folder.export_package(&mut counter()),
        Err(e) if matches!(e.product(), Some(SlidesError::NoPackage))
    ));
}

#[test]
fn a_protected_package_is_exported_protected_with_the_ink_drawn_in_it() {
    let protected = encrypt(&package(), "pw", &mut counter()).unwrap();
    let mut s = viewed_protected(&protected, "pw");
    assert_eq!(parts(s.built()), vec![0, 0]);
    // Nothing changed: the package comes back as it was opened.
    assert_eq!(s.export_package(&mut counter()).unwrap().bytes, protected);
    add(&mut s, 1, 2_540_160.0);
    add(&mut s, 0, 3_810_240.0);
    let exported = s.export_package(&mut counter()).unwrap();
    assert!(exported.warnings.is_empty(), "{:?}", exported.warnings);
    assert!(is_encrypted(&exported.bytes));
    assert_ne!(exported.bytes, protected);
    assert!(
        unlock(&exported.bytes, &Unlocking::password("another")).is_err(),
        "the package opens with a password it was not protected with"
    );
    let reopened = opened_with(&exported.bytes, "pw");
    assert_eq!(parts(reopened.built()), vec![1, 1]);
    // It holds what the same ink makes of the package that was not protected.
    let mut plain = viewed(&package());
    add(&mut plain, 1, 2_540_160.0);
    add(&mut plain, 0, 3_810_240.0);
    let exported_plain = plain.export_package(&mut counter()).unwrap();
    assert!(reopened.built() == viewed(&exported_plain.bytes).built());
    // The session opens it again with the password it was given.
    let again = viewed_protected(&exported.bytes, "pw");
    assert_eq!(parts(again.built()), vec![1, 1]);
}

#[test]
fn a_protected_package_takes_no_ink_part_name_it_holds_and_exports_its_hidden_slides() {
    let protected = encrypt(
        &with_entry(&package(), "ppt/ink/ink1.xml", b"<inkml/>"),
        "pw",
        &mut counter(),
    )
    .unwrap();
    let mut s = viewed_protected(&protected, "pw");
    assert_eq!(add(&mut s, 1, 2_540_160.0), "ink/ink2.xml");
    s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap();
    let exported = s.export_package(&mut counter()).unwrap();
    let reopened = opened_with(&exported.bytes, "pw");
    assert_eq!(parts(reopened.built()), vec![0, 1]);
    assert_eq!(hidden(reopened.built()), vec![0]);
}

/// The package with its ZIP's end record lost: reading it needs repair.
fn without_end_record(package: &[u8]) -> Vec<u8> {
    let eocd = package
        .windows(4)
        .rposition(|w| w == [b'P', b'K', 5, 6])
        .unwrap();
    package[..eocd].to_vec()
}

#[test]
fn a_damaged_package_opened_repaired_is_exported_repaired_with_the_ink_drawn_in_it() {
    let damaged = without_end_record(&package());
    assert!(
        Session::view_pptx(
            PackageOrigin::Memory(damaged.clone().into()),
            &ReadLimits::default(),
            None
        )
        .is_err(),
        "the package needs repair"
    );
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    let mut s = Session::view_pptx_unlocked(
        PackageOrigin::Memory(damaged.clone().into()),
        &ReadLimits::default(),
        &repair,
        None,
        None,
    )
    .unwrap();
    // Nothing drawn: the repaired package comes out, which reads without repair.
    let repaired = s.export_package(&mut counter()).unwrap();
    assert_ne!(repaired.bytes, damaged);
    assert_eq!(parts(viewed(&repaired.bytes).built()), vec![0, 0]);
    add(&mut s, 1, 2_540_160.0);
    let exported = s.export_package(&mut counter()).unwrap();
    let reopened = viewed(&exported.bytes);
    assert_eq!(parts(reopened.built()), vec![0, 1]);
}

/// `bytes` with one character of the keyed hash its descriptor holds changed, the package left as
/// it was: the right password opens it only when its integrity check is waived.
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

/// A package opened though its integrity check failed is not sealed again: that would give
/// what could not be verified a keyed hash that verifies.
#[test]
fn a_protected_package_opened_though_its_integrity_failed_is_never_sealed_again() {
    let failing = failing_its_check(&encrypt(&package(), "pw", &mut counter()).unwrap());
    assert!(
        Session::view_pptx_unlocked(
            PackageOrigin::Memory(failing.clone().into()),
            &ReadLimits::default(),
            &Unlocking::password("pw"),
            None,
            None
        )
        .is_err(),
        "the check fails"
    );
    let waived = Unlocking {
        password: Some("pw".into()),
        open_unverified: true,
        ..Unlocking::default()
    };
    let mut s = Session::view_pptx_unlocked(
        PackageOrigin::Memory(failing.clone().into()),
        &ReadLimits::default(),
        &waived,
        None,
        None,
    )
    .unwrap();
    // Nothing changed: it comes back as it was opened, and still fails its check.
    assert_eq!(s.export_package(&mut counter()).unwrap().bytes, failing);
    add(&mut s, 1, 2_540_160.0);
    assert!(matches!(
        s.export_package(&mut counter()),
        Err(e) if matches!(e.product(), Some(SlidesError::Unverified))
    ));
    assert!(s.package_changed(), "the change still waits");
}

/// A snapshot says whether the session holds a package from memory and whether a change waits
/// to be written into it.
#[test]
fn a_snapshot_says_whether_a_change_waits_for_the_package() {
    let mut s = viewed(&package());
    let package = |snapshot: &Snapshot<String>| {
        let slides = snapshot.slides().unwrap().expect("a presentation's part");
        (slides.holds_package, slides.package_changed)
    };
    let first = Snapshot::<String>::take(&mut s, |e| e.to_string());
    assert_eq!(package(&first), (true, false));
    s.set_slides_hidden(&BTreeSet::from([0]), true).unwrap();
    let hidden = Snapshot::<String>::take(&mut s, |e| e.to_string());
    assert_eq!(package(&hidden), (true, true));
    let mut folder = common::session();
    let none = Snapshot::<String>::take(&mut folder, |e| e.to_string());
    assert_eq!(package(&none), (false, false));
}
