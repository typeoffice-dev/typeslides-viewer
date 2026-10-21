//! What the web page opens from memory, through the functions it calls with what the browser
//! read: a file's bytes ([`Viewer::open_bytes`]) and a folder's files ([`Viewer::open_files`]).
//! A PPTX file opens read-only as the desktop opens one; what cannot be opened keeps the
//! presentation shown and gets the desktop's error bar, whose button asks the page for the
//! picker it names; 「열기」 from anywhere else asks for either.

use std::sync::Arc;

#[path = "../../slideglance-canvas/tests/common/mod.rs"]
mod common;

use egui::Context;
use slideglance_doc::{ENTRY, Files};
use slideglance_font::AppFonts;
use slideglance_l10n::Key;
use slideglance_look::widgets::{BarOutcome, MessageKind};
use slideglance_viewer::commands::Command;
use slideglance_viewer::{BarCommand, OpenAgain, OpenRefusal, OpenRequest, Viewer, keys};

fn app() -> Arc<AppFonts> {
    common::app_fonts()
}

/// The canvas's test deck: three slides.
fn deck() -> Files {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    slideglance_doc::read_folder(&folder).unwrap()
}

/// The test deck exported as a PPTX package.
fn pptx() -> Vec<u8> {
    slideglance_doc::export_pptx(&deck(), ENTRY, Some(&app())).unwrap()
}

/// The slide count of the presentation `v` shows.
fn slides(v: &Viewer) -> Option<usize> {
    Some(v.session()?.built()?.deck.slides.len())
}

/// The button text of the bar `v` shows.
fn bar_button(v: &Viewer) -> Option<Key> {
    Some(v.bar()?.actions.first()?.text)
}

/// The bytes of a PPTX file the browser read open it read-only, its extension written in
/// either case, with no bar and nothing in the status line.
#[test]
fn a_pptx_file_the_browser_read_opens_read_only() {
    for name in ["분기 보고.pptx", "QUARTER.PPTX"] {
        let mut v = Viewer::default();
        assert!(v.open_bytes(name, pptx(), Some(app())), "{name}");
        assert!(v.session().is_some_and(|s| s.is_viewing()));
        assert_eq!(slides(&v), Some(3));
        assert_eq!(v.open_refusal(), None);
        assert_eq!(v.bar(), None);
        assert_eq!(v.message(), None);
    }
}

/// A package the import refuses keeps the presentation shown and gets the desktop's 「열 수
/// 없는 PPTX」 bar, with the sentence of its kind of failure and 「다른 파일 열기…」; the button
/// asks the page for the file picker, and the bar closes.
#[test]
fn a_pptx_the_import_refuses_gets_the_desktops_bar_and_its_button_asks_for_the_file_picker() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    v.answer_open();
    assert!(v.open_bytes("분기 보고.pptx", pptx(), Some(app())));
    assert!(!v.open_bytes("broken.pptx", b"not a package".to_vec(), Some(app())));
    assert_eq!(slides(&v), Some(3), "the presentation shown stays");
    let refusal = v.open_refusal().expect("the package is refused").clone();
    assert!(
        matches!(refusal, OpenRefusal::UnreadablePptx { .. }),
        "{refusal:?}"
    );
    let bar = v.bar().expect("the error bar");
    assert_eq!(bar.kind, MessageKind::Error);
    assert_eq!(bar.message, refusal.message());
    assert!(bar.closable);
    assert_eq!(bar_button(&v), Some(keys::VIEWER_OPEN_OTHER_FILE));

    v.bar_pressed(&ctx, BarOutcome::Action(BarCommand::OpenAgain));
    assert_eq!(v.take_open(), Some(OpenRequest::Again(OpenAgain::File)));
    assert_eq!(v.open_refusal(), None);
    assert_eq!(v.bar(), None);
}

/// A file that is no PPTX file is answered with 「열 수 없는 파일」 by its name, whose button
/// asks for the file picker too.
#[test]
fn a_file_that_is_no_pptx_is_refused_by_its_name() {
    let mut v = Viewer::default();
    assert!(!v.open_bytes("notes.txt", b"hello".to_vec(), Some(app())));
    assert!(v.session().is_none());
    assert_eq!(
        v.open_refusal(),
        Some(&OpenRefusal::NotAPresentation {
            name: "notes.txt".into()
        })
    );
    assert_eq!(bar_button(&v), Some(keys::VIEWER_OPEN_OTHER_FILE));
}

/// A folder's files open as a view session when they hold the deck module; a folder without
/// it is answered with 「프레젠테이션이 아닌 폴더」, whose button asks for the folder picker.
#[test]
fn a_folder_opens_only_with_its_deck_module() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    v.answer_open();
    let mut without = deck();
    without.remove(ENTRY);
    assert!(!v.open_files("사진", without, Some(app())));
    assert_eq!(
        v.open_refusal(),
        Some(&OpenRefusal::NotAPresentationFolder {
            name: "사진".into()
        })
    );
    assert_eq!(bar_button(&v), Some(keys::VIEWER_OPEN_OTHER_FOLDER));
    v.bar_pressed(&ctx, BarOutcome::Action(BarCommand::OpenAgain));
    assert_eq!(v.take_open(), Some(OpenRequest::Again(OpenAgain::Folder)));

    assert!(v.open_files("분기 보고", deck(), Some(app())));
    assert_eq!(slides(&v), Some(3));
    assert_eq!(v.open_refusal(), None);
}

/// A presentation that opens closes the bar of the refusal before it.
#[test]
fn opening_a_presentation_closes_the_refusals_bar() {
    let mut v = Viewer::default();
    assert!(!v.open_bytes("notes.txt", Vec::new(), Some(app())));
    assert!(v.bar().is_some());
    assert!(v.open_bytes("분기 보고.pptx", pptx(), Some(app())));
    assert_eq!(v.bar(), None);
}

/// 「열기」 from the bars, the keyboard or the menu bar asks for a folder or a file alike.
#[test]
fn open_from_the_command_table_asks_for_either() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    v.answer_open();
    assert!(v.run(&ctx, Command::Open));
    assert_eq!(v.take_open(), Some(OpenRequest::Any));
    assert_eq!(v.take_open(), None, "asked once");
}
