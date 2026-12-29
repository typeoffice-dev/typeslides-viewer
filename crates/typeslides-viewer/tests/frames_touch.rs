//! The touch screens' frames (viewer.md 「너비 등급과 터치 배치」, the mockup's 「뷰어 태블릿」 and
//! 「뷰어 휴대폰」 groups): the viewer with touch input in a window of each frame's page size,
//! drawing the state the frame shows, kept as snapshots under `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them again). The browser around the page (its bars, the
//! system's keyboard, its pickers and downloads) is the browser's, which the web lane's WebKit
//! scenarios read; a frame whose state only the web page reaches is theirs.
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 태블릿 · 기본 · 가로」 | `touch_wide` |
//! | 「뷰어 태블릿 · 기본 · 세로」 | `touch_portrait` |
//! | 「뷰어 태블릿 · 기본 · 좁은 폭」 | `touch_narrow` |
//! | 「뷰어 태블릿 · 기본 · 단추 이름」 | `touch_name` |
//! | 「뷰어 태블릿 · 기본 · 터치 목표」 | `touch_targets` |
//! | 「뷰어 태블릿 · 여러 슬라이드」 | `touch_sorter` |
//! | 「뷰어 태블릿 · 읽기용 보기」 | `touch_reading` |
//! | 「뷰어 태블릿 · 슬라이드 쇼 · 가로」 | `touch_show_wide` |
//! | 「뷰어 태블릿 · 슬라이드 쇼 · 세로」 | `touch_show_upright` |
//! | 「뷰어 태블릿 · 슬라이드 쇼 · 펜」 | `touch_show_pen` |
//! | 「뷰어 태블릿 · 슬라이드 쇼 끝」 | `touch_show_end` |
//! | 「뷰어 태블릿 · 찾기 · 화상 키보드」 | `touch_find_keyboard` |
//! | 「뷰어 태블릿 · 찾기 · 가로 화상 키보드」 | `touch_find_wide_keyboard` |
//! | 「뷰어 태블릿 · PDF로 내보내기」 | `touch_export` |
//! | 「뷰어 태블릿 · PDF 내려받음」 | `touch_downloaded` |
//! | 「뷰어 태블릿 · 설정 · 일반」 | `touch_settings` |
//! | 「뷰어 태블릿 · 설정 · 좁은 폭」 | `touch_settings_narrow` |
//! | 「뷰어 태블릿 · 설정 · 정보」 | `touch_settings_about` |
//! | 「뷰어 태블릿 · 메시지 막대 · 좁은 폭」 | `touch_message_narrow` |
//! | 「뷰어 태블릿 · 그리기」 | `touch_draw` |
//! | 「뷰어 태블릿 · 그리기 · 더 보기」 | `touch_draw_more` |
//! | 「뷰어 태블릿 · 그리기 · 막대 메뉴」 | `touch_draw_menu` |
//! | 「뷰어 휴대폰 · 기본 · 세로」 | `phone_portrait` |
//! | 「뷰어 휴대폰 · 기본 · 가로」 | `phone_landscape` |
//! | 「뷰어 휴대폰 · 기본 · Android」 | `phone_android` |
//! | 「뷰어 휴대폰 · 기본 · 더 보기」 | `phone_more` |
//! | 「뷰어 휴대폰 · 슬라이드 목록 서랍」 | `phone_drawer` |
//! | 「뷰어 휴대폰 · 노트 시트」 | `phone_notes_sheet` |
//! | 「뷰어 휴대폰 · 여러 슬라이드」 | `phone_sorter` |
//! | 「뷰어 휴대폰 · 읽기용 보기」 | `phone_reading` |
//! | 「뷰어 휴대폰 · 슬라이드 쇼 · iPhone 가로」 | `phone_show_iphone` |
//! | 「뷰어 휴대폰 · 슬라이드 쇼 · Android 가로」 | `phone_show_android` |
//! | 「뷰어 휴대폰 · 슬라이드 쇼 · 세로」 | `phone_show_upright` |
//! | 「뷰어 휴대폰 · 찾기 · 화상 키보드」 | `phone_find` |
//! | 「뷰어 휴대폰 · PDF로 내보내기」 | `phone_export` |
//! | 「뷰어 휴대폰 · PDF 내려받음」 | `phone_downloaded` |
//! | 「뷰어 휴대폰 · 설정」 | `phone_settings` |
//! | 「뷰어 휴대폰 · 설정 · 일반」 | `phone_settings_general` |
//! | 「뷰어 휴대폰 · 설정 · 정보」 | `phone_settings_about` |
//! | 「뷰어 휴대폰 · 메시지 막대」 | `phone_message` |

use crate::support;
use typecore_look::fit as pseudo;

use std::path::PathBuf;
use typeslides_panels::keys::VIEWER_SLIDE_POSITION;

#[allow(
    clippy::disallowed_types,
    reason = "reads the rectangles a frame draws to find a page's scroll bar; it draws nothing"
)]
use egui::Shape;
use egui::epaint::MarginF32;
use egui::{
    Context, Event, Pos2, Rect, Role, SafeAreaInsets, TouchDeviceId, TouchId, TouchPhase, pos2,
    vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::touch::{finger, tap};
use support::{
    Framed, KITTEST_MARGIN, deck_in, framed, framed_stepping, scratch, settle, viewer_in,
};
use typecore_app::AppCore;
use typecore_app::dispatch::{DispatchCore, Page};
use typecore_app::opening::OpeningCore;
use typecore_commands::CoreCommand;
use typecore_l10n::{Args, Language, Localizer, Message};
use typecore_look::about::AboutInfo;
use typecore_look::form::{InputKind, Metrics, StatusBarSize, WidthClass};
use typecore_look::tokens::backstage::MENU_WIDTH;
use typecore_look::tokens::scroll;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::keys::VIEWER_PDF_DOWNLOADED;
use typeslides_viewer::settings::ToolsBar;
use typeslides_viewer::{View, Viewer, resources};

/// The page sizes of the frames, in points: the tablet held landscape and upright and half of a
/// split screen, under the browser's bars; the iPhone upright and landscape and an Android phone;
/// the screens a show fills.
const TABLET_WIDE: (f32, f32) = (1024.0, 674.0);
const TABLET_UPRIGHT: (f32, f32) = (834.0, 1100.0);
const TABLET_HALF: (f32, f32) = (590.0, 740.0);
const TABLET_SCREEN: (f32, f32) = (1024.0, 768.0);
const TABLET_SCREEN_UPRIGHT: (f32, f32) = (834.0, 1194.0);
const PHONE_UPRIGHT: (f32, f32) = (393.0, 659.0);
const PHONE_WIDE: (f32, f32) = (734.0, 322.0);
const PHONE_SCREEN_WIDE: (f32, f32) = (852.0, 393.0);
const PHONE_SCREEN_UPRIGHT: (f32, f32) = (393.0, 852.0);
const ANDROID: (f32, f32) = (360.0, 696.0);
const ANDROID_SCREEN_WIDE: (f32, f32) = (800.0, 360.0);

/// The size a touch frame's page is drawn at: the page of the board's frame, with the margin
/// kittest leaves, as [`drawn`] takes it.
fn page(frame: &str) -> (f32, f32) {
    support::board::window(frame)
}

fn korean() -> Localizer {
    Localizer::new(Language::Korean, &resources())
}

/// A viewer with touch input showing the test deck copied into `name`'s scratch folder, and
/// the folder.
fn opened(name: &str) -> (Viewer, PathBuf) {
    let dir = scratch(name);
    let deck = deck_in(&dir, "분기 보고");
    let mut v = viewer_in(&dir);
    v.set_about(ABOUT);
    v.set_touch_input(true);
    v.open_path(&deck);
    support::opened(&mut v);
    (v, dir)
}

fn touch_viewer(name: &str) -> Viewer {
    opened(name).0
}

/// [`touch_viewer`] showing the presentation the mockup's frames show.
fn touch_viewer_frame(name: &str) -> Viewer {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    v.set_about(ABOUT);
    v.set_touch_input(true);
    v.open_path(&support::frame_deck(&dir, "분기 보고"));
    support::opened(&mut v);
    // The frames stand on the third slide.
    v.go_to(2);
    v
}

fn drawn(v: Viewer, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut h = framed(v, Language::Korean, size);
    settle(&mut h, |s| &s.viewer);
    h
}

/// The centre of the first node labelled `label` that a press reaches.
fn centre(h: &Harness<'static, Framed>, label: &str) -> Pos2 {
    h.get_all_by_label(label)
        .find(|n| n.accesskit_node().role() != Role::Label)
        .unwrap_or_else(|| panic!("nothing labelled {label} to press"))
        .rect()
        .center()
}

/// The about data an app gives, as small as the page needs.
const ABOUT: AboutInfo = AboutInfo {
    version: "0.1.0-preview.14",
    commit: Some("702c12f"),
    licenses: &[],
    groups: &[],
    texts: &[],
};

fn normal(name: &str, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut h = drawn(touch_viewer(name), size);
    h.snapshot(name);
    h
}

#[test]
fn touch_wide_snapshot() {
    let h = normal("touch_wide", TABLET_WIDE);
    // The wide class keeps the find field and 「열기」's name, and every zoom control.
    assert!(h.query_by_label("열기").is_some());
    h.get_by_role(Role::TextInput);
    h.get_by_role(Role::Slider);
}

#[test]
fn touch_portrait_snapshot() {
    let h = normal("touch_portrait", TABLET_UPRIGHT);
    // The find field is its button; the scale changes with two fingers, no slider.
    assert!(h.query_by_role(Role::TextInput).is_none());
    assert!(h.query_by_role(Role::Slider).is_none());
}

#[test]
fn touch_narrow_snapshot() {
    let h = normal("touch_narrow", TABLET_HALF);
    // The narrow class leaves the language out of the status bar.
    assert!(h.query_by_label("한국어").is_none());
}

#[test]
fn phone_portrait_snapshot() {
    let h = normal("phone_portrait", PHONE_UPRIGHT);
    // The view buttons, 「메모」 and 「PDF로 내보내기」 stand in 「더 보기」.
    assert!(h.query_by_label("더 보기").is_some());
    assert!(h.query_by_label("PDF로 내보내기").is_none());
}

#[test]
fn phone_landscape_snapshot() {
    let h = normal("phone_landscape", PHONE_WIDE);
    // No status bar, strip or notes: the position and 「노트」 stand in the toolbar.
    let position = korean().text_with(
        VIEWER_SLIDE_POSITION,
        &Args::new().number("number", 1.0).number("count", 3.0),
    );
    h.get_by_label(position.as_str());
    assert_eq!(h.get_all_by_label(position.as_str()).count(), 1);
}

#[test]
fn phone_android_snapshot() {
    normal("phone_android", ANDROID);
}

/// A long press on an icon button shows its name under it and runs nothing (viewer.md
/// 「터치 제스처」 어디서나 길게 누르기).
#[test]
fn touch_name_snapshot() {
    let frame = "뷰어 태블릿 · 기본 · 단추 이름";
    let v = touch_viewer_frame("touch_name");
    let mut h = drawn(v, page(frame));
    let at = centre(&h, "현재 슬라이드부터");
    finger(&mut h, at, TouchPhase::Start);
    for _ in 0..4 {
        h.step();
    }
    h.run();
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("touch_name");
    finger(&mut h, at, TouchPhase::End);
    h.run();
    assert_eq!(
        h.state().viewer.view(),
        View::Normal,
        "the long press ran nothing"
    );
}

/// Every target the wide class draws is at least 44 points across both ways (viewer.md
/// 「터치 치수」 터치 목표).
#[test]
fn touch_targets_snapshot() {
    let mut h = drawn(touch_viewer("touch_targets"), TABLET_WIDE);
    let target = Metrics::TOUCH.min_target;
    let mut small = Vec::new();
    for node in h.get_all_by_role(Role::Button) {
        let r = node.rect();
        if r.width() + 0.5 < target || r.height() + 0.5 < target {
            small.push(format!("{:?} {r:?}", node.accesskit_node().label()));
        }
    }
    assert!(small.is_empty(), "targets under 44: {small:#?}");
    h.snapshot("touch_targets");
}

#[test]
fn touch_sorter_snapshot() {
    let mut v = touch_viewer("touch_sorter");
    v.set_view(View::Sorter);
    let mut h = drawn(v, TABLET_UPRIGHT);
    h.snapshot("touch_sorter");
    // One press opens the slide pressed.
    let at = h.get_by_label("2").rect().center();
    tap(&mut h, at);
    assert_eq!(h.state().viewer.view(), View::Normal);
}

fn shown_with_tools(name: &str, view: View, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut v = touch_viewer(name);
    v.set_view(view);
    let mut h = drawn(v, size);
    // A press in the black band under the slide shows the tools for 3 seconds.
    tap(&mut h, pos2(size.0 / 2.0, size.1 - 4.0));
    h
}

#[test]
fn touch_reading_snapshot() {
    let mut h = shown_with_tools("touch_reading", View::Reading, TABLET_SCREEN);
    h.get_by_label("기본");
    h.snapshot("touch_reading");
}

#[test]
fn touch_show_wide_snapshot() {
    let mut h = shown_with_tools("touch_show_wide", View::Show, TABLET_SCREEN);
    h.get_by_label("쇼 마침");
    h.snapshot("touch_show_wide");
}

#[test]
fn touch_show_upright_snapshot() {
    let mut h = shown_with_tools("touch_show_upright", View::Show, TABLET_SCREEN_UPRIGHT);
    h.snapshot("touch_show_upright");
}

#[test]
fn touch_show_pen_snapshot() {
    let mut h = shown_with_tools("touch_show_pen", View::Show, TABLET_SCREEN);
    let at = centre(&h, "펜");
    tap(&mut h, at);
    h.snapshot("touch_show_pen");
}

#[test]
fn touch_show_end_snapshot() {
    let mut v = touch_viewer("touch_show_end");
    // The show tools stand for the first seconds of a show and are not the end screen.
    v.change_settings(|s| s.show_tools = ToolsBar::Never);
    v.set_view(View::Show);
    let mut h = drawn(v, TABLET_SCREEN);
    let ctx = h.ctx.clone();
    // 「다음」 until the show stands past its last slide, at its end screen.
    for _ in 0..12 {
        if h.state().viewer.showing().is_none() {
            break;
        }
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::Next));
        // The next slide comes on once it is drawn.
        support::settle(&mut h, |s| &s.viewer);
    }
    // The show tools the show started with hide after three seconds.
    h.run_steps(16);
    h.get_all_by_label("슬라이드 쇼를 마쳤습니다. 화면을 누르면 끝냅니다.")
        .next()
        .expect("the end screen's words for a touch screen");
    h.snapshot("touch_show_end");
}

/// The find with the on-screen keyboard up: the layout viewport stands taller than the
/// window, the notes fold, and the results stand under the field's popup.
fn find_with_keyboard(
    name: &str,
    size: (f32, f32),
    layout: (f32, f32),
) -> Harness<'static, Framed> {
    let mut v = touch_viewer(name);
    v.set_layout_size(Some(vec2(layout.0, layout.1)));
    v.search("Sales");
    let ctx = Context::default();
    v.run(&ctx, Command::Core(CoreCommand::Find));
    drawn(v, size)
}

#[test]
fn touch_find_keyboard_snapshot() {
    let mut h = find_with_keyboard("touch_find_keyboard", (834.0, 700.0), TABLET_UPRIGHT);
    assert!(
        h.state().viewer.form().portrait(),
        "the keyboard changes no orientation"
    );
    h.snapshot("touch_find_keyboard");
}

#[test]
fn touch_find_wide_keyboard_snapshot() {
    let mut h = find_with_keyboard("touch_find_wide_keyboard", (1024.0, 360.0), TABLET_WIDE);
    h.snapshot("touch_find_wide_keyboard");
}

/// The press that opens the find gives its field the keyboard: the letters typed next stand in
/// it, under its icon on a tablet, under 「더 보기」 where a half screen keeps the find there, and
/// in the phone's find bar.
#[test]
fn letters_typed_after_the_find_button_stand_in_its_field() {
    let find = "슬라이드에서 찾기";
    for size in [TABLET_UPRIGHT, TABLET_HALF, PHONE_UPRIGHT] {
        let mut h = drawn(touch_viewer(&format!("find-typed-{}", size.0)), size);
        assert!(h.query_by_role(Role::TextInput).is_none(), "{size:?}");
        if h.query_by_label(find).is_none() {
            let more = centre(&h, "더 보기");
            tap(&mut h, more);
        }
        let at = centre(&h, find);
        tap(&mut h, at);
        assert!(h.get_by_role(Role::TextInput).is_focused(), "{size:?}");
        h.event(Event::Text("매출".to_owned()));
        h.run();
        let typed = h.get_by_role(Role::TextInput).value();
        assert_eq!(typed.as_deref(), Some("매출"), "{size:?}");
    }
}

/// The web page's dialog of 「PDF로 내보내기」 as frame `frame` draws it: every line where the frame
/// has it, the name of the file's field beside the field. The browser saves the file, so no line
/// names a folder.
fn exporting(name: &str, frame: &str) -> Harness<'static, Framed> {
    let mut v = touch_viewer_frame(name);
    let ctx = Context::default();
    assert!(v.run(&ctx, Command::Core(CoreCommand::ExportPdf)));
    let mut h = drawn(v, page(frame));
    support::board::hold(&mut h, frame, &support::board::Options::new());
    support::board::hold_dialog(&h, frame);
    assert!(h.query_by_label("위치").is_none());
    h
}

#[test]
fn touch_export_snapshot() {
    let frame = "뷰어 태블릿 · PDF로 내보내기";
    let mut h = exporting("touch_export", frame);
    h.snapshot("touch_export");
}

fn downloaded(name: &str, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut v = touch_viewer_frame(name);
    v.tell_download(
        typecore_look::widgets::MessageKind::Info,
        Message::new(
            VIEWER_PDF_DOWNLOADED,
            Args::new().text("file", "분기 보고.pdf"),
        ),
    );
    drawn(v, size)
}

#[test]
fn touch_downloaded_snapshot() {
    let frame = "뷰어 태블릿 · PDF 내려받음";
    let mut h = downloaded("touch_downloaded", page(frame));
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("touch_downloaded");
}

fn settings(name: &str, size: (f32, f32), section: Option<&str>) -> Harness<'static, Framed> {
    let mut v = touch_viewer(name);
    let ctx = Context::default();
    v.run(&ctx, Command::Core(CoreCommand::Options));
    let mut h = drawn(v, size);
    if let Some(section) = section {
        let at = centre(&h, section);
        tap(&mut h, at);
    }
    h
}

#[test]
fn touch_settings_snapshot() {
    let mut h = settings("touch_settings", TABLET_UPRIGHT, None);
    h.snapshot("touch_settings");
}

#[test]
fn touch_settings_narrow_snapshot() {
    let mut h = settings("touch_settings_narrow", TABLET_HALF, Some("슬라이드 쇼"));
    // The page names its way back to the menu.
    h.get_by_label("설정");
    h.snapshot("touch_settings_narrow");
}

#[test]
fn touch_settings_about_snapshot() {
    let mut h = settings("touch_settings_about", TABLET_WIDE, Some("정보"));
    h.snapshot("touch_settings_about");
}

/// The settings the page shows, by name from its top: a row with a value is a group, one without
/// a check box.
fn setting_rows(h: &Harness<'static, Framed>) -> Vec<(String, Rect)> {
    let mut rows: Vec<_> = [Role::Group, Role::CheckBox]
        .into_iter()
        .flat_map(|role| h.query_all_by_role(role))
        .filter_map(|n| Some((n.accesskit_node().label()?, n.rect())))
        .collect();
    rows.sort_by(|(_, a), (_, b)| a.top().total_cmp(&b.top()));
    rows
}

/// A narrow page holds every setting of the wide one, each whole: those past the window's lower
/// edge once the page scrolls to them.
#[test]
fn every_setting_of_a_narrow_page_stands_on_it() {
    for (n, section) in ["일반", "슬라이드 쇼"].into_iter().enumerate() {
        let names = |h: &Harness<'static, Framed>| -> Vec<String> {
            setting_rows(h).into_iter().map(|(name, _)| name).collect()
        };
        let wide = names(&settings(&format!("rows-{n}"), TABLET_WIDE, Some(section)));
        assert!(wide.len() > 3, "{section}: {wide:?}");
        for size in [PHONE_UPRIGHT, TABLET_HALF] {
            let mut h = settings(&format!("rows-{n}-{}", size.0), size, Some(section));
            assert_eq!(names(&h), wide, "{section}, {size:?}");
            let window = h.ctx.content_rect();
            for (place, name) in wide.iter().enumerate() {
                h.query_all_by_label(name)
                    .find(|n| [Role::Group, Role::CheckBox].contains(&n.accesskit_node().role()))
                    .expect("a setting")
                    .scroll_to_me();
                h.run();
                let row = setting_rows(&h)[place].1;
                assert!(
                    window.contains_rect(row),
                    "{name} at {row:?}, {section}, {size:?}"
                );
            }
        }
    }
}

/// Lets the finger that pressed last go, as a host reports it: no pointer is left on the window.
fn let_go(h: &mut Harness<'static, Framed>) {
    h.event(Event::PointerGone);
    h.run();
}

/// The bar of a page that is scrolled, where one is drawn.
fn bar(h: &Harness<'static, Framed>) -> Option<Rect> {
    h.output().shapes.iter().find_map(|s| match &s.shape {
        Shape::Rect(r) if (r.rect.width() - scroll::WIDTH).abs() < 0.1 && r.fill.a() > 0 => {
            Some(r.rect)
        }
        _ => None,
    })
}

/// A value of a narrow page is as wide as its row, so the page's bar stands over its end: a finger
/// presses the value there, and sees the bar only while it pushes the page (viewer.md 「포인터
/// 없이」). A pointer has its bar at rest.
#[test]
fn a_finger_opens_the_list_under_the_bar_of_a_settings_page() {
    let mut h = settings("bar-list", PHONE_UPRIGHT, Some("일반"));
    let_go(&mut h);
    assert_eq!(bar(&h), None, "at rest");
    // The value of 「표시 언어」, the page's first.
    let value = |h: &Harness<'static, Framed>| {
        let mut values = h.get_all_by_role(Role::ComboBox);
        values.next().expect("a value to choose").rect()
    };
    let list = |h: &Harness<'static, Framed>| h.query_by_label("English").is_some();
    let place = value(&h);
    let arrow = pos2(
        place.right() - scroll::MARGIN - scroll::WIDTH / 2.0,
        place.center().y,
    );
    assert!(!list(&h));
    finger(&mut h, arrow, TouchPhase::Start);
    h.step();
    assert_eq!(bar(&h), None, "under a finger that presses");
    finger(&mut h, arrow, TouchPhase::End);
    let_go(&mut h);
    assert!(list(&h), "a press at {arrow:?} opens the list of {place:?}");
    assert_eq!(value(&h), place, "the page stands still");

    let mut h = settings("bar-push", PHONE_UPRIGHT, Some("일반"));
    let_go(&mut h);
    let from = value(&h);
    finger(&mut h, arrow, TouchPhase::Start);
    h.step();
    for step in 1..=4 {
        let at = arrow - vec2(0.0, 12.0 * step as f32);
        finger(&mut h, at, TouchPhase::Move);
        h.step();
    }
    // The tree says one frame later where the page stands.
    h.step();
    let pushed = value(&h);
    assert!(
        (from.top() - pushed.top() - 48.0).abs() < 1.0,
        "the page follows the finger from {from:?} to {pushed:?}"
    );
    let drawn = bar(&h).expect("the bar of a page that is pushed");
    finger(&mut h, arrow - vec2(0.0, 48.0), TouchPhase::End);
    let_go(&mut h);
    assert_eq!(bar(&h), None, "at rest again");

    // The window goes over to a pointer: its next frame draws the bar at rest.
    h.state_mut().viewer.set_touch_input(false);
    h.step();
    let rest = bar(&h).expect("a pointer's bar at rest");
    assert_eq!(rest.width(), drawn.width());
    h.state_mut().viewer.set_touch_input(true);
    h.step();
    assert_eq!(bar(&h), None, "and back to the finger");
}

/// The licences stand alone in the narrow layout, as its settings pages do, from the window's own
/// margin: the path over them leads back. A wide window keeps the settings' menu beside them.
#[test]
fn a_narrow_licences_page_has_no_menu_beside_it() {
    for size in [PHONE_UPRIGHT, TABLET_HALF, TABLET_WIDE] {
        let mut v = touch_viewer(&format!("licences-{}", size.0));
        v.open_page(Page::Licenses);
        let mut h = drawn(v, size);
        let narrow = size != TABLET_WIDE;
        assert_eq!(h.query_by_label("돌아가기").is_none(), narrow, "{size:?}");
        let back = h.get_by_role_and_label(Role::Link, "정보").rect();
        let kept = back.left() - h.ctx.content_rect().left();
        assert_eq!(kept < MENU_WIDTH, narrow, "{size:?}: {back:?}");
        tap(&mut h, back.center());
        let path = h.query_by_role_and_label(Role::Link, "정보");
        assert!(path.is_none(), "{size:?}: the path leads back to 「정보」");
    }
}

fn refused(name: &str, size: (f32, f32)) -> Harness<'static, Framed> {
    let (mut v, dir) = opened(name);
    let bad = dir.join("깨진 파일.pptx");
    std::fs::write(&bad, b"not a package").unwrap();
    v.open_path(&bad);
    support::opened(&mut v);
    drawn(v, size)
}

#[test]
fn touch_message_narrow_snapshot() {
    let mut h = refused("touch_message_narrow", TABLET_HALF);
    h.snapshot("touch_message_narrow");
}

#[test]
fn phone_more_snapshot() {
    let mut h = drawn(touch_viewer("phone_more"), PHONE_UPRIGHT);
    let at = centre(&h, "더 보기");
    tap(&mut h, at);
    h.get_by_label("PDF로 내보내기");
    h.snapshot("phone_more");
}

#[test]
fn phone_drawer_snapshot() {
    let mut h = drawn(touch_viewer("phone_drawer"), PHONE_WIDE);
    let position = korean().text_with(
        VIEWER_SLIDE_POSITION,
        &Args::new().number("number", 1.0).number("count", 3.0),
    );
    let at = centre(&h, position.as_str());
    // The drawer's previews are drawn as it opens: the frames wait for them.
    finger(&mut h, at, TouchPhase::Start);
    h.step();
    finger(&mut h, at, TouchPhase::End);
    settle(&mut h, |s| &s.viewer);
    h.snapshot("phone_drawer");
    // A preview pressed goes to its slide and closes the drawer.
    let at = h
        .get_all_by_label_contains("2")
        .last()
        .unwrap()
        .rect()
        .center();
    tap(&mut h, at);
    assert_eq!(h.state().viewer.slide(), 1);
}

#[test]
fn phone_notes_sheet_snapshot() {
    let mut h = drawn(touch_viewer("phone_notes_sheet"), PHONE_WIDE);
    let at = centre(&h, "노트");
    tap(&mut h, at);
    h.snapshot("phone_notes_sheet");
}

#[test]
fn phone_sorter_snapshot() {
    let mut v = touch_viewer("phone_sorter");
    v.set_view(View::Sorter);
    let mut h = drawn(v, PHONE_UPRIGHT);
    h.snapshot("phone_sorter");
}

#[test]
fn phone_reading_snapshot() {
    let mut h = shown_with_tools("phone_reading", View::Reading, PHONE_SCREEN_WIDE);
    h.snapshot("phone_reading");
}

#[test]
fn phone_show_iphone_snapshot() {
    let mut h = shown_with_tools("phone_show_iphone", View::Show, PHONE_WIDE);
    h.snapshot("phone_show_iphone");
}

#[test]
fn phone_show_android_snapshot() {
    let mut h = shown_with_tools("phone_show_android", View::Show, ANDROID_SCREEN_WIDE);
    h.snapshot("phone_show_android");
}

#[test]
fn phone_show_upright_snapshot() {
    let mut h = shown_with_tools("phone_show_upright", View::Show, PHONE_SCREEN_UPRIGHT);
    // Two rows: 「쇼 마침」 · 「이전」 · 「다음」 over the rest.
    let next = h.get_by_label("다음").rect();
    // The show tools bar's 「펜」: of the two pens (the ink tools bar has one), the lower.
    let pen = h
        .query_all_by_label("펜")
        .map(|n| n.rect())
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the show tools bar's pen");
    // The rows' 44 point targets stand edge to edge.
    assert!(pen.top() >= next.bottom() - 0.5, "{next:?} {pen:?}");
    h.snapshot("phone_show_upright");
}

#[test]
fn phone_find_snapshot() {
    let mut v = touch_viewer("phone_find");
    v.set_layout_size(Some(vec2(PHONE_UPRIGHT.0, PHONE_UPRIGHT.1)));
    let ctx = Context::default();
    v.run(&ctx, Command::Core(CoreCommand::Find));
    v.search("Sales");
    let mut h = drawn(v, (393.0, 380.0));
    h.get_by_label("닫기");
    h.snapshot("phone_find");
    let at = centre(&h, "닫기");
    tap(&mut h, at);
    assert!(
        h.query_by_label("닫기").is_none(),
        "「닫기」 gives the toolbar back"
    );
}

#[test]
fn phone_export_snapshot() {
    let frame = "뷰어 휴대폰 · PDF로 내보내기";
    let mut h = exporting("phone_export", frame);
    h.snapshot("phone_export");
}

#[test]
fn phone_downloaded_snapshot() {
    let frame = "뷰어 휴대폰 · PDF 내려받음";
    let mut h = downloaded("phone_downloaded", page(frame));
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("phone_downloaded");
}

#[test]
fn phone_settings_snapshot() {
    let mut h = settings("phone_settings", PHONE_UPRIGHT, None);
    centre(&h, "일반");
    h.snapshot("phone_settings");
}

#[test]
fn phone_settings_general_snapshot() {
    let mut h = settings("phone_settings_general", PHONE_UPRIGHT, Some("일반"));
    h.snapshot("phone_settings_general");
}

/// The path names the page; the logo begins it, and the app's name stands under the logo.
#[test]
fn phone_settings_about_snapshot() {
    let mut h = settings("phone_settings_about", PHONE_UPRIGHT, Some("정보"));
    assert_eq!(
        h.query_all_by_label("정보").count(),
        1,
        "the path alone names the page"
    );
    let path = h.get_by_role_and_label(Role::Link, "설정").rect();
    let logo = h.get_by_role(Role::Image).rect();
    let kept = logo.top() - path.bottom();
    assert!((kept - 10.0).abs() < 0.6, "{logo:?} under {path:?}");
    let_go(&mut h);
    h.snapshot("phone_settings_about");
}

/// Where there is room the title stays: a tablet's half screen has no frame without it.
#[test]
fn a_tablets_about_page_keeps_its_title() {
    for size in [TABLET_HALF, TABLET_WIDE] {
        let h = settings(&format!("about-{}", size.0), size, Some("정보"));
        assert_eq!(h.query_all_by_label("정보").count(), 2, "{size:?}");
    }
}

#[test]
fn phone_message_snapshot() {
    let mut h = refused("phone_message", PHONE_UPRIGHT);
    h.snapshot("phone_message");
}

/// The form follows the window: the class by its width, the phone by its short side, the
/// orientation by its sides.
#[test]
fn each_page_size_is_its_class() {
    let cases = [
        (TABLET_WIDE, WidthClass::Wide, false, false),
        (TABLET_UPRIGHT, WidthClass::Regular, false, true),
        (TABLET_HALF, WidthClass::Narrow, false, true),
        (PHONE_UPRIGHT, WidthClass::Narrow, true, true),
        (PHONE_WIDE, WidthClass::Regular, true, false),
    ];
    for (size, width, phone, portrait) in cases {
        let h = drawn(touch_viewer(&format!("class-{}", size.0)), size);
        let form = h.state().viewer.form();
        assert_eq!(
            (form.width, form.phone, form.portrait(), form.touch()),
            (width, phone, portrait, true),
            "{size:?}"
        );
    }
}

/// The touch layouts fit in the pseudo language, Korean and English: the normal view of each
/// class, its toolbar's steps and its status bar.
#[test]
fn every_touch_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for (n, size) in [
            TABLET_WIDE,
            TABLET_UPRIGHT,
            TABLET_HALF,
            PHONE_UPRIGHT,
            PHONE_WIDE,
        ]
        .into_iter()
        .enumerate()
        {
            let mut v = touch_viewer(&format!("fits-{language:?}-{n}"));
            v.set_language(language);
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            let mut h = framed(v, language, size);
            settle(&mut h, |s| &s.viewer);
            // Without a strip every text stands whole; the strip scrolls across: a preview past its end stands clipped by its scroll
            // area, as a list's row past its lower edge does.
            let strip = h.state().viewer.form().narrow() || size.1 > size.0;
            if !strip {
                pseudo::assert_fits(
                    h.output(),
                    screen,
                    &format!("normal {size:?}, {language:?}"),
                );
                continue;
            }
            let found: Vec<_> = pseudo::findings(h.output(), screen)
                .into_iter()
                .filter(|f| {
                    let scrolled = matches!(f.cut, pseudo::Cut::Clipped | pseudo::Cut::OffScreen)
                        && !f.clip.expand(1.0).contains_rect(f.at);
                    !(strip && scrolled && f.clip.width() < size.0)
                })
                .collect();
            assert!(
                found.is_empty(),
                "normal {size:?}, {language:?}: {found:#?}"
            );
        }
    });
}

/// The gestures run their commands through the gesture table (viewer.md 「터치 제스처」): a
/// double press on the slide fits it again, two fingers spread zoom it in proportion, a swipe
/// left turns to the next slide.
#[test]
fn the_slide_area_answers_the_gesture_table() {
    // Frames 50 ms apart: a double press's two presses stand within 0.3 seconds.
    let mut h = framed_stepping(
        touch_viewer("touch-gestures"),
        Language::Korean,
        TABLET_WIDE,
        0.05,
    );
    settle(&mut h, |s| &s.viewer);
    let centre = pos2(252.0 + (TABLET_WIDE.0 - 252.0) / 2.0, 300.0);
    // Two fingers spread: the scale grows with their distance.
    let fitted = h.state().viewer.canvas().zoom;
    let fingers = |h: &mut Harness<'static, Framed>, a: f32, phase: TouchPhase| {
        for (id, dx) in [(1, -a), (2, a)] {
            h.input_mut().events.push(Event::Touch {
                device_id: TouchDeviceId(1),
                id: TouchId(id),
                phase,
                pos: centre + vec2(dx, 0.0),
                force: None,
            });
        }
        // A browser moves the pointer to the touches' middle, which egui starts a gesture at.
        h.input_mut().events.push(Event::PointerMoved(centre));
        h.step();
    };
    fingers(&mut h, 40.0, TouchPhase::Start);
    for a in [60.0, 80.0, 100.0, 120.0] {
        fingers(&mut h, a, TouchPhase::Move);
    }
    fingers(&mut h, 120.0, TouchPhase::End);
    h.run();
    assert_ne!(
        h.state().viewer.canvas().zoom,
        fitted,
        "two fingers spread zoom the slide"
    );
    // A double press fits it again.
    for _ in 0..2 {
        finger(&mut h, centre, TouchPhase::Start);
        h.step();
        finger(&mut h, centre, TouchPhase::End);
        h.step();
    }
    h.run();
    assert_eq!(
        h.state().viewer.canvas().zoom,
        fitted,
        "a double press fits the slide"
    );
    // A swipe left: the next slide.
    finger(&mut h, centre, TouchPhase::Start);
    h.step();
    finger(&mut h, centre + vec2(-120.0, 0.0), TouchPhase::Move);
    h.step();
    finger(&mut h, centre + vec2(-120.0, 0.0), TouchPhase::End);
    h.run();
    assert_eq!(
        h.state().viewer.slide(),
        1,
        "a swipe left turns to the next slide"
    );
}

/// Where the content of the window's foot stands in a `size` harness whose bottom `below`
/// points are the safe area: kittest's margin or the inset, whichever reaches further.
fn foot(size: (f32, f32), below: f32) -> f32 {
    size.1 - below.max(KITTEST_MARGIN)
}

/// The buttons of the status bar at the foot of a `size` harness whose bottom `below` points
/// are the safe area, with their centres' heights.
fn status_buttons(
    h: &Harness<'static, Framed>,
    size: (f32, f32),
    below: f32,
) -> Vec<(String, f32)> {
    let bar = h.state().viewer.form().metrics().status_height;
    let top = foot(size, below) - bar;
    h.query_all_by_role(Role::Button)
        .chain(h.query_all_by_role(Role::Slider))
        .filter(|n| n.rect().center().y > top)
        .map(|n| {
            let label = n.accesskit_node().label().unwrap_or_default().to_owned();
            (label, n.rect().center().y)
        })
        .collect()
}

/// Asserts that `buttons` share one centre line, within a point of the bar's `centre` (the
/// line above the bar takes its top point).
fn assert_one_line(buttons: &[(String, f32)], centre: f32, what: &str) {
    let ys = buttons.iter().map(|(_, y)| *y);
    let (low, high) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
    assert!(
        high - low <= 0.5,
        "{what}: the buttons stand on different lines: {buttons:?}"
    );
    assert!(
        (low - centre).abs() <= 1.0,
        "{what}: the buttons' line {low} is off the bar's centre {centre}: {buttons:?}"
    );
}

/// Every button of the touch status bar stands on the bar's centre line: 「노트」, the view
/// buttons, the zoom's signs and slider and 「창에 맞춤」 (viewer.md 「너비 등급과 터치 배치」
/// 상태 표시줄), at every height the setting gives.
#[test]
fn the_touch_status_bar_stands_on_one_centre_line() {
    for (size, height) in [
        (TABLET_WIDE, StatusBarSize::Standard),
        (TABLET_UPRIGHT, StatusBarSize::Standard),
        (TABLET_WIDE, StatusBarSize::Compact),
        (TABLET_WIDE, StatusBarSize::Large),
    ] {
        let mut v = touch_viewer(&format!("touch_status_line_{}_{height:?}", size.1));
        v.change_settings(|s| s.status_bar = height);
        let h = drawn(v, size);
        let bar = h.state().viewer.form().metrics().status_height;
        assert_eq!(bar, height.height(InputKind::Touch));
        let centre = foot(size, 0.0) - bar / 2.0;
        let buttons = status_buttons(&h, size, 0.0);
        assert!(
            buttons.len() >= 6,
            "{size:?} {height:?}: the bar's buttons {buttons:?}"
        );
        assert_one_line(&buttons, centre, &format!("{size:?} {height:?}"));
    }
}

/// With an iPad's home indicator under the page (a 20 point safe area at its foot, the band the
/// mockup's tablet frames draw under the page), the status bar keeps its buttons above the
/// inset on its centre line (viewer.md 「너비 등급과 터치 배치」 웹 페이지); the web lane's
/// `web/touch-status-bar` reads the bar's colour in the band, which kittest's picture, cut to
/// the content rect, leaves out.
#[test]
fn the_touch_status_bar_keeps_its_buttons_out_of_the_safe_area() {
    const BELOW: f32 = 20.0;
    let size = (TABLET_WIDE.0, TABLET_WIDE.1 + BELOW);
    let mut h = framed(touch_viewer("touch_status_safe"), Language::Korean, size);
    h.input_mut().safe_area_insets = Some(SafeAreaInsets(MarginF32 {
        bottom: BELOW,
        ..MarginF32::ZERO
    }));
    settle(&mut h, |s| &s.viewer);
    let bar = h.state().viewer.form().metrics().status_height;
    let centre = foot(size, BELOW) - bar / 2.0;
    let buttons = status_buttons(&h, size, BELOW);
    assert!(buttons.len() >= 6, "the bar's buttons {buttons:?}");
    assert_one_line(&buttons, centre, "a 20 point safe area");
}

/// A viewer with touch input over the frames' presentation as a PPTX file, which ink is kept
/// in, with the ink bars open.
fn touch_drawing(name: &str, frame: &str) -> Harness<'static, Framed> {
    touch_drawing_in(name, support::board::window(frame))
}

fn touch_drawing_in(name: &str, size: (f32, f32)) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    v.set_about(ABOUT);
    v.set_touch_input(true);
    v.open_path(&support::frame_pptx_in(&dir, "분기 보고.pptx"));
    support::opened(&mut v);
    v.go_to(2);
    let mut h = drawn(v, size);
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::Draw))
    );
    h.run();
    h
}

#[test]
fn touch_draw_snapshot() {
    let frame = "뷰어 태블릿 · 그리기";
    let mut h = touch_drawing("touch_draw", frame);
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("touch_draw");
}

/// The ink bar on the split screen's 590 points, which it does not fill in one line: its 「더 보기」
/// holds five commands. The screen is as wide as the page (the viewer reads its class from it).
#[test]
fn touch_draw_more_snapshot() {
    let frame = "뷰어 태블릿 · 그리기 · 더 보기";
    let mut h = touch_drawing_in("touch_draw_more", support::board::screen(frame));
    let more = h
        .query_all_by_label("더 보기")
        .last()
        .expect("the ink bar's 「더 보기」")
        .rect()
        .center();
    tap(&mut h, more);
    h.run();
    let options = support::board::Options::new().page_as_screen();
    support::board::hold(&mut h, frame, &options);
    h.snapshot("touch_draw_more");
}

#[test]
fn touch_draw_menu_snapshot() {
    let frame = "뷰어 태블릿 · 그리기 · 막대 메뉴";
    let mut h = touch_drawing("touch_draw_menu", frame);
    let grip = centre(&h, "막대 메뉴");
    support::touch::long_press(&mut h, grip);
    h.run();
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("touch_draw_menu");
}
