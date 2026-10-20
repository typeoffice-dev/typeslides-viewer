//! The export's frames and state changes that need a state the viewer reaches only while a
//! thread runs: a running export is built here with an answer the test sends, so each frame
//! is drawn and read at the moment it is meant for. The flows through a real thread and real
//! files are in `tests/export.rs`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use egui::Context;

use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_l10n::Language;

use slideglance_pdf::PdfError;

use super::{ExportCause, ExportStage, Failed, Finished, Form, Run, SlideFault, Stage, cause_text};
use crate::{PdfExportError, Viewer};

#[path = "../../../slideglance-canvas/tests/common/mod.rs"]
mod common;
#[path = "../../tests/support/export.rs"]
mod support;

use support::{RecordingHost, shot, viewer_over, window};

type Answers = Sender<Result<usize, ExportCause>>;

fn deck() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck")
}

fn viewer() -> Viewer {
    viewer_over(&deck(), common::app_fonts())
}

fn form() -> Form {
    Form {
        name: "분기 보고.pdf".to_string(),
        folder: Some(PathBuf::from("/tmp/문서")),
        hidden: false,
        replace: false,
    }
}

/// Puts a running export in `v` whose answer the test sends: the job has reported `done` steps
/// when this returns, and sets the returned flag when it sees a cancel.
fn running(v: &mut Viewer, done: usize, total: usize) -> (Answers, Arc<AtomicBool>) {
    let cancelled = Arc::new(AtomicBool::new(false));
    let (send, answer) = mpsc::channel::<Result<usize, ExportCause>>();
    let (reported, saw) = mpsc::channel::<()>();
    let seen = Arc::clone(&cancelled);
    let job = v
        .export
        .jobs
        .start(&Context::default(), "test-export", total, move |control| {
            control.report(done);
            reported.send(()).unwrap();
            loop {
                match answer.recv_timeout(Duration::from_millis(2)) {
                    Ok(end) => return end,
                    Err(RecvTimeoutError::Timeout) if control.cancelled() => {
                        seen.store(true, Ordering::Relaxed);
                        return Err(ExportCause::Interrupted);
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => panic!("the test dropped the answer"),
                }
            }
        })
        .unwrap();
    saw.recv_timeout(Duration::from_secs(2)).unwrap();
    v.export.stage = Stage::Running(Run {
        form: form(),
        total,
        job,
    });
    (send, cancelled)
}

/// Whether the job saw its cancel, waiting up to two seconds for its thread to look.
fn stopped(flag: &AtomicBool) -> bool {
    let until = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < until {
        if flag.load(Ordering::Relaxed) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

fn host() -> Arc<RecordingHost> {
    RecordingHost::new("분기 보고", Some(Path::new("/tmp/문서")))
}

#[test]
fn a_running_export_shows_its_progress_in_the_status_line_and_waits_for_its_answer() {
    let mut v = viewer();
    let (_answers, _cancel) = running(&mut v, 1, 2);
    let mut w = window(v);
    w.run();
    w.get_by_label("PDF로 내보내는 중 · 1/2");
    shot(&mut w, "pdf-running");
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Running { done: 1, total: 2 },
        "no answer yet: still running after the frames"
    );
    assert!(!w.state().pdf_export_available(), "one export at a time");
    assert!(
        w.get_by_label("PDF로 내보내기")
            .accesskit_node()
            .is_disabled(),
        "the toolbar button is dimmed while one runs"
    );
}

#[test]
fn an_answer_ends_the_run_in_the_bar_that_says_what_it_made() {
    let mut v = viewer();
    let (answers, _cancel) = running(&mut v, 2, 2);
    answers.send(Ok(0)).unwrap();
    let mut w = window(v);
    w.run();
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Saved {
            file: "분기 보고.pdf".to_string(),
            folder: "문서".to_string(),
            pages_left_out: 0
        }
    );
    w.get_by_label("「분기 보고.pdf」 파일을 문서 폴더에 저장했습니다.");
    w.get_by_label("Finder에서 보기");
    w.get_by_label("열기");
    shot(&mut w, "pdf-saved");
    assert_eq!(
        w.state().export.last_folder,
        Some(PathBuf::from("/tmp/문서")),
        "the next dialog starts where this one saved"
    );
}

#[test]
fn pages_that_left_content_out_are_said_in_a_warning_bar() {
    let mut v = viewer();
    let (answers, _cancel) = running(&mut v, 2, 2);
    answers.send(Ok(2)).unwrap();
    let mut w = window(v);
    w.run();
    w.get_by_label(
        "「분기 보고.pdf」 파일을 문서 폴더에 저장했습니다. 2쪽에서 일부 내용을 뺐습니다.",
    );
    shot(&mut w, "pdf-saved-partly");
}

#[test]
fn a_failed_answer_names_the_cause_and_offers_the_same_export_again() {
    let mut v = viewer();
    let (answers, _cancel) = running(&mut v, 1, 2);
    answers
        .send(Err(ExportCause::Slide {
            number: 3,
            fault: SlideFault::Picture,
        }))
        .unwrap();
    let mut w = window(v);
    w.run();
    w.get_by_label("PDF를 만들지 못했습니다. 슬라이드 3의 그림을 읽을 수 없습니다.");
    w.get_by_label("다시 시도");
    shot(&mut w, "pdf-failed");
    let Stage::Failed(failed) = &w.state().export.stage else {
        panic!("not failed");
    };
    assert_eq!(failed.form, form(), "the settings are kept for the retry");
}

#[test]
fn a_thread_that_ends_without_an_answer_is_a_failure_not_a_hang() {
    let mut v = viewer();
    let (answers, _cancel) = running(&mut v, 0, 2);
    drop(answers);
    let mut w = window(v);
    w.run();
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Failed(ExportCause::Interrupted)
    );
}

#[test]
fn dropping_a_running_export_stops_it_at_its_next_slide() {
    let mut v = viewer();
    let (_answers, cancel) = running(&mut v, 0, 2);
    assert!(!cancel.load(Ordering::Relaxed));
    v.reset_export();
    assert!(
        stopped(&cancel),
        "the other presentation's export is stopped"
    );
    assert_eq!(v.pdf_export_stage(), ExportStage::Idle);

    let (_answers, cancel) = running(&mut v, 0, 2);
    let files = slideglance_doc::read_folder(&deck()).unwrap();
    v.open(slideglance_session::Session::view_files(
        files,
        slideglance_doc::ENTRY,
        Some(common::app_fonts()),
    ));
    assert!(stopped(&cancel), "opening another presentation stops it");
    assert_eq!(v.pdf_export_stage(), ExportStage::Idle);
}

#[test]
fn the_buttons_of_the_saved_bar_ask_the_system_and_a_refusal_is_said_in_the_status_line() {
    let host = host();
    let mut v = viewer();
    v.set_export_host(host.clone());
    let path = PathBuf::from("/tmp/문서/분기 보고.pdf");
    v.export.stage = Stage::Saved(Finished {
        path: path.clone(),
        file: "분기 보고.pdf".to_string(),
        folder: "문서".to_string(),
        pages_left_out: 0,
    });
    let mut w = window(v);
    w.run();
    w.get_by_label("Finder에서 보기").click();
    w.run();
    w.get_by_label("열기").click();
    w.run();
    assert_eq!(*host.revealed.lock().unwrap(), vec![path.clone()]);
    assert_eq!(*host.opened.lock().unwrap(), vec![path.clone()]);
    assert!(
        w.query_by_label("「분기 보고.pdf」 파일을 열 수 없습니다.")
            .is_none(),
        "both calls worked"
    );

    let refusing = Arc::new(RecordingHost {
        fail_system_calls: true,
        ..Arc::try_unwrap(RecordingHost::new("분기 보고", None)).unwrap_or_else(|_| unreachable!())
    });
    let mut v = viewer();
    v.set_export_host(refusing);
    v.export.stage = Stage::Saved(Finished {
        path,
        file: "분기 보고.pdf".to_string(),
        folder: "문서".to_string(),
        pages_left_out: 0,
    });
    let mut w = window(v);
    w.run();
    w.get_by_label("Finder에서 보기").click();
    w.run();
    w.get_by_label("「분기 보고.pdf」 파일을 열 수 없습니다.");
    w.get_by_label("닫기").click();
    w.run();
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Idle,
        "the bar closes"
    );
}

#[test]
fn every_cause_reads_as_a_sentence_in_every_language_and_never_as_a_key_or_an_error_text() {
    let causes = [
        ExportCause::NoSlides,
        ExportCause::NotBuilt,
        ExportCause::Fonts,
        ExportCause::Document,
        ExportCause::WriteDenied,
        ExportCause::FolderMissing,
        ExportCause::DiskFull,
        ExportCause::WriteFailed,
        ExportCause::Appeared,
        ExportCause::Unstarted,
        ExportCause::Interrupted,
    ]
    .into_iter()
    .chain(
        [
            SlideFault::Content,
            SlideFault::Picture,
            SlideFault::Effect,
            SlideFault::Link,
            SlideFault::Face,
        ]
        .into_iter()
        .map(|fault| ExportCause::Slide { number: 7, fault }),
    );
    let mut v = viewer();
    for cause in causes {
        let mut seen = Vec::new();
        for language in [Language::Korean, Language::English] {
            v.set_language(language);
            let text = cause_text(v.localizer(), &cause).to_string();
            assert!(
                !text.contains("viewer-export"),
                "{cause:?} in {language:?}: {text}"
            );
            assert!(!text.contains('{'), "{cause:?} in {language:?}: {text}");
            assert!(text.ends_with('.'), "{cause:?} in {language:?}: {text}");
            if matches!(cause, ExportCause::Slide { .. }) {
                assert!(text.contains('7'), "{cause:?} in {language:?}: {text}");
            }
            seen.push(text);
        }
        assert_ne!(seen[0], seen[1], "{cause:?} has a text in each language");
    }
}

#[test]
fn a_failed_export_over_a_deck_that_never_built_says_so_instead_of_starting() {
    let mut v = Viewer::default();
    v.set_export_host(host());
    v.begin_pdf_export();
    assert_eq!(
        v.pdf_export_stage(),
        ExportStage::Idle,
        "no slide, no dialog"
    );
    let mut v = viewer();
    v.set_export_host(host());
    v.export.stage = Stage::Failed(Failed {
        form: form(),
        cause: ExportCause::NotBuilt,
    });
    v.begin_pdf_export();
    assert_eq!(
        v.pdf_export_stage(),
        ExportStage::Dialog,
        "a new dialog replaces the bar"
    );
}

#[test]
fn a_page_that_cannot_be_written_is_named_by_its_slide_in_the_deck_not_by_its_page() {
    let root =
        std::env::temp_dir().join(format!("slideglance-export-numbers-{}", std::process::id()));
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    for (path, bytes) in slideglance_doc::read_folder(&deck()).unwrap() {
        let file = root.join(&path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    // The hidden slide first, so that the second page is the deck's third slide.
    let source = std::fs::read_to_string(root.join("deck.tsx")).unwrap();
    let moved = source.replace(
        "    <Words />\n    <Columns />\n    <Aside />\n",
        "    <Aside />\n    <Words />\n    <Columns />\n",
    );
    assert_ne!(
        source, moved,
        "the deck's slide order is what this test moves"
    );
    std::fs::write(root.join("deck.tsx"), moved).unwrap();
    let v =
        Viewer::new(slideglance_session::Session::view(&root, Some(common::app_fonts())).unwrap());
    let snapshot = v.pdf_snapshot(false).unwrap();
    assert_eq!(snapshot.page_count(), 2);
    let link = PdfExportError::Pdf(PdfError::UnsafeLink {
        page: 2,
        url: "javascript:run()".to_string(),
    });
    assert_eq!(
        snapshot.cause_of(&link),
        ExportCause::Slide {
            number: 3,
            fault: SlideFault::Link
        }
    );
    let past_the_end = PdfExportError::Pdf(PdfError::UnsafeLink {
        page: 9,
        url: String::new(),
    });
    assert_eq!(snapshot.cause_of(&past_the_end), ExportCause::Document);
    let all = v.pdf_snapshot(true).unwrap();
    assert_eq!(
        all.cause_of(&link),
        ExportCause::Slide {
            number: 2,
            fault: SlideFault::Link
        },
        "with the hidden slide exported, page 2 is slide 2"
    );
    std::fs::remove_dir_all(&root).unwrap();
}
