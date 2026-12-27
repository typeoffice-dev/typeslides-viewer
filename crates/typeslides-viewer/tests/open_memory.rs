//! What the web page opens from memory, through the functions it calls with what the browser
//! read: a file's bytes ([`Viewer::open_bytes`]) and a folder's files ([`Viewer::open_files`]).
//! A PPTX file opens read-only as the desktop opens one; what cannot be opened keeps the
//! presentation shown and gets the desktop's error bar, whose button asks the page for the
//! picker it names; 「열기」 from anywhere else asks for either.

use std::sync::Arc;

use crate::common;
use crate::drawn;

use drawn::texts;
use egui::Context;
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::OpenRequest;
use typecore_app::hosts::BarCommand;
use typecore_app::hosts::HostsCore;
use typecore_app::keys::{APP_OPEN_OTHER_FILE, APP_OPEN_OTHER_FOLDER};
use typecore_app::refusal::OpenAgain;
use typecore_app::refusal::OpenRefusal;
use typecore_app::refusal::RefusalCore;
use typecore_commands::CoreCommand;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_l10n::Key;
use typecore_l10n::{Language, Localizer};
use typecore_look::widgets::{BarOutcome, MessageKind};
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_session::Session;
use typeslides_doc::ENTRY;
use typeslides_doc::{DeckModel, export_pptx, read_folder};
use typeslides_session::SlidesError;
use typeslides_session::SlidesSession;
use typeslides_session::{FOLDER, PPTX};
use typeslides_viewer::PptxExportError;
use typeslides_viewer::SLIDES_TEXTS;
use typeslides_viewer::SlidesRefusal;
use typeslides_viewer::View;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::keys;
use typeslides_viewer::resources;

fn app() -> Arc<AppFonts> {
    common::app_fonts()
}

/// The canvas's test deck: three slides.
fn deck() -> Files {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck");
    read_folder(&folder).unwrap()
}

/// The test deck exported as a PPTX package.
fn pptx() -> Vec<u8> {
    export_pptx(&deck(), ENTRY, Some(&app())).unwrap()
}

/// The slide count of the presentation `v` shows.
fn slides(v: &Viewer) -> Option<usize> {
    Some(DeckModel::of(v.session()?.built()?).deck.slides.len())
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
        matches!(
            refusal.product::<SlidesRefusal>(),
            Some(SlidesRefusal::UnreadablePptx { .. })
        ),
        "{refusal:?}"
    );
    let bar = v.bar().expect("the error bar");
    assert_eq!(bar.kind, MessageKind::Error);
    assert_eq!(bar.message, refusal.message(&SLIDES_TEXTS));
    assert!(bar.closable);
    assert_eq!(bar_button(&v), Some(APP_OPEN_OTHER_FILE));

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
        Some(&OpenRefusal::from(SlidesRefusal::NotAPresentation {
            name: "notes.txt".into()
        }))
    );
    assert_eq!(bar_button(&v), Some(APP_OPEN_OTHER_FILE));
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
        Some(&OpenRefusal::from(SlidesRefusal::NotAPresentationFolder {
            name: "사진".into()
        }))
    );
    assert_eq!(bar_button(&v), Some(APP_OPEN_OTHER_FOLDER));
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
    assert!(v.run(&ctx, Command::Core(CoreCommand::Open)));
    assert_eq!(v.take_open(), Some(OpenRequest::Any));
    assert_eq!(v.take_open(), None, "asked once");
}

/// The status line `v` shows after a frame, in Korean.
fn status_line(v: &mut Viewer) -> Vec<String> {
    let ctx = Context::default();
    v.set_language(Language::Korean);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| v.show(ui));
    output.textures_delta.clear();
    texts(&output)
}

/// While a presentation chosen is read, the slide area says it is being opened and the status
/// line how many megabytes were read; once every byte was read, that the PPTX is being
/// imported; opening it takes both away, and so does a refusal.
#[test]
fn a_presentation_being_read_is_told_until_it_opens() {
    let mut v = Viewer::default();
    v.read_progress("2026 사업계획.pptx", PPTX, 12_400_000, 31_000_000);
    let shown = status_line(&mut v);
    let korean = Localizer::new(Language::Korean, &resources());
    let has = |texts: &[String], text: &str| texts.iter().any(|t| t.contains(text));
    assert!(has(&shown, "파일을 읽는 중 · 12.4/31.0 MB"), "{shown:?}");
    assert!(
        has(&shown, &korean.text(keys::VIEWER_OPENING_TITLE).to_string()),
        "{shown:?}"
    );
    assert!(
        has(&shown, "「2026 사업계획.pptx」 파일을 읽는 중입니다."),
        "{shown:?}"
    );

    v.read_all();
    let shown = status_line(&mut v);
    assert!(has(&shown, "PPTX를 가져오는 중"), "{shown:?}");

    assert!(v.open_bytes("2026 사업계획.pptx", pptx(), Some(app())));
    assert_eq!(v.being_read(), None);
    let shown = status_line(&mut v);
    assert!(!has(&shown, "PPTX를 가져오는 중"), "{shown:?}");

    v.read_progress("사진", FOLDER, 0, 10);
    assert!(!v.open_files("사진", Files::new(), Some(app())));
    assert_eq!(v.being_read(), None, "a refusal ends the reading");
}

/// A show asked for while the presentation is read or its slides are made waits for it, which the
/// slide area says, and starts once it is open, from the slide its command starts on; commands that
/// need slides for anything else stay off.
#[test]
fn a_show_asked_for_while_the_slides_are_made_starts_once_they_are() {
    const NAME: &str = "분기 보고.pptx";
    let ctx = Context::default();
    let korean = Localizer::new(Language::Korean, &resources());
    let waits = korean.text(keys::VIEWER_MAKING_THEN_SHOW).to_string();
    for (asked, view) in [
        (ViewerCommand::FromStart, View::Show),
        (ViewerCommand::FromCurrent, View::Show),
        (ViewerCommand::Presenter, View::Presenter),
    ] {
        let mut v = Viewer::default();
        let asked = Command::Product(asked);
        assert!(!v.enabled(asked), "{asked:?}: nothing is being opened");
        v.read_progress(NAME, PPTX, 1_000_000, 2_000_000);
        assert!(!status_line(&mut v).contains(&waits), "{asked:?}");
        assert!(!v.enabled(Command::Product(ViewerCommand::NextSlide)));
        assert!(v.run(&ctx, asked), "{asked:?}");
        assert_eq!(v.view(), View::Normal, "{asked:?}: it waits");
        v.read_all();
        assert!(status_line(&mut v).contains(&waits), "{asked:?}");
        assert_eq!(v.view(), View::Normal, "{asked:?}: it waits");

        assert!(v.open_bytes(NAME, pptx(), Some(app())));
        status_line(&mut v);
        assert_eq!(v.view(), view, "{asked:?}");
        assert_eq!(v.showing(), Some(0), "{asked:?}");
        v.end_show();
        status_line(&mut v);
        assert_eq!(v.view(), View::Normal, "{asked:?}: it starts once");
    }
}

/// The show that waits goes with the presentation it was asked for: another one chosen meanwhile,
/// or a refusal, drops it.
#[test]
fn a_show_that_waits_is_dropped_with_its_presentation() {
    let ctx = Context::default();
    let asked = Command::Product(ViewerCommand::FromStart);
    let mut v = Viewer::default();
    v.read_progress("one.pptx", PPTX, 0, 10);
    assert!(v.run(&ctx, asked));
    v.read_progress("two.pptx", PPTX, 0, 10);
    status_line(&mut v);
    assert!(v.open_bytes("two.pptx", pptx(), Some(app())));
    status_line(&mut v);
    assert_eq!(v.view(), View::Normal, "another one was chosen");

    let mut v = Viewer::default();
    v.read_progress("broken.pptx", PPTX, 0, 10);
    assert!(v.run(&ctx, asked));
    assert!(!v.open_bytes("broken.pptx", b"not a package".to_vec(), Some(app())));
    status_line(&mut v);
    assert!(v.open_bytes("two.pptx", pptx(), Some(app())));
    status_line(&mut v);
    assert_eq!(v.view(), View::Normal, "the first one was refused");
}

/// A host takes the whole screen while a show waits and drops it when the person leaves that
/// screen: the presentation then opens in the normal view.
#[test]
fn a_show_that_waits_is_told_and_dropped_by_its_host() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    v.read_progress("one.pptx", PPTX, 0, 10);
    assert!(!v.show_awaits_slides());
    assert!(v.run(&ctx, Command::Product(ViewerCommand::FromStart)));
    status_line(&mut v);
    assert!(v.show_awaits_slides());
    v.drop_waiting_show();
    assert!(!v.show_awaits_slides());
    assert!(v.open_bytes("one.pptx", pptx(), Some(app())));
    status_line(&mut v);
    assert_eq!(v.view(), View::Normal);
}

/// While a presentation shown makes room for another being read, a show plays the one shown.
#[test]
fn a_show_plays_the_presentation_shown_while_another_is_read() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    assert!(v.open_bytes("one.pptx", pptx(), Some(app())));
    v.read_progress("two.pptx", PPTX, 0, 10);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::FromStart)));
    assert_eq!(v.view(), View::Show);
}

/// A PDF exported from a presentation opened from memory is named after the file or folder it
/// was read from, as the desktop names it: the PPTX file's name without its extension, or the
/// folder's name, then `.pdf`.
#[test]
fn a_pdf_is_named_after_the_presentation_it_is_exported_from() {
    let mut v = Viewer::default();
    assert_eq!(v.pdf_name(), None);
    assert!(v.open_bytes("2026 사업계획.pptx", pptx(), Some(app())));
    assert_eq!(v.pdf_name().as_deref(), Some("2026 사업계획.pdf"));
    assert!(v.open_files("분기 보고", deck(), Some(app())));
    assert_eq!(v.pdf_name().as_deref(), Some("분기 보고.pdf"));
    assert!(!v.open_bytes("notes.txt", Vec::new(), Some(app())));
    assert_eq!(
        v.pdf_name().as_deref(),
        Some("분기 보고.pdf"),
        "a refusal keeps the one shown"
    );
}

/// The slides of `package` the show skips.
fn hidden_in(package: &[u8]) -> Vec<usize> {
    let session = Session::view_pptx(
        PackageOrigin::Memory(package.to_vec().into()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    let deck = &DeckModel::of(session.built().unwrap()).deck;
    (0..deck.slides.len())
        .filter(|i| deck.slides[*i].slide.show == Some(false))
        .collect()
}

/// A PPTX package the page opened from memory has no file to write a change into, so 「PPTX로
/// 내보내기」 writes the changes it holds into the package it was opened from and keeps the
/// bytes for the page to download, under the presentation's name.
#[test]
fn a_presentation_opened_from_memory_is_exported_as_a_pptx_with_the_changes_it_holds() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    assert!(v.open_bytes("분기 보고.pptx", pptx(), Some(app())));
    assert!(v.holds_package());
    assert!(v.enabled(Command::Product(ViewerCommand::ExportPptx)));
    assert!(!v.package_changed());
    v.go_to(1);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    assert!(v.package_changed());
    assert!(v.run(&ctx, Command::Product(ViewerCommand::ExportPptx)));
    let exported = v
        .take_pptx()
        .expect("the export is kept for the page")
        .expect("the package is written");
    assert!(exported.warnings.is_empty(), "{:?}", exported.warnings);
    // The deck hides its third slide already; the second is hidden in the package exported.
    assert_eq!(hidden_in(&exported.bytes), vec![1, 2]);
    assert_eq!(v.pptx_name(), "분기 보고.pptx");
    assert!(v.take_pptx().is_none(), "the page takes it once");
    assert!(!v.package_changed(), "exported");
}

/// A folder, or a package the session follows as a file, writes each change where it lives: the
/// command is there only for a presentation opened from memory.
#[test]
fn a_presentation_that_is_not_a_package_from_memory_has_nothing_to_export() {
    let mut v = Viewer::default();
    assert!(!v.enabled(Command::Product(ViewerCommand::ExportPptx)));
    assert!(v.open_files("분기 보고", deck(), Some(app())));
    assert!(!v.holds_package());
    assert!(!v.enabled(Command::Product(ViewerCommand::ExportPptx)));
    assert!(matches!(
        v.export_pptx(),
        Err(PptxExportError::Session(e)) if matches!(e.product(), Some(SlidesError::NoPackage))
    ));
}

/// A name the page was given can hold a path; the file saved is named for the presentation alone.
#[test]
fn the_exported_file_is_named_for_the_presentation_whatever_its_name_holds() {
    let v = Viewer::default();
    assert_eq!(v.pptx_name(), "deck.pptx");
    for (name, saved) in [
        ("분기 보고.pptx", "분기 보고.pptx"),
        ("a\\..\\b:c?.pptx", "a_.._b_c_.pptx"),
        ("....pptx", "deck.pptx"),
        ("sub/dir/분기.pptx", "분기.pptx"),
    ] {
        let mut v = Viewer::default();
        assert!(v.open_bytes(name, pptx(), Some(app())), "{name}");
        assert_eq!(v.pptx_name(), saved, "{name}");
    }
}
