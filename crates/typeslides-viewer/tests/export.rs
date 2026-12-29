//! The PDF export through a real thread and real files, driven the way the user drives it: the
//! dialog's fields and buttons, the question when the file exists, the bar after it, with the
//! frames written as screenshots. The frames that need a state only a running thread reaches
//! are in the crate (`src/export/tests.rs`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use typecore_app::AppCore;
use typecore_app::export::ExportCause;
use typecore_app::export::ExportStage;
use typecore_app::export::LocationRequest;
use typecore_session::DRAIN_INTERVAL;
use typecore_session::Session;
use typeslides_session::SlidesSession;
use typeslides_viewer::PdfExportError;
use typeslides_viewer::Viewer;

use crate::support;

use typecore_look::fit as pseudo;

use support::export::{RecordingHost, shot, viewer_over, window, window_in_fonts};
use support::{assert_dialog_layout, common, deck_in, scratch};

fn deck_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck")
}

/// A copy of the canvas's test deck in a folder of its own.
fn deck_copy(name: &str) -> PathBuf {
    deck_in(&scratch(name), "deck")
}

/// The deck in `root`, watched, showing Korean.
fn folder_viewer(root: &Path) -> Viewer {
    let mut v = Viewer::new(Session::view(root, Some(common::app_fonts())).unwrap());
    v.set_language(typecore_l10n::Language::Korean);
    v
}

fn viewer_with(host: &Arc<RecordingHost>) -> Viewer {
    let mut v = viewer_over(&deck_folder(), common::app_fonts());
    v.set_export_host(host.clone());
    v
}

/// How many pages a PDF document holds: its page objects, `/Type /Page` and not `/Pages`.
fn pages(pdf: &[u8]) -> usize {
    let needle = b"/Type /Page";
    pdf.windows(needle.len() + 1)
        .filter(|w| &w[..needle.len()] == needle && w[needle.len()] != b's')
        .count()
}

/// Steps the window until the export is no longer running, at most a minute.
fn settle(w: &mut Harness<'_, Viewer>) {
    let start = Instant::now();
    while matches!(w.state().pdf_export_stage(), ExportStage::Running { .. }) {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "the export never ended"
        );
        std::thread::sleep(Duration::from_millis(5));
        w.step();
    }
    w.run();
}

/// The files in `folder`, by name.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The dialog's file name field.
fn name_field<'a>(w: &'a Harness<'_, Viewer>) -> egui_kittest::Node<'a> {
    w.get_by_role_and_label(Role::TextInput, "파일 이름")
}

/// The dialog's field of the folder the file is saved in, while it is `folder`.
fn location<'a>(w: &'a Harness<'_, Viewer>, folder: &Path) -> egui_kittest::Node<'a> {
    let name = format!("위치: {}", folder_name(folder));
    w.get_all_by_role(Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some(name.as_str()))
        .unwrap_or_else(|| panic!("the dialog has no field 「{name}」"))
}

fn folder_name(folder: &Path) -> String {
    folder.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn the_dialog_exports_the_shown_slides_to_a_file_named_in_the_bar_by_name_alone() {
    let out = scratch("export-saves");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    let expected = v.export_pdf(false).unwrap().pdf;
    v.begin_pdf_export();
    assert_eq!(v.pdf_export_stage(), ExportStage::Dialog);
    let mut w = window(v);
    w.run();
    assert_eq!(name_field(&w).value().as_deref(), Some("deck.pdf"));
    location(&w, &out);
    w.get_by_label("숨긴 슬라이드 포함 (슬라이드 1개)");
    assert!(
        w.get_by_label("숨긴 슬라이드 포함 (슬라이드 1개)")
            .accesskit_node()
            .description()
            .is_some_and(|d| d.contains("슬라이드 2장을 한 쪽에 한 장씩 내보냅니다."))
    );
    shot(&mut w, "pdf-dialog");

    w.get_by_label("내보내기").click();
    w.step();
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Running { done: 0, total: 2 },
        "the click starts the export and the window goes on"
    );
    settle(&mut w);
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Saved {
            file: "deck.pdf".to_string(),
            folder: folder_name(&out),
            left_out: Vec::new()
        }
    );
    let saved = fs::read(out.join("deck.pdf")).unwrap();
    assert_eq!(
        saved, expected,
        "the window's PDF is the viewer's export of the deck"
    );
    assert_eq!(pages(&saved), 2, "the hidden slide is left out");
    assert_eq!(
        names(&out),
        ["deck.pdf"],
        "no half-written file is left beside it"
    );
    let bar = format!(
        "「deck.pdf」 파일을 {} 폴더에 저장했습니다.",
        folder_name(&out)
    );
    w.get_by_label(&bar);
    assert!(
        !bar.contains(out.to_str().unwrap()),
        "the bar names the folder, not its path"
    );
    shot(&mut w, "pdf-saved-by-export");
}

#[test]
fn the_hidden_slides_are_exported_when_the_dialog_asks_for_them() {
    let out = scratch("export-hidden");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    let expected = v.export_pdf(true).unwrap().pdf;
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    w.get_by_label("숨긴 슬라이드 포함 (슬라이드 1개)").click();
    w.run();
    assert!(
        w.get_by_label("숨긴 슬라이드 포함 (슬라이드 1개)")
            .accesskit_node()
            .description()
            .is_some_and(|d| d.contains("슬라이드 3장을 한 쪽에 한 장씩 내보냅니다."))
    );
    w.get_by_label("내보내기").click();
    w.step();
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Running { done: 0, total: 3 }
    );
    settle(&mut w);
    let saved = fs::read(out.join("deck.pdf")).unwrap();
    assert_eq!(pages(&saved), 3);
    assert_eq!(saved, expected);
}

#[test]
fn cancelling_the_dialog_leaves_nothing_and_a_name_that_cannot_name_a_file_cannot_be_exported() {
    let out = scratch("export-cancel");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    w.get_by_label("취소").click();
    w.run();
    assert_eq!(w.state().pdf_export_stage(), ExportStage::Idle);
    assert!(names(&out).is_empty());

    w.state_mut().begin_pdf_export();
    w.run();
    assert_eq!(name_field(&w).value().as_deref(), Some("deck.pdf"));
    name_field(&w).focus();
    w.run();
    for bad in ["a/b", "..", "   ", ".pdf"] {
        name_field(&w).set_text_value_accesskit(bad);
        w.run();
        assert!(
            w.get_by_label("내보내기").accesskit_node().is_disabled(),
            "{bad:?} names no file"
        );
    }
    name_field(&w).set_text_value_accesskit("report");
    w.run();
    assert!(
        !w.get_by_label("내보내기").accesskit_node().is_disabled(),
        "a name without .pdf gets it"
    );
    w.get_by_label("내보내기").click();
    w.step();
    settle(&mut w);
    assert_eq!(names(&out), ["report.pdf"]);
}

#[test]
fn the_save_dialog_sets_the_name_and_the_folder_and_the_next_dialog_starts_there() {
    let out = scratch("export-where");
    let elsewhere = scratch("export-elsewhere");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    location(&w, &out).click();
    w.run();
    // The save dialog is asked of the app, which shows it after the frame; a second press
    // while it is shown asks for nothing more.
    let request = w.state_mut().take_location_request();
    assert_eq!(
        request,
        Some(LocationRequest {
            title: "PDF로 내보내기".to_string(),
            folder: Some(out.clone()),
            file_name: "deck.pdf".to_string(),
        }),
        "the save dialog opens on the dialog's folder with its name, titled in the UI language"
    );
    location(&w, &out).click();
    w.run();
    assert_eq!(w.state_mut().take_location_request(), None);
    assert_eq!(name_field(&w).value().as_deref(), Some("deck.pdf"));

    w.state_mut()
        .answer_location(Some(elsewhere.join("renamed.pdf")));
    w.run();
    assert_eq!(name_field(&w).value().as_deref(), Some("renamed.pdf"));
    location(&w, &elsewhere);
    w.get_by_label("내보내기").click();
    w.step();
    settle(&mut w);
    assert_eq!(names(&elsewhere), ["renamed.pdf"]);
    assert!(names(&out).is_empty());

    w.state_mut().begin_pdf_export();
    w.run();
    location(&w, &elsewhere);
    assert_eq!(name_field(&w).value().as_deref(), Some("deck.pdf"));
}

/// A cancelled save dialog leaves the form as it was, and 「위치」 asks for the dialog again.
#[test]
fn a_cancelled_save_dialog_leaves_the_form_and_can_be_asked_for_again() {
    let out = scratch("export-where-cancel");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    location(&w, &out).click();
    w.run();
    assert!(w.state_mut().take_location_request().is_some());
    w.state_mut().answer_location(None);
    w.run();
    assert_eq!(name_field(&w).value().as_deref(), Some("deck.pdf"));
    location(&w, &out);
    location(&w, &out).click();
    w.run();
    assert!(w.state_mut().take_location_request().is_some());
}

#[test]
fn a_file_of_that_name_is_asked_about_and_replaced_only_when_the_user_says_so() {
    let out = scratch("export-overwrite");
    fs::write(out.join("deck.pdf"), b"the old file").unwrap();
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    let expected = v.export_pdf(false).unwrap().pdf;
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    w.get_by_label("내보내기").click();
    w.step();
    assert_eq!(w.state().pdf_export_stage(), ExportStage::Overwrite);
    w.run();
    w.get_by_role_and_label(Role::Dialog, "같은 이름의 파일이 있습니다");
    w.get_by_label(&format!(
        "「deck.pdf」 파일이 {} 폴더에 이미 있습니다. 바꾸시겠습니까?",
        folder_name(&out)
    ));
    w.get_by_label(
        "바꾸면 이전 파일은 되돌릴 수 없습니다. 이전 파일을 두려면 취소하고 파일 이름을 바꿉니다.",
    );
    shot(&mut w, "pdf-overwrite");

    w.get_by_label("취소").click();
    w.run();
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Dialog,
        "the dialog is back to change the name or the place"
    );
    assert_eq!(fs::read(out.join("deck.pdf")).unwrap(), b"the old file");

    w.get_by_label("내보내기").click();
    w.step();
    assert_eq!(w.state().pdf_export_stage(), ExportStage::Overwrite);
    w.run();
    assert_dialog_layout(
        w.get_by_role_and_label(Role::Label, "같은 이름의 파일이 있습니다")
            .rect(),
        w.get_by_label_contains("바꾸시겠습니까?").rect(),
        &[w.get_by_label("바꾸기").rect()],
    );
    w.get_by_label("바꾸기").click();
    w.step();
    settle(&mut w);
    assert_eq!(fs::read(out.join("deck.pdf")).unwrap(), expected);
    assert_eq!(names(&out), ["deck.pdf"]);
}

#[test]
fn a_failed_export_says_why_leaves_no_file_and_the_retry_runs_it_again_with_the_same_settings() {
    let parent = scratch("export-fails");
    let out = parent.join("not-yet");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    w.get_by_label("숨긴 슬라이드 포함 (슬라이드 1개)").click();
    w.run();
    w.get_by_label("내보내기").click();
    w.step();
    settle(&mut w);
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Failed(ExportCause::FolderMissing)
    );
    w.get_by_label("PDF를 만들지 못했습니다. 폴더를 찾을 수 없습니다.");
    shot(&mut w, "pdf-failed-by-export");
    assert!(names(&parent).is_empty(), "no file and no part file");

    fs::create_dir(&out).unwrap();
    w.get_by_label("다시 시도").click();
    w.step();
    settle(&mut w);
    assert!(matches!(
        w.state().pdf_export_stage(),
        ExportStage::Saved { .. }
    ));
    assert_eq!(
        pages(&fs::read(out.join("deck.pdf")).unwrap()),
        3,
        "the retry keeps the settings: the hidden slide is in"
    );
}

#[cfg(unix)]
#[test]
fn a_folder_that_refuses_the_file_is_said_and_leaves_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let out = scratch("export-denied");
    fs::set_permissions(&out, fs::Permissions::from_mode(0o555)).unwrap();
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    w.get_by_label("내보내기").click();
    w.step();
    settle(&mut w);
    let stage = w.state().pdf_export_stage();
    let listing = names(&out);
    fs::set_permissions(&out, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(stage, ExportStage::Failed(ExportCause::WriteDenied));
    assert!(listing.is_empty(), "{listing:?}");
}

/// What one edit the writer makes redraws in the normal view, with an export running when it
/// arrives or not: (slides drawn, pictures rasterised). With an export, the PDF it saves is
/// the deck it started with and the viewer shows the edited deck.
fn work_of_one_edit(name: &str, exporting: bool) -> (u64, u64) {
    let root = deck_copy(name);
    let out = scratch(&format!("{name}-out"));
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = folder_viewer(&root);
    v.set_export_host(host);
    let before = v.export_pdf(false).unwrap().pdf;
    let start = Instant::now();
    let mut w = window(v);
    let ctx = w.ctx.clone();
    w.state_mut().logic_at(&ctx, start);
    support::settle(&mut w, |v| v);
    let drawn = w.state().canvas().cache().work();

    if exporting {
        w.state_mut().begin_pdf_export();
        w.run();
        w.get_by_label("내보내기").click();
        w.step();
        let started = w.state().pdf_export_stage();
        assert!(
            matches!(started, ExportStage::Running { total: 2, .. }),
            "{started:?}"
        );
    }
    let file = root.join("slides/words.tsx");
    let source = fs::read_to_string(&file).unwrap();
    fs::write(&file, source.replace("Costs held.", "Costs fell.")).unwrap();
    let waited = Instant::now();
    while w.state().session().unwrap().watch_pending() == Some(0) {
        assert!(
            waited.elapsed() < Duration::from_secs(5),
            "the watch reported nothing"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    w.state_mut().logic_at(&ctx, start + DRAIN_INTERVAL);
    w.run();
    settle(&mut w);
    support::settle(&mut w, |v| v);
    let after = w.state().canvas().cache().work();
    if exporting {
        let saved = fs::read(out.join("deck.pdf")).unwrap();
        assert_eq!(saved, before, "the export kept the deck it started with");
        let now = w.state().export_pdf(false).unwrap().pdf;
        assert_ne!(now, before, "the viewer shows the edited deck");
    }
    (after.drawn - drawn.drawn, after.rastered - drawn.rastered)
}

#[test]
fn an_edit_that_arrives_during_an_export_redraws_its_slide_and_its_thumbnail_as_without_one() {
    let alone = work_of_one_edit("export-edit-alone", false);
    let during = work_of_one_edit("export-edit-during", true);
    assert_eq!(
        alone,
        (1, 2),
        "the slide is drawn once, shown and as its thumbnail"
    );
    assert_eq!(
        during, alone,
        "an export running costs the edit nothing more"
    );
}

#[test]
fn a_snapshot_is_one_deck_whatever_the_viewer_does_next_and_a_stopped_export_ends_at_its_slide() {
    let root = deck_copy("export-snapshot");
    let mut v = folder_viewer(&root);
    let snapshot = v.pdf_snapshot(false).unwrap();
    assert_eq!(snapshot.page_count(), 2);
    let before = snapshot.export().unwrap().pdf;
    assert_eq!(before, v.export_pdf(false).unwrap().pdf);

    let file = root.join("slides/words.tsx");
    let source = fs::read_to_string(&file).unwrap();
    fs::write(&file, source.replace("Costs held.", "Costs fell.")).unwrap();
    let waited = Instant::now();
    while v.session().unwrap().watch_pending() == Some(0) {
        assert!(
            waited.elapsed() < Duration::from_secs(5),
            "the watch reported nothing"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let ctx = egui::Context::default();
    v.logic_at(&ctx, Instant::now() + DRAIN_INTERVAL);
    assert_ne!(v.export_pdf(false).unwrap().pdf, before);
    assert_eq!(
        snapshot.export().unwrap().pdf,
        before,
        "the copy did not move"
    );

    let mut steps = Vec::new();
    let stopped = snapshot.export_with(&mut |drawn| {
        steps.push(drawn);
        false
    });
    assert!(
        matches!(stopped, Err(PdfExportError::Cancelled)),
        "{stopped:?}"
    );
    assert_eq!(steps, [1], "it stopped at the first slide");
}

#[test]
fn another_presentation_opened_during_an_export_takes_the_dialog_and_the_bar_with_it() {
    let out = scratch("export-open");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    w.get_by_label("내보내기").click();
    w.step();
    let files = typeslides_doc::read_folder(&deck_folder()).unwrap();
    w.state_mut().open(Session::view_files(
        files,
        typeslides_doc::ENTRY,
        Some(common::app_fonts()),
    ));
    // The deck opened draws its slides ahead on the cache's threads, and the frames repaint
    // until each picture lands.
    w.run_steps(16);
    assert_eq!(w.state().pdf_export_stage(), ExportStage::Idle);
    std::thread::sleep(Duration::from_millis(500));
    w.run_steps(16);
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Idle,
        "no bar from the other deck"
    );
    assert!(w.query_by_label_contains("저장했습니다").is_none());
}

#[test]
fn a_deck_opened_stops_asking_for_frames_once_its_pictures_drawn_ahead_land() {
    let host = RecordingHost::new("deck", None);
    let mut w = window(viewer_with(&host));
    w.run();
    let files = typeslides_doc::read_folder(&deck_folder()).unwrap();
    w.state_mut().open(Session::view_files(
        files,
        typeslides_doc::ENTRY,
        Some(common::app_fonts()),
    ));
    // Each picture that lands asks for one frame; the deck has a bounded number of them, so the
    // frames stop within a bounded number of rounds.
    let start = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(100));
        if w.try_run().is_ok() {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the opened deck kept asking for frames"
        );
    }
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        w.try_run().is_ok(),
        "frames asked for again with nothing new drawn"
    );
}

#[test]
fn many_exports_in_a_row_hold_one_stage_and_one_file() {
    let out = scratch("export-repeat");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    let expected = v.export_pdf(false).unwrap().pdf;
    let mut w = {
        v.begin_pdf_export();
        window(v)
    };
    for round in 0..6 {
        w.run();
        w.get_by_label("내보내기").click();
        w.step();
        if round > 0 {
            assert_eq!(w.state().pdf_export_stage(), ExportStage::Overwrite);
            w.run();
            w.get_by_label("바꾸기").click();
            w.step();
        }
        settle(&mut w);
        assert!(
            matches!(w.state().pdf_export_stage(), ExportStage::Saved { .. }),
            "round {round}"
        );
        assert_eq!(names(&out), ["deck.pdf"], "round {round}");
        w.state_mut().begin_pdf_export();
    }
    assert_eq!(fs::read(out.join("deck.pdf")).unwrap(), expected);
}

#[test]
fn the_sorter_has_the_same_dialog_and_bar() {
    let out = scratch("export-sorter");
    let host = RecordingHost::new("deck", Some(&out));
    let mut v = viewer_with(&host);
    v.set_view(typeslides_viewer::View::Sorter);
    v.begin_pdf_export();
    let mut w = window(v);
    w.run();
    w.get_by_label("내보내기").click();
    w.step();
    settle(&mut w);
    w.get_by_label("Finder에서 보기").click();
    w.run();
    assert_eq!(*host.revealed.lock().unwrap(), vec![out.join("deck.pdf")]);
}

/// The dialog, the question and the bars of the export fit their windows in the pseudo
/// language and in both real ones.
#[test]
fn the_dialog_the_question_and_the_bars_fit_in_every_language() {
    let out = scratch("export-fits");
    fs::write(out.join("deck.pdf"), b"old").unwrap();
    pseudo::every_language(|language| {
        let size: [f32; 2] = [1280.0, 800.0];
        {
            let screen =
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(size[0], size[1]));
            let host = RecordingHost::new("deck", Some(&out));
            let mut v = viewer_with(&host);
            v.set_language(language);
            v.begin_pdf_export();
            let mut w = window_in_fonts(v, size, pseudo::ui_fonts());
            w.run();
            pseudo::assert_fits(
                w.output(),
                screen,
                &format!("dialog, {language:?}, {size:?}"),
            );
            w.key_press(egui::Key::Enter);
            w.run();
            assert_eq!(w.state().pdf_export_stage(), ExportStage::Overwrite);
            pseudo::assert_fits(
                w.output(),
                screen,
                &format!("question, {language:?}, {size:?}"),
            );
        }
    });
}
