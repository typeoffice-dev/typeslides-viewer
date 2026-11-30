//! Opening a PPTX file protected with a password (viewer.md 「열기」): the frames of the mockup's
//! 「뷰어」 group, each drawn by the viewer in the state the frame shows and kept as a snapshot
//! under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 열기 암호」 | `unlocking_password` |
//! | 「뷰어 · 열기 암호 · 입력함」 | `unlocking_password_typed` |
//! | 「뷰어 · 암호가 올바르지 않음」 | `unlocking_wrong_password` |
//! | 「뷰어 · 신뢰할 수 없는 파일」 | `unlocking_unverified` |
//!
//! The behaviour beside the frames: the right password opens the file, 「취소」 and Esc keep what
//! was shown, a wrong password's bar asks again, the integrity question opens the file only on
//! 「예」, a package read from memory takes the same path, and the package waiting for its
//! password is let go when it is answered or another presentation is chosen.
//!
//! Each state is reached as a person reaches it: a window with nothing open opens the encrypted
//! file 「2026 사업계획.pptx」 (the desktop opens a presentation chosen in a window that shows one
//! in a window of its own), and the password is typed into the dialog and given with Return.

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Key, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::READ_LIMITS;
use slideglance_viewer::Viewer;
use support::{
    Framed, deck_in, encrypted, encrypted_pptx_in, framed, pptx_in, scratch, unverified,
    unverified_pptx_in, viewer_in,
};
use typecore_app::AppCore;
use typecore_app::hosts::HostsCore;
use typecore_app::opening::OpeningCore;
use typecore_app::refusal::OpenRefusal;
use typecore_app::refusal::RefusalCore;
use typecore_l10n::Language;
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typecore_look::tokens::{dialog, text};
use typecore_look::widgets::MessageKind;
use typecore_package::deferred::PackageOrigin;

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The windows the fit run draws each frame in: the largest, a laptop and the smallest the
/// viewer opens.
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

/// The file the frames open, as the mockup names it, and its password.
const FILE: &str = "2026 사업계획.pptx";
const PASSWORD: &str = "tika2026";

/// A viewer with nothing open asked to open `chosen`, which `make` puts in `dir`, and run until
/// the file asked for its password.
fn asked(dir: &Path, make: impl FnOnce(&Path) -> PathBuf) -> Viewer {
    let chosen = make(dir);
    let mut viewer = viewer_in(dir);
    viewer.open_path(&chosen);
    support::opened(&mut viewer);
    viewer
}

/// The 「열기 암호」 dialog over the start page.
fn password_state(dir: &Path) -> Viewer {
    asked(dir, |dir| encrypted_pptx_in(dir, FILE, PASSWORD))
}

/// The file whose integrity check fails, asking for its password over the start page.
fn unverified_password_state(dir: &Path) -> Viewer {
    asked(dir, |dir| unverified_pptx_in(dir, FILE, PASSWORD))
}

/// `viewer` drawn in `language` in a window of `size` with the title bar, as the macOS app
/// draws it under the system's window buttons.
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

/// Types `password` into the dialog's password field, which has the keyboard.
fn type_password(h: &mut Harness<'static, Framed>, password: &str) {
    let field = h.get_by_role(Role::PasswordInput);
    assert!(field.is_focused(), "the password field has the keyboard");
    field.type_text(password);
    h.run();
}

/// Gives the password typed with Return and runs until the file opened or was answered.
fn submit(h: &mut Harness<'static, Framed>) {
    h.key_press(Key::Enter);
    h.run();
    support::opened(&mut h.state_mut().viewer);
    h.run();
}

/// The wrong-password bar over the start page.
fn wrong_password(h: &mut Harness<'static, Framed>) {
    type_password(h, "wrong");
    submit(h);
}

/// The integrity question over the start page, after the right password.
fn to_question(h: &mut Harness<'static, Framed>) {
    type_password(h, PASSWORD);
    submit(h);
}

/// Makes the state a frame starts from in a folder of its own.
type MakeState = fn(&Path) -> Viewer;

/// Takes a frame's state on to the one it draws.
type Drive = fn(&mut Harness<'static, Framed>);

fn title(h: &Harness<'static, Framed>) -> String {
    h.state().viewer.window_title().as_str().to_string()
}

#[test]
fn password() {
    let mut h = harness(password_state(&scratch("unlock-frame-password")));
    assert_eq!(title(&h), "SlideGlance Viewer");
    h.get_by_role_and_label(Role::Dialog, "열기 암호");
    h.get_by_label(FILE);
    let field = h.get_by_role_and_label(Role::PasswordInput, "암호");
    assert!(field.is_focused());
    assert_eq!(field.value().unwrap_or_default(), "");
    // The dialog's 「열기」 besides the toolbar's.
    assert!(h.query_all_by_role_and_label(Role::Button, "열기").count() >= 2);
    h.get_by_label("취소");
    support::assert_dialog_body(
        &h,
        "열기 암호",
        "이 프레젠테이션을 열려면 암호를 입력하세요.",
        &["취소"],
    );
    assert_eq!(h.state().viewer.bar(), None);
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("unlocking_password");
}

/// 「열기 암호」's lines stand a line and the body's gap apart: the prompt's line (12.5 at the line
/// height 1.2) and 10 (viewer.md 「치수」 대화상자; mockup `.dlg .db` gap 10), from the prompt to the
/// file's name, which no row's least height pushes down.
#[test]
fn the_password_dialogs_lines_step_a_line_and_the_bodys_gap() {
    let h = harness(password_state(&scratch("unlock-frame-password-step")));
    let prompt = h
        .get_by_label("이 프레젠테이션을 열려면 암호를 입력하세요.")
        .rect();
    let name = h.get_by_label("파일 이름").rect();
    let step = name.top() - prompt.top();
    assert!(
        (step - (text::BODY * 1.2 + dialog::BODY_GAP)).abs() < 0.5,
        "{step} {prompt:?} {name:?}"
    );
}

#[test]
fn password_typed() {
    let mut h = harness(password_state(&scratch("unlock-frame-typed")));
    type_password(&mut h, PASSWORD);
    let published = h
        .get_by_role(Role::PasswordInput)
        .value()
        .unwrap_or_default();
    assert!(!published.contains(PASSWORD), "published {published:?}");
    assert_eq!(published.chars().count(), PASSWORD.len());
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("unlocking_password_typed");
}

#[test]
fn wrong_password_bar() {
    let mut h = harness(password_state(&scratch("unlock-frame-wrong")));
    wrong_password(&mut h);
    assert_eq!(
        h.state().viewer.open_refusal(),
        Some(&OpenRefusal::WrongPassword {
            name: FILE.to_string()
        })
    );
    assert_eq!(
        h.state().viewer.bar().map(|bar| bar.kind),
        Some(MessageKind::Error)
    );
    assert!(h.query_by_role(Role::PasswordInput).is_none());
    assert_eq!(title(&h), "SlideGlance Viewer");
    h.get_by_label("암호 다시 입력…");
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("unlocking_wrong_password");
}

#[test]
fn unverified_question() {
    let mut h = harness(unverified_password_state(&scratch(
        "unlock-frame-unverified",
    )));
    to_question(&mut h);
    h.get_by_role_and_label(Role::Dialog, "신뢰할 수 없는 파일");
    h.get_by_label("아니요");
    h.get_by_label("예");
    support::assert_dialog_body(
        &h,
        "신뢰할 수 없는 파일",
        "이 파일이 무단으로 변경되거나 손상되었을 수 있으며 내용을 신뢰할 수 없습니다. 이 파일을 여시겠습니까?",
        &["아니요", "예"],
    );
    assert_eq!(h.state().viewer.bar(), None);
    assert_eq!(title(&h), "SlideGlance Viewer");
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("unlocking_unverified");
}

/// A viewer showing the folder 「quarterly」 in `dir`, then asked to open the file `make` puts
/// there, run until the file was answered: the browser's case, which opens in place.
fn over_a_presentation(dir: &Path, make: impl FnOnce(&Path) -> PathBuf) -> Viewer {
    let deck = deck_in(dir, "quarterly");
    let chosen = make(dir);
    let mut viewer = viewer_in(dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer.open_path(&chosen);
    support::opened(&mut viewer);
    viewer
}

/// The 「열기 암호」 dialog over 「quarterly」.
fn password_over_a_presentation(dir: &Path) -> Viewer {
    over_a_presentation(dir, |dir| encrypted_pptx_in(dir, FILE, PASSWORD))
}

/// The file whose integrity check fails, asking for its password over 「quarterly」.
fn unverified_over_a_presentation(dir: &Path) -> Viewer {
    over_a_presentation(dir, |dir| unverified_pptx_in(dir, FILE, PASSWORD))
}

/// Every frame fits in the pseudo language, Korean and English, in every window: no text is
/// cut, runs out of its clip, leaves the screen or lies over another, save a status bar text on
/// the left that ends in an ellipsis. The dialogs are read over a presentation, whose slides
/// hold no screen text: the fit check reads every text of the frame on one layer, and a start
/// page under a dialog's backdrop is not read through it.
#[test]
fn every_unlocking_frame_fits_in_every_language() {
    let frames: [(&str, MakeState, Drive); 4] = [
        ("unlocking_password", password_over_a_presentation, |_| {}),
        (
            "unlocking_password_typed",
            password_over_a_presentation,
            |h| type_password(h, PASSWORD),
        ),
        ("unlocking_wrong_password", password_state, wrong_password),
        (
            "unlocking_unverified",
            unverified_over_a_presentation,
            to_question,
        ),
    ];
    pseudo::every_language(|language| {
        for size in WINDOWS {
            for (name, state, drive) in frames {
                let dir = scratch(&format!("unlock-fits-{name}"));
                let mut h = harness_in(state(&dir), language, size);
                drive(&mut h);
                pseudo::assert_fits_with_status_bar(
                    h.output(),
                    Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)),
                    &format!("{name}, {language:?}, {size:?}"),
                );
            }
        }
    });
}

/// How many times the bound test opens and lets go a package.
const K: usize = 4;

/// [`over_a_presentation`] of `file`, drawn.
fn shown_then_asked(dir: &Path, file: &Path) -> Harness<'static, Framed> {
    framed(
        over_a_presentation(dir, |_| file.to_path_buf()),
        Language::Korean,
        WINDOW,
    )
}

/// Types `password` and gives it with Return, then runs until the file was answered.
fn give(h: &mut Harness<'static, Framed>, password: &str) {
    type_password(h, password);
    submit(h);
}

fn asks_password(h: &Harness<'static, Framed>) -> bool {
    h.query_by_role(Role::PasswordInput).is_some()
}

#[test]
fn the_right_password_opens_the_file() {
    let dir = scratch("unlock-right");
    let file = encrypted_pptx_in(&dir, "Plan 2026.pptx", PASSWORD);
    let mut h = shown_then_asked(&dir, &file);
    assert!(asks_password(&h));
    give(&mut h, PASSWORD);
    assert!(!asks_password(&h));
    assert_eq!(h.state().viewer.open_refusal(), None);
    assert_eq!(title(&h), "Plan 2026 · 읽기 전용");
    assert_eq!(support::slides(&h.state().viewer), 3);
}

/// 「열기」 opens the file as Return does.
#[test]
fn the_open_button_opens_the_file() {
    let dir = scratch("unlock-button");
    let file = encrypted_pptx_in(&dir, "Plan 2026.pptx", PASSWORD);
    let mut h = shown_then_asked(&dir, &file);
    h.get_by_role(Role::PasswordInput).type_text(PASSWORD);
    h.run();
    // The dialog's 「열기」, drawn after the toolbar's.
    h.query_all_by_label("열기")
        .last()
        .expect("the dialog's 「열기」")
        .click();
    h.run();
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert_eq!(title(&h), "Plan 2026 · 읽기 전용");
}

/// 「취소」 and Esc keep the presentation shown and say nothing.
#[test]
fn cancel_and_escape_keep_what_was_shown() {
    let dir = scratch("unlock-cancel");
    let file = encrypted_pptx_in(&dir, "Plan 2026.pptx", PASSWORD);
    let mut h = shown_then_asked(&dir, &file);
    h.get_by_label("취소").click();
    h.run();
    assert!(!asks_password(&h));
    assert_eq!(h.state().viewer.bar(), None);
    assert_eq!(title(&h), "quarterly · 읽기 전용");

    h.state_mut().viewer.open_path(&file);
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert!(asks_password(&h));
    h.key_press(Key::Escape);
    h.run();
    assert!(!asks_password(&h));
    assert_eq!(h.state().viewer.bar(), None);
    assert_eq!(title(&h), "quarterly · 읽기 전용");
}

/// A wrong password is answered by its bar, whose button asks again; the right password then
/// opens the file. Closing the bar instead lets the file go.
#[test]
fn a_wrong_password_asks_again_from_its_bar() {
    let dir = scratch("unlock-wrong");
    let file = encrypted_pptx_in(&dir, "Plan 2026.pptx", PASSWORD);
    let mut h = shown_then_asked(&dir, &file);
    give(&mut h, "wrong");
    assert_eq!(
        h.state().viewer.open_refusal(),
        Some(&OpenRefusal::WrongPassword {
            name: "Plan 2026.pptx".to_string()
        })
    );
    assert!(!asks_password(&h));
    assert_eq!(title(&h), "quarterly · 읽기 전용");
    h.get_by_label("암호 다시 입력…").click();
    h.run();
    assert!(asks_password(&h));
    assert_eq!(h.state().viewer.open_refusal(), None);
    assert_eq!(
        h.get_by_role(Role::PasswordInput)
            .value()
            .unwrap_or_default(),
        "",
        "the field starts empty"
    );
    give(&mut h, PASSWORD);
    assert_eq!(title(&h), "Plan 2026 · 읽기 전용");

    let mut h = shown_then_asked(&dir, &file);
    give(&mut h, "wrong");
    h.get_by_label("닫기").click();
    h.run();
    assert_eq!(h.state().viewer.open_refusal(), None);
    assert!(!asks_password(&h));
    assert_eq!(title(&h), "quarterly · 읽기 전용");
}

/// A file whose integrity check fails opens after the right password only on 「예」; 「아니요」
/// keeps what was shown.
#[test]
fn the_integrity_question_opens_the_file_only_on_yes() {
    let dir = scratch("unlock-unverified");
    let file = unverified_pptx_in(&dir, "Plan 2026.pptx", PASSWORD);
    let mut h = shown_then_asked(&dir, &file);
    give(&mut h, PASSWORD);
    h.get_by_role_and_label(Role::Dialog, "신뢰할 수 없는 파일");
    h.get_by_label("아니요").click();
    h.run();
    assert!(h.query_by_label("신뢰할 수 없는 파일").is_none());
    assert_eq!(h.state().viewer.bar(), None);
    assert_eq!(title(&h), "quarterly · 읽기 전용");

    let mut h = shown_then_asked(&dir, &file);
    give(&mut h, PASSWORD);
    h.get_by_label("예").click();
    h.run();
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert_eq!(title(&h), "Plan 2026 · 읽기 전용");
    assert_eq!(support::slides(&h.state().viewer), 3);
}

/// A package under standard encryption has no integrity check to fail: after the right password
/// it opens with no trust question.
#[test]
fn a_standard_encrypted_package_opens_after_the_password_without_the_trust_question() {
    let dir = scratch("unlock-standard");
    let file = dir.join("Tika.pptx");
    std::fs::copy(
        support::builder_checkout().join("testing/corpus/refused/tika-protected-passtika.pptx"),
        &file,
    )
    .unwrap();
    let mut h = shown_then_asked(&dir, &file);
    assert!(asks_password(&h));
    give(&mut h, "tika");
    assert!(!asks_password(&h));
    assert!(!asks_integrity(&h), "nothing is asked about its integrity");
    assert_eq!(h.state().viewer.open_refusal(), None);
    assert!(
        support::slides(&h.state().viewer) > 0,
        "the presentation is open"
    );
}

/// Changes the character `n` places after the first of the keyed hash of the encrypted file
/// `file`, which still fails its integrity check: other bytes failing it as the first did, each
/// `n` giving bytes no other `n` gave.
fn change_the_bytes_failing_the_check(file: &Path, n: usize) {
    let mut bytes = std::fs::read(file).unwrap();
    let attribute = b"encryptedHmacValue=\"";
    let at = bytes
        .windows(attribute.len())
        .position(|w| w == attribute)
        .unwrap()
        + attribute.len()
        + 1
        + n;
    bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
    save(file, &bytes);
}

/// Writes `bytes` over `file` as a program saving it does: into another file, then renamed.
fn save(file: &Path, bytes: &[u8]) {
    let temp = file.with_extension("saving");
    std::fs::write(&temp, bytes).unwrap();
    std::fs::rename(&temp, file).unwrap();
}

/// Runs the viewer's logic and its frames until `done` holds, for up to `seconds`; whether it did.
fn frames_until(
    h: &mut Harness<'static, Framed>,
    seconds: u64,
    done: impl Fn(&Harness<'static, Framed>) -> bool,
) -> bool {
    let ctx = egui::Context::default();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    while !done(h) {
        if std::time::Instant::now() >= end {
            return false;
        }
        h.state_mut().viewer.logic(&ctx);
        h.run();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    true
}

/// Runs the frames until the change on disk waits (a PPTX file is imported again when the person
/// presses 「새로 고침」), then presses it.
fn refresh(h: &mut Harness<'static, Framed>) {
    assert!(
        frames_until(h, 60, |h| h.state().viewer.refresh_waiting()),
        "the change on disk never waited"
    );
    h.state_mut().viewer.apply_refresh();
}

/// Whether the integrity question is up.
fn asks_integrity(h: &Harness<'static, Framed>) -> bool {
    h.query_by_role_and_label(Role::Dialog, "신뢰할 수 없는 파일")
        .is_some()
}

/// The answer 「예」 is for the bytes the file had: a save with the same bytes asks nothing, and
/// a file that changed on disk and fails its check again asks the question again, the file
/// shown staying shown until 「예」 opens the new one.
#[test]
fn a_file_that_changed_after_yes_asks_the_integrity_question_again() {
    let dir = scratch("unlock-unverified-changed");
    let file = unverified_pptx_in(&dir, "Plan 2026.pptx", PASSWORD);
    let mut h = shown_then_asked(&dir, &file);
    give(&mut h, PASSWORD);
    h.get_by_label("예").click();
    h.run();
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert_eq!(title(&h), "Plan 2026 · 읽기 전용");

    let same = std::fs::read(&file).unwrap();
    save(&file, &same);
    refresh(&mut h);
    // The change is imported (nothing is asked) once the frames after the press settle.
    assert!(
        !frames_until(&mut h, 3, asks_integrity),
        "the bytes answered for were asked about again"
    );

    change_the_bytes_failing_the_check(&file, 0);
    refresh(&mut h);
    assert!(
        frames_until(&mut h, 60, asks_integrity),
        "the integrity question was not asked again"
    );
    assert_eq!(title(&h), "Plan 2026 · 읽기 전용");
    assert_eq!(support::slides(&h.state().viewer), 3);
    h.get_by_label("아니요").click();
    h.run();
    assert!(h.query_by_label("신뢰할 수 없는 파일").is_none());
    assert_eq!(title(&h), "Plan 2026 · 읽기 전용");

    // Other bytes again: asked again, and 「예」 opens them, to be asked once more for the next.
    change_the_bytes_failing_the_check(&file, 1);
    refresh(&mut h);
    assert!(
        frames_until(&mut h, 60, asks_integrity),
        "the integrity question was not asked again"
    );
    h.get_by_label("예").click();
    h.run();
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert!(h.query_by_label("신뢰할 수 없는 파일").is_none());
    assert_eq!(support::slides(&h.state().viewer), 3);
    change_the_bytes_failing_the_check(&file, 2);
    refresh(&mut h);
    assert!(
        frames_until(&mut h, 60, asks_integrity),
        "the integrity question was not asked again"
    );
}

/// Another presentation chosen while the dialog is up closes it and lets the file go.
#[test]
fn choosing_another_presentation_replaces_the_one_asking() {
    let dir = scratch("unlock-replaced");
    let file = encrypted_pptx_in(&dir, "Plan 2026.pptx", PASSWORD);
    let other = pptx_in(&dir, "Other.pptx");
    let mut h = shown_then_asked(&dir, &file);
    assert!(asks_password(&h));
    h.state_mut().viewer.open_path(&other);
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert!(!asks_password(&h));
    assert_eq!(title(&h), "Other · 읽기 전용");
}

/// A package read from memory (the browser's path) asks for its password the same way, and
/// is named by its file once open.
#[test]
fn a_package_read_from_memory_asks_the_same_way() {
    let dir = scratch("unlock-memory");
    let zip = std::fs::read(pptx_in(&dir, "plain.pptx")).unwrap();
    let mut v = viewer_in(&dir);
    assert!(!v.open_bytes("Plan 2026.pptx", encrypted(&zip, PASSWORD), None));
    let mut h = framed(v, Language::Korean, WINDOW);
    assert!(asks_password(&h));
    h.get_by_label("Plan 2026.pptx");
    give(&mut h, PASSWORD);
    assert_eq!(support::slides(&h.state().viewer), 3);
    assert_eq!(
        h.state().viewer.pdf_name().as_deref(),
        Some("Plan 2026.pdf")
    );
}

/// A package from memory whose integrity check fails asks the same question.
#[test]
fn a_package_read_from_memory_asks_the_integrity_question() {
    let dir = scratch("unlock-memory-unverified");
    let zip = std::fs::read(pptx_in(&dir, "plain.pptx")).unwrap();
    let mut v = viewer_in(&dir);
    v.open_bytes("Plan.pptx", unverified(&encrypted(&zip, PASSWORD)), None);
    let mut h = framed(v, Language::Korean, WINDOW);
    give(&mut h, PASSWORD);
    h.get_by_label("예").click();
    h.run();
    assert_eq!(support::slides(&h.state().viewer), 3);
}

/// The bytes of a package waiting for its password are held only while it waits: answered,
/// cancelled or replaced K times, the viewer holds none of them.
#[test]
fn a_package_waiting_for_its_password_is_let_go_k_times() {
    let dir = scratch("unlock-bound");
    let zip = std::fs::read(pptx_in(&dir, "plain.pptx")).unwrap();
    let bytes: Arc<[u8]> = encrypted(&zip, PASSWORD).into();
    let mut h = framed(viewer_in(&dir), Language::Korean, WINDOW);
    for round in 0..K {
        let origin = PackageOrigin::Memory(Arc::clone(&bytes).into());
        assert!(
            !h.state_mut()
                .viewer
                .open_imported(origin, &READ_LIMITS, None)
        );
        h.run();
        assert!(asks_password(&h), "round {round}");
        assert_eq!(Arc::strong_count(&bytes), 2, "round {round}: held once");
        match round % 2 {
            0 => h.get_by_label("취소").click(),
            _ => h.key_press(Key::Escape),
        }
        h.run();
        assert_eq!(Arc::strong_count(&bytes), 1, "round {round}: let go");
    }
    // A wrong password's bar holds it until the bar is closed.
    let origin = PackageOrigin::Memory(Arc::clone(&bytes).into());
    h.state_mut()
        .viewer
        .open_imported(origin, &READ_LIMITS, None);
    h.run();
    give(&mut h, "wrong");
    assert_eq!(Arc::strong_count(&bytes), 2);
    h.get_by_label("닫기").click();
    h.run();
    assert_eq!(Arc::strong_count(&bytes), 1);
}
