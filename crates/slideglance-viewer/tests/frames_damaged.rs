//! Opening a damaged PPTX file and a binary presentation (viewer.md 「열기」): the frames of the
//! mockup's 「뷰어」 group, each drawn by the viewer in the state the frame shows and kept as a
//! snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 복구」 | `damaged_repair` |
//! | 「뷰어 · 복구함」 | `damaged_repaired` |
//!
//! The behaviour beside the frames: 「복구」 opens the file repaired and says so on a bar,
//! 「취소」 and Esc keep what was shown and say nothing, a package read from memory takes the same
//! path, a binary presentation (`.ppt`) opens as a PPTX file does, and a file from before
//! PowerPoint 97 is refused with its sentence.
//!
//! Each state is reached as a person reaches it: a window with nothing open opens the damaged
//! file 「2026 사업계획.pptx」, whose central directory is lost, and answers the question.

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Context, Key, Rect, Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::AppCore;
use slideglance_viewer::SLIDES_TEXTS;
use slideglance_viewer::hosts::HostsCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::refusal::RefusalCore;
use slideglance_viewer::{Viewer, keys, resources};
use support::{Framed, damaged_pptx_in, deck_in, framed, ppt_in, pptx_in, scratch, viewer_in};
use typecore_l10n::{Language, Localizer};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typecore_look::widgets::MessageKind;

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The windows the fit run draws each frame in: the largest, a laptop and the smallest the
/// viewer opens.
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

/// The file the frames open, as the mockup names it.
const FILE: &str = "2026 사업계획.pptx";

/// A viewer with nothing open asked to open `chosen`, which `make` puts in `dir`, and run until
/// the file asked to be repaired.
fn asked(dir: &Path, make: impl FnOnce(&Path) -> PathBuf) -> Viewer {
    let chosen = make(dir);
    let mut viewer = viewer_in(dir);
    viewer.open_path(&chosen);
    support::opened(&mut viewer);
    viewer
}

/// The repair question over the start page.
fn question_state(dir: &Path) -> Viewer {
    asked(dir, |dir| damaged_pptx_in(dir, FILE))
}

/// The repair question over the folder 「quarterly」, which the fit run reads: the slides of
/// the folder hold no screen text, and a start page under a dialog's backdrop is not read
/// through it.
fn question_over_a_presentation(dir: &Path) -> Viewer {
    let deck = deck_in(dir, "quarterly");
    let chosen = damaged_pptx_in(dir, FILE);
    let mut viewer = viewer_in(dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer.open_path(&chosen);
    support::opened(&mut viewer);
    viewer
}

fn harness_in(
    mut viewer: Viewer,
    language: Language,
    size: (f32, f32),
) -> Harness<'static, Framed> {
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    framed(viewer, language, size)
}

fn harness(viewer: Viewer) -> Harness<'static, Framed> {
    harness_in(viewer, Language::Korean, WINDOW)
}

fn title(h: &Harness<'static, Framed>) -> String {
    h.state().viewer.window_title().as_str().to_string()
}

/// Presses the dialog's 「복구」 in the language the window is drawn in (drawn after the
/// toolbar's labels) and runs until the file opened.
fn repair(h: &mut Harness<'static, Framed>) {
    let language = h.state().viewer.language();
    let label = Localizer::new(language, &resources()).text(keys::VIEWER_REPAIR_DO);
    h.query_all_by_label(label.as_str())
        .last()
        .expect("the dialog's 「복구」")
        .click();
    h.run();
    support::opened(&mut h.state_mut().viewer);
    h.run();
}

fn asks_repair(h: &Harness<'static, Framed>) -> bool {
    h.query_by_role_and_label(Role::Dialog, "프레젠테이션 복구")
        .is_some()
}

#[test]
fn repair_question() {
    let mut h = harness(question_state(&scratch("damaged-frame-question")));
    assert_eq!(title(&h), "SlideGlance Viewer");
    h.get_by_role_and_label(Role::Dialog, "프레젠테이션 복구");
    h.get_by_label_contains(FILE);
    h.get_by_label("취소");
    h.get_by_label("복구");
    support::assert_dialog_layout(
        h.get_by_role_and_label(Role::Label, "프레젠테이션 복구")
            .rect(),
        h.get_by_label_contains(FILE).rect(),
        &[h.get_by_label("취소").rect(), h.get_by_label("복구").rect()],
    );
    assert_eq!(h.state().viewer.bar(), None);
    assert_eq!(h.state().viewer.open_refusal(), None);
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("damaged_repair");
}

#[test]
fn repaired_bar() {
    let mut h = harness(question_state(&scratch("damaged-frame-repaired")));
    repair(&mut h);
    assert!(!asks_repair(&h));
    assert_eq!(title(&h), "2026 사업계획 · 읽기 전용");
    assert_eq!(support::slides(&h.state().viewer), 3);
    let bar = h
        .state()
        .viewer
        .bar()
        .expect("the bar that says it was repaired");
    assert_eq!(bar.kind, MessageKind::Info);
    h.get_by_label_contains("복구해 열었습니다");
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("damaged_repaired");
}

/// The file the person repaired and opened changes on disk and is damaged again: 「새로 고침」
/// imports it again with the same repair, with no question, and shows the new file's slides.
#[test]
fn a_repaired_file_changed_on_disk_is_imported_again_repaired_without_asking() {
    let dir = scratch("damaged-reimport");
    let mut h = harness(question_state(&dir));
    repair(&mut h);
    assert_eq!(support::slides(&h.state().viewer), 3);
    let file = dir.join(FILE);
    let other = support::frame_pptx_in(&dir, "other.pptx");
    support::damage(&other);
    let bytes = std::fs::read(&other).unwrap();
    let saving = file.with_extension("saving");
    std::fs::write(&saving, bytes).unwrap();
    std::fs::rename(&saving, &file).unwrap();
    let ctx = Context::default();
    let end = Instant::now() + Duration::from_secs(60);
    while !h.state().viewer.refresh_waiting() {
        assert!(Instant::now() < end, "the change on disk never waited");
        h.state_mut().viewer.logic(&ctx);
        h.run();
        sleep(Duration::from_millis(20));
    }
    h.state_mut().viewer.apply_refresh();
    let end = Instant::now() + Duration::from_secs(60);
    while support::slides(&h.state().viewer) == 3 {
        assert!(!asks_repair(&h), "the same repair is asked again");
        assert!(Instant::now() < end, "the changed file was never shown");
        h.state_mut().viewer.logic(&ctx);
        h.run();
        sleep(Duration::from_millis(20));
    }
    assert!(!asks_repair(&h));
    assert_eq!(h.state().viewer.open_refusal(), None);
    assert_eq!(support::slides(&h.state().viewer), 5);
}

/// The repaired presentation holds what the undamaged file holds.
#[test]
fn the_repaired_file_holds_its_slides() {
    let dir = scratch("damaged-same");
    let whole = pptx_in(&dir, "whole.pptx");
    let mut v = viewer_in(&dir);
    v.open_path(&whole);
    support::opened(&mut v);
    let expected = support::slides(&v);
    let mut h = harness(question_state(&scratch("damaged-slides")));
    repair(&mut h);
    assert_eq!(support::slides(&h.state().viewer), expected);
}

/// 「취소」 and Esc keep the presentation shown and say nothing.
#[test]
fn cancel_and_escape_keep_what_was_shown() {
    let dir = scratch("damaged-cancel");
    let mut h = harness(question_over_a_presentation(&dir));
    assert!(asks_repair(&h));
    h.get_by_label("취소").click();
    h.run();
    assert!(!asks_repair(&h));
    assert_eq!(h.state().viewer.bar(), None);
    assert_eq!(title(&h), "quarterly · 읽기 전용");

    let file = dir.join(FILE);
    h.state_mut().viewer.open_path(&file);
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert!(asks_repair(&h));
    h.key_press(Key::Escape);
    h.run();
    assert!(!asks_repair(&h));
    assert_eq!(h.state().viewer.bar(), None);
    assert_eq!(title(&h), "quarterly · 읽기 전용");
}

/// Another presentation chosen while the question is up closes it and lets the file go; the
/// bar of a repair closes with its button.
#[test]
fn another_presentation_replaces_the_question_and_the_bar_closes() {
    let dir = scratch("damaged-replaced");
    let mut h = harness(question_over_a_presentation(&dir));
    let other = pptx_in(&dir, "Other.pptx");
    h.state_mut().viewer.open_path(&other);
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert!(!asks_repair(&h));
    assert_eq!(title(&h), "Other · 읽기 전용");
    assert_eq!(h.state().viewer.bar(), None);

    let mut h = harness(question_state(&scratch("damaged-bar")));
    repair(&mut h);
    h.get_by_label("닫기").click();
    h.run();
    assert_eq!(h.state().viewer.bar(), None);
}

/// A package read from memory (the browser's path) asks the same way, and says it was repaired.
#[test]
fn a_package_read_from_memory_asks_the_same_way() {
    let dir = scratch("damaged-memory");
    let bytes = std::fs::read(damaged_pptx_in(&dir, "plain.pptx")).unwrap();
    let mut v = viewer_in(&dir);
    assert!(!v.open_bytes("Plan 2026.pptx", bytes, None));
    let mut h = framed(v, Language::Korean, WINDOW);
    assert!(asks_repair(&h));
    h.get_by_label_contains("Plan 2026.pptx");
    repair(&mut h);
    assert_eq!(support::slides(&h.state().viewer), 3);
    h.get_by_label_contains("복구해 열었습니다");
}

/// A binary presentation opens as a PPTX file does, with no question and no bar.
#[test]
fn a_binary_presentation_opens() {
    let dir = scratch("damaged-ppt");
    let file = ppt_in(&dir, "text_shapes.ppt");
    let mut v = viewer_in(&dir);
    assert!(!v.refuse_unopenable(&file));
    v.open_path(&file);
    support::opened(&mut v);
    let h = framed(v, Language::Korean, WINDOW);
    assert_eq!(h.state().viewer.open_refusal(), None);
    assert_eq!(h.state().viewer.bar(), None);
    assert_eq!(title(&h), "text_shapes · 읽기 전용");
    assert!(support::slides(&h.state().viewer) > 0);
}

/// A file from before PowerPoint 97 is refused with the sentence of its kind.
#[test]
fn a_presentation_from_before_powerpoint_97_is_refused_with_its_reason() {
    let dir = scratch("damaged-old");
    let file = dir.join("old.ppt");
    // A compound file with a PowerPoint 4.0 stream and no `PowerPoint Document`.
    std::fs::write(&file, support::old_format_presentation()).unwrap();
    let mut v = viewer_in(&dir);
    v.open_path(&file);
    support::opened(&mut v);
    let h = framed(v, Language::Korean, WINDOW);
    let message = h
        .state()
        .viewer
        .open_refusal()
        .expect("the refusal")
        .message(&SLIDES_TEXTS);
    assert_eq!(
        h.state().viewer.bar().map(|bar| bar.kind),
        Some(MessageKind::Error)
    );
    h.get_by_label_contains("너무 오래된 형식의 프레젠테이션 파일입니다");
    drop(message);
}

/// Every frame fits in the pseudo language, Korean and English, in every window.
#[test]
fn every_damaged_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            let dir = scratch("damaged-fits-question");
            let h = harness_in(question_over_a_presentation(&dir), language, size);
            pseudo::assert_fits_with_status_bar(
                h.output(),
                Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)),
                &format!("damaged_repair, {language:?}, {size:?}"),
            );
            let dir = scratch("damaged-fits-repaired");
            let mut h = harness_in(question_state(&dir), language, size);
            repair(&mut h);
            pseudo::assert_fits_with_status_bar(
                h.output(),
                Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)),
                &format!("damaged_repaired, {language:?}, {size:?}"),
            );
        }
    });
}
