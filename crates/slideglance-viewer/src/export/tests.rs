//! The export's frames and state changes that need a state the viewer reaches only while a
//! thread runs: a running export is built here with an answer the test sends, so each frame
//! is drawn and read at the moment it is meant for. The flows through a real thread and real
//! files are in `tests/export.rs`.

use crate::opening::OpeningCore;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::sleep;
use std::time::Duration;
use typecore_session::Session;

use egui::Context;
use slideglance_session::SlidesSession;

use egui_kittest::kittest::{NodeT, Queryable};
use typecore_l10n::Language;

use slideglance_pdf::{PdfError, Undrawn, UndrawnKind};

use super::{
    ExportCause, ExportStage, Failed, Finished, Form, LeftOut, LeftOutKind, Run, SlideFault, Stage,
    cause_text, create_new, create_part, left_out, write_whole,
};
use crate::AppCore;
use crate::commands::Command;
use crate::dispatch::DispatchCore;
use crate::hosts::HostsCore;
use crate::hosts::{ExportDialog, ViewerDialog};
use crate::{PdfExportError, Viewer};
use typecore_app::jobs::waker;
use typecore_commands::CoreCommand;

#[path = "../../../slideglance-canvas/tests/common/mod.rs"]
mod common;
#[path = "../../tests/support/drawn.rs"]
mod drawn;
#[path = "../../tests/support/export.rs"]
mod support;

#[path = "../../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;

use support::{RecordingHost, shot, viewer_over, window, window_in_fonts};

/// Waits until the presentation `v` was asked to open has opened or been refused.
fn opened(v: &mut Viewer) {
    let ctx = Context::default();
    while v.opening_pending() {
        sleep(Duration::from_millis(5));
        v.logic(&ctx);
    }
}

type Answers = Sender<Result<Vec<LeftOut>, ExportCause>>;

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
    let (send, answer) = mpsc::channel::<Result<Vec<LeftOut>, ExportCause>>();
    let (reported, saw) = mpsc::channel::<()>();
    let seen = Arc::clone(&cancelled);
    let job = v
        .app
        .export
        .jobs
        .start(
            waker(&Context::default()),
            "test-export",
            total,
            move |control| {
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
                        Err(RecvTimeoutError::Disconnected) => {
                            panic!("the test dropped the answer")
                        }
                    }
                }
            },
        )
        .unwrap();
    saw.recv_timeout(Duration::from_secs(2)).unwrap();
    v.app.export.stage = Stage::Running(Run {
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
    answers.send(Ok(Vec::new())).unwrap();
    let mut w = window(v);
    w.run();
    assert_eq!(
        w.state().pdf_export_stage(),
        ExportStage::Saved {
            file: "분기 보고.pdf".to_string(),
            folder: "문서".to_string(),
            left_out: Vec::new()
        }
    );
    w.get_by_label("「분기 보고.pdf」 파일을 문서 폴더에 저장했습니다.");
    w.get_by_label("Finder에서 보기");
    // The toolbar's 「열기」 opens a presentation; the bar's opens the PDF.
    assert_eq!(w.get_all_by_label("열기").count(), 2);
    shot(&mut w, "pdf-saved");
    assert_eq!(
        w.state().app.export.last_folder,
        Some(PathBuf::from("/tmp/문서")),
        "the next dialog starts where this one saved"
    );
}

#[test]
fn pages_that_left_content_out_are_said_in_a_warning_bar() {
    let mut v = viewer();
    let (answers, _cancel) = running(&mut v, 2, 2);
    answers
        .send(Ok(vec![
            LeftOut {
                kind: LeftOutKind::Text,
                pages: vec![3, 5],
            },
            LeftOut {
                kind: LeftOutKind::SvgPicture,
                pages: vec![4],
            },
        ]))
        .unwrap();
    let mut w = window(v);
    w.run();
    w.get_by_label(
        "「분기 보고.pdf」 파일을 문서 폴더에 저장했습니다. 3쪽 · 5쪽의 일부 글자는 윤곽선으로만 그려 PDF에서 선택하거나 찾을 수 없습니다. 4쪽의 SVG 그림은 일부를 그리지 못했습니다.",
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
    let Stage::Failed(failed) = &w.state().app.export.stage else {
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
    v.open(Session::view_files(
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
    v.app.export.stage = Stage::Saved(Finished {
        path: path.clone(),
        file: "분기 보고.pdf".to_string(),
        folder: "문서".to_string(),
        left_out: Vec::new(),
    });
    let mut w = window(v);
    w.run();
    w.get_by_label("Finder에서 보기").click();
    w.run();
    // The bar draws after the toolbar: the last 「열기」 is the bar's.
    w.get_all_by_label("열기").last().unwrap().click();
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
    v.app.export.stage = Stage::Saved(Finished {
        path,
        file: "분기 보고.pdf".to_string(),
        folder: "문서".to_string(),
        left_out: Vec::new(),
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
    v.app.export.stage = Stage::Failed(Failed {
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
    let v = Viewer::new(Session::view(&root, Some(common::app_fonts())).unwrap());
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

#[test]
fn what_the_document_left_out_is_grouped_by_kind_with_its_pages_in_order() {
    let undrawn = [
        Undrawn {
            page: 5,
            kind: UndrawnKind::Text,
            count: 2,
        },
        Undrawn {
            page: 3,
            kind: UndrawnKind::Text,
            count: 1,
        },
        Undrawn {
            page: 3,
            kind: UndrawnKind::Text,
            count: 4,
        },
        Undrawn {
            page: 4,
            kind: UndrawnKind::SvgPicture,
            count: 1,
        },
    ];
    assert_eq!(
        left_out(&undrawn),
        vec![
            LeftOut {
                kind: LeftOutKind::Text,
                pages: vec![3, 5]
            },
            LeftOut {
                kind: LeftOutKind::SvgPicture,
                pages: vec![4]
            },
        ]
    );
    assert!(left_out(&[]).is_empty());
}

#[test]
fn the_bar_of_a_partly_saved_pdf_reads_in_english_with_the_same_pages() {
    let mut v = viewer();
    v.set_language(Language::English);
    v.app.export.stage = Stage::Saved(Finished {
        path: PathBuf::from("/tmp/Docs/q.pdf"),
        file: "q.pdf".to_string(),
        folder: "Docs".to_string(),
        left_out: vec![
            LeftOut {
                kind: LeftOutKind::Text,
                pages: vec![3, 5],
            },
            LeftOut {
                kind: LeftOutKind::SvgPicture,
                pages: vec![4],
            },
        ],
    });
    let bar = v.export_bar().unwrap();
    assert_eq!(
        v.app.l10n.message(&bar.message).as_str(),
        "Saved the file \u{201c}q.pdf\u{201d} in the Docs folder. Some text on page 3 \u{b7} page 5 is drawn as outlines only, so it cannot be selected or searched in the PDF. Part of an SVG picture on page 4 could not be drawn."
    );
}

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("slideglance-{name}-{}", std::process::id()));
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[cfg(unix)]
#[test]
fn a_part_file_is_never_written_through_a_symlink_or_over_a_file_that_is_there() {
    let root = scratch("part-symlink");
    let victim = root.join("victim.txt");
    std::fs::write(&victim, b"keep me").unwrap();
    let part = root.join(".deck.pdf.part");
    std::os::unix::fs::symlink(&victim, &part).unwrap();
    assert!(
        create_new(&part).is_err(),
        "a symlink at the part path is refused"
    );
    std::os::unix::fs::symlink(root.join("missing"), root.join(".dangling.part")).unwrap();
    assert!(
        create_new(&root.join(".dangling.part")).is_err(),
        "so is a dangling one"
    );
    assert!(!root.join("missing").exists());
    std::fs::write(root.join(".there.part"), b"mine").unwrap();
    assert!(
        create_new(&root.join(".there.part")).is_err(),
        "so is a file"
    );
    assert_eq!(std::fs::read(&victim).unwrap(), b"keep me");
    assert_eq!(std::fs::read(root.join(".there.part")).unwrap(), b"mine");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_part_file_has_a_name_of_its_own_and_is_gone_whatever_the_write_does() {
    let root = scratch("part-names");
    let target = root.join("deck.pdf");
    let (_a, first) = create_part(&target).unwrap();
    let (_b, second) = create_part(&target).unwrap();
    assert_ne!(first, second, "two parts of one target do not meet");
    std::fs::remove_file(&first).unwrap();
    std::fs::remove_file(&second).unwrap();

    write_whole(&target, b"%PDF one", false).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"%PDF one");
    assert_eq!(
        write_whole(&target, b"%PDF two", false),
        Err(ExportCause::Appeared),
        "a file that is there is not replaced without the user's word"
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"%PDF one");
    write_whole(&target, b"%PDF three", true).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"%PDF three");
    let left: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        left,
        ["deck.pdf"],
        "no part file is left after a success or a failure"
    );

    let missing = root.join("gone").join("deck.pdf");
    assert_eq!(
        write_whole(&missing, b"x", false),
        Err(ExportCause::FolderMissing)
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_bars_of_the_export_fit_their_window_in_every_language() {
    use typecore_l10n::Language as L;
    pseudo::every_language(|language: L| {
        let size: [f32; 2] = [1280.0, 800.0];
        {
            let screen =
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(size[0], size[1]));
            let stages = [
                Stage::Saved(Finished {
                    path: PathBuf::from("/tmp/Docs/q.pdf"),
                    file: "q.pdf".to_string(),
                    folder: "Docs".to_string(),
                    left_out: vec![
                        LeftOut {
                            kind: LeftOutKind::Text,
                            pages: vec![3, 5],
                        },
                        LeftOut {
                            kind: LeftOutKind::SvgPicture,
                            pages: vec![4],
                        },
                    ],
                }),
                Stage::Failed(Failed {
                    form: form(),
                    cause: ExportCause::Slide {
                        number: 3,
                        fault: SlideFault::Picture,
                    },
                }),
            ];
            for stage in stages {
                let mut v = viewer();
                v.set_language(language);
                v.app.export.stage = stage;
                let mut w = window_in_fonts(v, size, pseudo::ui_fonts());
                w.run();
                pseudo::assert_fits(w.output(), screen, &format!("bar, {language:?}, {size:?}"));
            }
        }
    });
}

/// The canvas's test deck copied into `dir` as the presentation folder `name`.
fn deck_named(dir: &Path, name: &str) -> PathBuf {
    let root = dir.join(name);
    for (path, bytes) in slideglance_doc::read_folder(&deck()).unwrap() {
        let file = root.join(&path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    root
}

/// The form of the export dialog `v` shows.
fn dialog_form(v: &Viewer) -> Form {
    match v.app.hosts.dialogs.current() {
        Some(ViewerDialog::Export(ExportDialog::Form(form))) => form.clone(),
        other => panic!("no export dialog: {other:?}"),
    }
}

#[test]
fn a_presentation_opened_from_a_path_names_the_export_and_one_handed_over_takes_the_hosts() {
    let dir = scratch("export-defaults");
    let root = deck_named(&dir, "분기 보고");
    let mut v = Viewer::default();
    v.set_app_fonts(Some(common::app_fonts()));
    v.set_export_host(host());
    v.open_path(&root);
    opened(&mut v);
    assert_eq!(v.slide_count(), 3);
    v.begin_pdf_export();
    let form = dialog_form(&v);
    assert_eq!(form.name, "분기 보고.pdf", "the presentation's own name");
    assert_eq!(
        form.folder,
        Some(std::fs::canonicalize(&dir).unwrap()),
        "the folder the presentation is in"
    );
    // A session handed over has no path: the host's defaults, never the last path's.
    let files = slideglance_doc::read_folder(&deck()).unwrap();
    v.open(Session::view_files(
        files,
        slideglance_doc::ENTRY,
        Some(common::app_fonts()),
    ));
    assert_eq!(v.presentation_name(), None);
    v.begin_pdf_export();
    let form = dialog_form(&v);
    assert_eq!(form.name, "분기 보고.pdf");
    assert_eq!(form.folder, Some(PathBuf::from("/tmp/문서")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_export_bar_is_an_arm_of_the_window_bar_below_a_refusal_and_closed_through_it() {
    use typecore_look::widgets::{BarOutcome, MessageKind};

    use crate::{BarCommand, ExportBarAction};

    let dir = scratch("export-one-bar");
    let mut v = viewer();
    v.set_export_host(host());
    v.app.export.stage = Stage::Saved(Finished {
        path: PathBuf::from("/tmp/문서/분기 보고.pdf"),
        file: "분기 보고.pdf".to_string(),
        folder: "문서".to_string(),
        left_out: Vec::new(),
    });
    let bar = v.bar().expect("the saved bar");
    assert_eq!(bar.kind, MessageKind::Info);
    let actions: Vec<_> = bar.actions.iter().map(|a| a.action).collect();
    assert_eq!(
        actions,
        [
            BarCommand::Export(ExportBarAction::Reveal),
            BarCommand::Export(ExportBarAction::Open)
        ]
    );
    // A refusal to open is an error: it is shown first, and closing it leaves the export's.
    let stray = dir.join("notes.txt");
    std::fs::write(&stray, b"not a presentation").unwrap();
    v.open_path(&stray);
    opened(&mut v);
    assert_eq!(v.bar().map(|b| b.kind), Some(MessageKind::Error));
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    assert_eq!(v.bar().map(|b| b.kind), Some(MessageKind::Info));
    assert!(matches!(v.app.export.stage, Stage::Saved(_)));
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    assert!(matches!(v.app.export.stage, Stage::Idle));
    assert_eq!(v.bar(), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The export dialog starts where the settings say: the folder of the last PDF, the documents
/// folder or beside the presentation's folder, with the hidden slides included when they say.
#[test]
fn the_export_dialog_starts_as_the_settings_say() {
    use crate::settings::PdfFolder;

    let dir = scratch("export-settings");
    let root = deck_named(&dir, "분기 보고");
    let beside = std::fs::canonicalize(&dir).unwrap();
    let last = PathBuf::from("/tmp/마지막");
    let mut v = Viewer::default();
    v.set_app_fonts(Some(common::app_fonts()));
    v.set_export_host(host());
    v.open_path(&root);
    opened(&mut v);
    v.app.export.last_folder = Some(last.clone());
    let started = |v: &mut Viewer| {
        v.begin_pdf_export();
        let form = dialog_form(v);
        v.app.hosts.dialogs.close();
        form
    };
    // The first values: the last folder, no hidden slides.
    let form = started(&mut v);
    assert_eq!(form.folder, Some(last.clone()));
    assert!(!form.hidden);

    v.change_settings(|s| s.pdf_folder = PdfFolder::Beside);
    assert_eq!(started(&mut v).folder, Some(beside));
    v.change_settings(|s| s.pdf_folder = PdfFolder::Documents);
    match dirs::document_dir() {
        Some(documents) => assert_eq!(started(&mut v).folder, Some(documents)),
        None => assert_eq!(started(&mut v).folder, Some(last.clone())),
    }
    v.change_settings(|s| s.pdf_folder = PdfFolder::Last);
    assert_eq!(started(&mut v).folder, Some(last));

    v.change_settings(|s| s.pdf_hidden = true);
    assert!(started(&mut v).hidden, "the checkbox starts as the setting");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A saved PDF is opened in the system's PDF app when 「내보낸 뒤 파일 열기」 is on, and only then.
#[test]
fn a_saved_pdf_is_opened_after_the_export_only_when_the_settings_ask() {
    for (open, expected) in [(false, 0), (true, 1)] {
        let host = host();
        let mut v = viewer();
        v.set_export_host(host.clone());
        v.change_settings(|s| s.pdf_open = open);
        let (answers, _cancel) = running(&mut v, 2, 2);
        answers.send(Ok(Vec::new())).unwrap();
        let mut w = window(v);
        w.run();
        assert!(matches!(
            w.state().pdf_export_stage(),
            ExportStage::Saved { .. }
        ));
        assert_eq!(
            *host.opened.lock().unwrap(),
            vec![PathBuf::from("/tmp/문서/분기 보고.pdf"); expected],
            "open after exporting: {open}"
        );
    }
}

/// The download dialog the web page uses (no export host) starts from the setting that the
/// hidden slides are included, as the desktop dialog's checkbox does, and 「내보내기」 makes the
/// PDF under the name typed.
#[test]
fn the_download_dialog_starts_from_the_settings_and_exports_under_the_name_typed() {
    let mut v = viewer();
    let shown = v.export_pdf(false).unwrap().pdf;
    let all = v.export_pdf(true).unwrap().pdf;
    assert_ne!(shown, all, "the test deck hides one slide");
    let ctx = Context::default();
    for (setting, expected) in [(false, &shown), (true, &all)] {
        v.change_settings(|s| s.pdf_hidden = setting);
        assert!(v.run(&ctx, Command::Core(CoreCommand::ExportPdf)));
        let Some(ViewerDialog::Download(form)) = v.app.hosts.dialogs.current().cloned() else {
            panic!("no download dialog");
        };
        assert_eq!(form.hidden, setting);
        v.app.hosts.dialogs.close();
        v.app.download_name = Some("분기.pdf".into());
        v.slides.pdf = Some(v.export_pdf(form.hidden));
        assert_eq!(&v.take_pdf().unwrap().unwrap().pdf, expected);
        assert_eq!(v.pdf_name().as_deref(), Some("분기.pdf"));
    }
}
