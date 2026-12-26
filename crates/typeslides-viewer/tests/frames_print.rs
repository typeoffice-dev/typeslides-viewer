//! The frames of 「인쇄」 in the mockup's 「뷰어」 group (viewer.md 「인쇄」), each drawn over the
//! frames' presentation in the state the frame shows, and what the rows of the dialog take of it:
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 인쇄」 | `print_dialog` |
//! | 「뷰어 · 인쇄 · 유인물」 | `print_dialog_handouts` |
//! | 「뷰어 · 인쇄 · 범위 지정」 | `print_dialog_numbers` |
//! | 「뷰어 · 인쇄 준비 중」 | `print_progress` |

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use egui::{Key, Modifiers, Rect, Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use typecore_app::hooks::AppHooks;
use typecore_app::opening::OpeningCore;
use typecore_l10n::Language;
use typecore_look::fit as pseudo;
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;

use crate::support;
use crate::support::board::{self, Options, window};
use crate::support::{Framed, frame_deck, framed, scratch, settle, viewer_in};

/// A phone held upright.
const PHONE: (f32, f32) = (393.0, 659.0);

/// The frames' presentation at its third slide in a window of `size`, in `language`; on a device
/// that is touched where the size is a phone's.
fn shown(name: &str, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut viewer = viewer_in(&dir);
    if size == PHONE {
        viewer.set_touch_input(true);
    } else {
        viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    }
    viewer.open_path(&frame_deck(&dir, "분기 보고"));
    support::opened(&mut viewer);
    viewer.go_to(2);
    let mut h = framed(viewer, language, size);
    settle(&mut h, |s| &s.viewer);
    h
}

/// [`shown`] with 「인쇄」 opened by ⌘P over it, on the paper the frames show.
fn asked(name: &str, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut h = shown(name, Language::Korean, size);
    ask(&mut h);
    pick(&mut h, "용지 크기", "A4 (210 × 297 mm)");
    h
}

/// Presses ⌘P.
fn ask(h: &mut Harness<'_, Framed>) {
    h.key_press_modifiers(
        Modifiers {
            mac_cmd: true,
            command: true,
            ..Modifiers::NONE
        },
        Key::P,
    );
    h.run();
}

/// Picks `value` in the list named `list`, whatever it shows.
fn pick(h: &mut Harness<'_, Framed>, list: &str, value: &str) {
    let start = format!("{list}: ");
    h.get_all_by_role(Role::ComboBox)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with(&start))
        })
        .expect("the list")
        .click();
    h.run();
    h.get_by_role_and_label(Role::MenuItemRadio, value).click();
    h.run();
}

/// Where the lists and the field of the dialog stand, from the top.
fn values(h: &Harness<'_, Framed>) -> Vec<Rect> {
    h.get_all_by_role(Role::ComboBox)
        .map(|n| n.rect())
        .collect()
}

#[test]
fn the_dialog_opens_with_the_slides_alone_chosen() {
    let frame = "뷰어 · 인쇄";
    let mut h = asked("frames-print", window(frame));
    board::hold(&mut h, frame, &Options::new());
    // The names stand 20 inside the dialog, the values 100 behind them and up to 20 before the
    // dialog's other side, and the sentence under the check boxes stands in one line of it.
    let dialog = h.get_by_role(Role::Dialog).rect();
    let values = values(&h);
    assert_eq!(values.len(), 5);
    for value in &values {
        assert!((value.left() - (dialog.left() + 120.0)).abs() < 1.0);
        assert!((value.right() - (dialog.right() - 20.0)).abs() < 1.0);
    }
    for pair in values.windows(2) {
        assert!((pair[1].top() - pair[0].top() - 33.5).abs() < 1.0);
    }
    let note = h
        .get_by_label(
            "슬라이드 4개를 인쇄합니다. 프린터와 매수는 다음에 열리는 시스템의 인쇄 창에서 고릅니다.",
        )
        .rect();
    assert!(note.height() < 20.0, "the sentence breaks: {note}");
    h.snapshot("print_dialog");
}

#[test]
fn a_handout_stands_upright_with_its_frames_and_numbers() {
    let frame = "뷰어 · 인쇄 · 유인물";
    let mut h = asked("frames-print-handouts", window(frame));
    pick(&mut h, "인쇄 모양", "유인물 (한 쪽에 슬라이드 6개)");
    board::hold(&mut h, frame, &Options::new());
    h.snapshot("print_dialog_handouts");
}

#[test]
fn a_number_no_slide_has_is_refused_under_the_field() {
    let frame = "뷰어 · 인쇄 · 범위 지정";
    let mut h = asked("frames-print-numbers", window(frame));
    pick(&mut h, "슬라이드", "범위 지정");
    h.get_by_role_and_label(Role::TextInput, "슬라이드 번호")
        .focus();
    h.run();
    h.get_by_role_and_label(Role::TextInput, "슬라이드 번호")
        .type_text("1, 9");
    h.run();
    board::hold(&mut h, frame, &Options::new());
    h.snapshot("print_dialog_numbers");
}

/// The pages are made on a thread of their own, held here at the second of four.
#[test]
fn the_status_bar_tells_how_many_pages_are_made() {
    let frame = "뷰어 · 인쇄 준비 중";
    let mut h = shown("frames-print-progress", Language::Korean, window(frame));
    let (go_on, held) = mpsc::channel::<()>();
    let ctx = h.ctx.clone();
    h.state_mut().viewer.app_mut().start_print(
        &ctx,
        "분기 보고".to_owned(),
        4,
        move |control| {
            assert!(control.step(2), "nobody cancelled it");
            // The end of the test lets it go.
            let _ = held.recv();
            Ok(Vec::new())
        },
    );
    let end = Instant::now() + Duration::from_secs(60);
    while h.query_by_label("인쇄 준비 중 · 2/4").is_none() {
        assert!(Instant::now() < end, "the status bar never told");
        thread::sleep(Duration::from_millis(5));
        h.step();
    }
    board::hold(&mut h, frame, &Options::new());
    h.snapshot("print_progress");
    drop(go_on);
}

/// On a phone the values take what the sheet leaves them, whatever language names the rows.
#[test]
fn the_rows_stay_inside_a_phones_sheet() {
    pseudo::every_language(|language| {
        let mut h = shown(&format!("frames-print-phone-{language:?}"), language, PHONE);
        ask(&mut h);
        let sheet = h.get_by_role(Role::Dialog).rect();
        for value in values(&h) {
            assert!(
                value.right() <= sheet.right() - 15.0 && value.width() > 150.0,
                "{language:?}: a list reaches from {} to {} in a sheet that ends at {}",
                value.left(),
                value.right(),
                sheet.right()
            );
        }
    });
}

#[test]
fn the_dialog_fits_in_every_language() {
    let frame = "뷰어 · 인쇄";
    let (w, height) = window(frame);
    pseudo::every_language(|language| {
        let mut h = shown(
            &format!("frames-print-fit-{language:?}"),
            language,
            (w, height),
        );
        ask(&mut h);
        h.get_by_role(Role::Dialog);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, height));
        pseudo::assert_fits(h.output(), screen, &format!("{frame}, {language:?}"));
    });
}
