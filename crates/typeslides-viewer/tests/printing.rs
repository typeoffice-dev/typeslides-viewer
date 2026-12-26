//! 「인쇄」 (viewer.md 「인쇄」) driven the way the user drives it: the dialog's lists and check
//! boxes, the pages made on their thread, and the document the app's print host is handed. The
//! system's print window is the host's and is not shown here.

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use egui::os::OperatingSystem;
use egui::{Context, Key, Modifiers, Rect, Role, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_apphost::print::{PrintDocument, Printed};
use typecore_commands::CoreCommand;
use typecore_look::fit as pseudo;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::Command;

use crate::common;
use crate::support::export::{viewer_over, window, window_in_fonts};

fn viewer() -> Viewer {
    let deck = Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck");
    viewer_over(&deck, common::app_fonts())
}

/// The window with 「인쇄」 open.
fn asked() -> Harness<'static, Viewer> {
    let mut w = window(viewer());
    ask(&mut w);
    w
}

/// Presses ⌘P, Ctrl+P where the platform has no ⌘.
fn ask(w: &mut Harness<'_, Viewer>) {
    let mac = w.ctx.os() == OperatingSystem::Mac;
    let held = Modifiers {
        ctrl: !mac,
        mac_cmd: mac,
        command: true,
        ..Modifiers::NONE
    };
    w.key_press_modifiers(held, Key::P);
    w.run();
}

/// Picks `value` in the list named `list`, which shows `shown`.
fn pick(w: &mut Harness<'_, Viewer>, list: &str, shown: &str, value: &str) {
    w.get_by_label(&format!("{list}: {shown}")).click();
    w.run();
    w.get_by_role_and_label(Role::MenuItemRadio, value).click();
    w.run();
}

/// Presses the dialog's 「인쇄」 and waits for the document the host is asked to print.
fn printed(w: &mut Harness<'_, Viewer>) -> PrintDocument {
    w.get_all_by_role(Role::Button)
        .rfind(|n| n.accesskit_node().label().as_deref() == Some("인쇄"))
        .expect("the dialog's button")
        .click();
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(document) = w.state_mut().take_print_request() {
            return document;
        }
        assert!(Instant::now() < end, "the pages were never made");
        thread::sleep(Duration::from_millis(5));
        w.step();
    }
}

/// The sizes of a PDF document's pages, in points, in their order.
fn sizes(pdf: &[u8]) -> Vec<(i32, i32)> {
    let text = String::from_utf8_lossy(pdf);
    text.split("/MediaBox")
        .skip(1)
        .map(|rest| {
            let inner = &rest[rest.find('[').unwrap() + 1..rest.find(']').unwrap()];
            let values: Vec<f64> = inner
                .split_whitespace()
                .map(|v| v.parse().unwrap())
                .collect();
            (values[2].round() as i32, values[3].round() as i32)
        })
        .collect()
}

/// A4 upright and turned.
const UPRIGHT: (i32, i32) = (595, 842);
const WIDE: (i32, i32) = (842, 595);

#[test]
fn the_slides_are_printed_one_a_page_on_the_paper_chosen() {
    let mut w = asked();
    pick_paper(&mut w);
    let document = printed(&mut w);
    // Three slides, the third hidden from the show.
    assert_eq!(sizes(&document.pdf), [WIDE, WIDE]);
    // The command waits for the print window to be answered.
    let ctx = Context::default();
    assert!(!w.state_mut().run(&ctx, Command::Core(CoreCommand::Print)));
    w.state_mut().answer_print(Printed::Shown);
    w.run();
    // The dialog opens again with the values it was answered with.
    ask(&mut w);
    w.get_by_label("용지 크기: A4 (210 × 297 mm)");
}

/// Chooses A4, whatever paper is usual where the test runs.
fn pick_paper(w: &mut Harness<'_, Viewer>) {
    let shown = w
        .query_all_by_role(Role::ComboBox)
        .filter_map(|n| n.accesskit_node().label())
        .find_map(|label| label.strip_prefix("용지 크기: ").map(str::to_owned))
        .expect("the list of papers");
    if shown != "A4 (210 × 297 mm)" {
        pick(w, "용지 크기", &shown, "A4 (210 × 297 mm)");
    }
}

#[test]
fn handouts_notes_and_the_outline_stand_upright() {
    let mut w = asked();
    pick_paper(&mut w);
    let mut shown = "슬라이드".to_owned();
    for (shape, pages) in [
        ("유인물 (한 쪽에 슬라이드 2개)", 1),
        ("슬라이드 노트", 2),
        ("개요", 1),
    ] {
        pick(&mut w, "인쇄 모양", &shown, shape);
        shape.clone_into(&mut shown);
        let document = printed(&mut w);
        assert_eq!(sizes(&document.pdf), vec![UPRIGHT; pages], "{shape}");
        w.state_mut().answer_print(Printed::Shown);
        ask(&mut w);
    }
}

#[test]
fn a_range_prints_the_slides_it_names_hidden_ones_too() {
    let mut w = asked();
    pick_paper(&mut w);
    pick(&mut w, "슬라이드", "모든 슬라이드", "범위 지정");
    let field = |w: &mut Harness<'_, Viewer>, text: &str| {
        let node = w.get_by_role_and_label(Role::TextInput, "슬라이드 번호");
        node.focus();
        w.run();
        w.key_press_modifiers(Modifiers::COMMAND, Key::A);
        w.get_by_role_and_label(Role::TextInput, "슬라이드 번호")
            .type_text(text);
        w.run();
    };
    field(&mut w, "1, 9");
    // The names of the parts of the dialog, each with whether it can be used.
    let enabled = |w: &Harness<'_, Viewer>, role: Role, name: &str| {
        w.get_all_by_role(role)
            .rfind(|n| n.accesskit_node().label().as_deref() == Some(name))
            .map(|n| !n.accesskit_node().is_disabled())
    };
    assert_eq!(enabled(&w, Role::Button, "인쇄"), Some(false));
    w.get_by_label("프레젠테이션에 있는 슬라이드의 번호를 입력합니다.");
    field(&mut w, "3, 1");
    assert_eq!(enabled(&w, Role::Button, "인쇄"), Some(true));
    let document = printed(&mut w);
    assert_eq!(sizes(&document.pdf), [WIDE, WIDE]);
}

#[test]
fn a_print_window_that_does_not_open_is_told_and_tried_again() {
    let mut w = asked();
    let _ = printed(&mut w);
    w.state_mut().answer_print(Printed::Failed);
    w.run();
    w.get_by_label("인쇄 창을 열지 못했습니다.");
    w.get_by_label("다시 시도").click();
    w.run();
    w.get_by_label("인쇄 모양: 슬라이드");
}

/// Where the system shows an app no print window, the bar says where the document went.
#[test]
fn a_document_opened_or_saved_instead_is_told_by_its_name() {
    for (printed_as, told) in [
        (
            Printed::Opened,
            "「덱」 인쇄본을 PDF 앱에서 열었습니다. PDF 앱의 인쇄 명령으로 인쇄합니다.",
        ),
        (
            Printed::Saved,
            "이 브라우저는 PDF를 쪽 안에서 인쇄하지 못하므로 「덱」 인쇄본을 파일로 내려받았습니다. 파일을 열어 인쇄합니다.",
        ),
    ] {
        let mut w = asked();
        let document = printed(&mut w);
        w.state_mut().answer_print(printed_as);
        w.run();
        w.get_by_label(&told.replace("덱", &document.title));
    }
}

#[test]
fn print_snapshots() {
    // As the mockup's frames are drawn: the light theme on a Mac.
    let mut w = window(viewer());
    w.input_mut().system_theme = Some(Theme::Light);
    w.ctx.set_os(OperatingSystem::Mac);
    ask(&mut w);
    pick_paper(&mut w);
    w.snapshot("print");
    pick(
        &mut w,
        "인쇄 모양",
        "슬라이드",
        "유인물 (한 쪽에 슬라이드 6개)",
    );
    w.snapshot("print_handouts");
    pick(&mut w, "슬라이드", "모든 슬라이드", "범위 지정");
    w.snapshot("print_numbers");
}

/// The dialog in every language.
#[test]
fn the_dialog_fits_in_every_language() {
    pseudo::every_language(|language| {
        let size = [1280.0, 800.0];
        let mut v = viewer();
        v.set_language(language);
        let mut w = window_in_fonts(v, size, pseudo::ui_fonts());
        ask(&mut w);
        w.get_by_role(Role::Dialog);
        pseudo::assert_fits(
            w.output(),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0], size[1])),
            &format!("the print dialog, {language:?}"),
        );
    });
}
