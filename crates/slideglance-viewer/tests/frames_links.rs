//! The slide show's link dialogs of the mockup's 「뷰어」 group: a shape of the deck's first slide
//! carries a link, the show presses it, and the dialog the link asks for is held to its frame.
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 슬라이드 쇼 · 파일 링크 확인」 | `links_file` |
//! | 「뷰어 · 슬라이드 쇼 · 다른 프레젠테이션 링크 확인」 | `links_presentation` |
//! | 「뷰어 · 슬라이드 쇼 · 프로그램 링크」 | `links_program` |
//! | 「뷰어 · 슬라이드 쇼 · 매크로 링크」 | `links_macro` |
//! | 「뷰어 · 슬라이드 쇼 · 개체 동작 링크」 | `links_verb` |
//! | 「뷰어 · 슬라이드 쇼 · 링크 대상 없음」 | `links_missing` |
//! | 「뷰어 · 슬라이드 쇼 · 열지 않는 파일」 | `links_kind` |
//! | 「뷰어 · 슬라이드 쇼 · 열지 않는 위치」 | `links_remote` |
//! | 「뷰어 · 슬라이드 쇼 · 연결된 프레젠테이션 열 수 없음」 | `links_unreadable` |
//! | 「뷰어 · 슬라이드 쇼 · 연결된 쇼 깊이」 | `links_depth` |

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Event, Modifiers, PointerButton, Role, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::AppCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::refusal::RefusalCore;
use slideglance_viewer::{DESKTOP_READ_LIMITS, View, Viewer};
use support::board::{Options, window};
use support::link_deck::link_package;
use support::{Framed, common, framed, scratch, settle, viewer_in};
use typecore_l10n::Language;
use typecore_package::deferred::PackageOrigin;

/// The package whose link is `action` with `target` as its relationship's target, when it has one.
fn package(action: &str, target: Option<&str>) -> Vec<u8> {
    match target {
        Some(target) => link_package(
            &format!(r#"r:id="rIdLink" action="{action}""#),
            Some(&format!(
                r#"<Relationship Id="rIdLink" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{target}" TargetMode="External"/>"#
            )),
        ),
        None => link_package(&format!(r#"action="{action}""#), None),
    }
}

/// The show of `package` on the frame's display with the link pressed.
fn pressed(package: Vec<u8>, frame: &str) -> Harness<'static, Framed> {
    pressed_in(package, frame, Language::Korean)
}

/// [`pressed`] in `language`.
fn pressed_in(package: Vec<u8>, frame: &str, language: Language) -> Harness<'static, Framed> {
    let mut viewer = Viewer::default();
    viewer.open_pptx(
        PackageOrigin::Memory(package.into()),
        &DESKTOP_READ_LIMITS,
        Some(common::app_fonts()),
    );
    viewer.go_to(0);
    viewer.set_view(View::Show);
    let (w, h) = window(frame);
    let mut h = framed(viewer, language, (w, h));
    settle(&mut h, |s| &s.viewer);
    let at = pos2(w / 2.0, h.ctx.content_rect().height() / 2.0);
    h.event(Event::PointerMoved(at));
    h.step();
    for down in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: down,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
    h
}

fn held(mut h: Harness<'static, Framed>, frame: &str, snapshot: &str) {
    support::board::hold(&mut h, frame, &Options::new());
    h.snapshot(snapshot);
}

const DOCS: &str = "/Users/kim/Documents/분기 보고";

#[test]
fn a_file_link_asks_before_it_opens() {
    let frame = "뷰어 · 슬라이드 쇼 · 파일 링크 확인";
    let target = format!("{DOCS}/분기 실적.xlsx");
    let h = pressed(package("ppaction://hlinkfile", Some(&target)), frame);
    h.get_by_role_and_label(Role::Dialog, "파일을 여시겠습니까?");
    held(h, frame, "links_file");
}

/// A presentation the show does not play (a template) is asked about; a `pptx` plays unasked
/// (rules_linked_show).
#[test]
fn a_link_to_another_presentation_asks_before_it_opens() {
    let frame = "뷰어 · 슬라이드 쇼 · 다른 프레젠테이션 링크 확인";
    let target = format!("{DOCS}/연간 계획.potx");
    let h = pressed(
        package("ppaction://hlinkpres?slideindex=2", Some(&target)),
        frame,
    );
    h.get_by_role_and_label(Role::Dialog, "프레젠테이션을 여시겠습니까?");
    held(h, frame, "links_presentation");
}

#[test]
fn a_program_link_is_told_and_not_run() {
    let frame = "뷰어 · 슬라이드 쇼 · 프로그램 링크";
    let h = pressed(
        package("ppaction://program", Some("/Applications/계산기.app")),
        frame,
    );
    h.get_by_role_and_label(Role::Dialog, "프로그램을 실행하지 않습니다");
    held(h, frame, "links_program");
}

#[test]
fn a_macro_link_is_told_and_not_run() {
    let frame = "뷰어 · 슬라이드 쇼 · 매크로 링크";
    let h = pressed(
        package("ppaction://macro?name=Module1.ShowTotals", None),
        frame,
    );
    h.get_by_role_and_label(Role::Dialog, "매크로를 실행하지 않습니다");
    held(h, frame, "links_macro");
}

#[test]
fn an_object_action_link_is_told_and_not_run() {
    let frame = "뷰어 · 슬라이드 쇼 · 개체 동작 링크";
    let h = pressed(package("ppaction://ole?verb=1", None), frame);
    h.get_by_role_and_label(Role::Dialog, "개체 동작을 실행하지 않습니다");
    held(h, frame, "links_verb");
}

#[test]
fn a_file_that_is_not_there_is_told_after_the_question() {
    let frame = "뷰어 · 슬라이드 쇼 · 링크 대상 없음";
    let target = format!("{DOCS}/분기 실적.xlsx");
    let mut h = pressed(package("ppaction://hlinkfile", Some(&target)), frame);
    h.get_by_label("열기").click();
    h.run();
    h.get_by_role_and_label(Role::Dialog, "파일을 찾을 수 없습니다");
    held(h, frame, "links_missing");
}

#[test]
fn a_file_of_a_kind_links_do_not_open_is_told() {
    let frame = "뷰어 · 슬라이드 쇼 · 열지 않는 파일";
    let target = "/Users/kim/Documents/집계.xlsm";
    let h = pressed(package("ppaction://hlinkfile", Some(target)), frame);
    h.get_by_role_and_label(Role::Dialog, "파일을 열지 않습니다");
    held(h, frame, "links_kind");
}

#[test]
fn a_file_on_another_computer_is_told() {
    let frame = "뷰어 · 슬라이드 쇼 · 열지 않는 위치";
    let h = pressed(
        package("ppaction://hlinkfile", Some("//서버/공유/보고.docx")),
        frame,
    );
    h.get_by_role_and_label(Role::Dialog, "이 위치는 열지 않습니다");
    held(h, frame, "links_remote");
}

/// The show of `dir`/deck.pptx, whose first slide links `target` as a file, on the frame's
/// display; the link is pressed `presses` times, each linked presentation read before the next.
fn linked_pressed(
    dir: &Path,
    target: &str,
    presses: usize,
    frame: &str,
) -> Harness<'static, Framed> {
    let file = dir.join("deck.pptx");
    std::fs::write(&file, package("ppaction://hlinkfile", Some(target))).unwrap();
    let mut viewer = viewer_in(dir);
    viewer.open_path(&file);
    support::opened(&mut viewer);
    viewer.go_to(0);
    viewer.set_view(View::Show);
    let (w, h) = window(frame);
    let mut h = framed(viewer, Language::Korean, (w, h));
    settle(&mut h, |s| &s.viewer);
    let at = pos2(w / 2.0, h.ctx.content_rect().height() / 2.0);
    for _ in 0..presses {
        h.event(Event::PointerMoved(at));
        h.step();
        for down in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: down,
                modifiers: Modifiers::NONE,
            });
            h.step();
        }
        let ctx = h.ctx.clone();
        let end = Instant::now() + Duration::from_secs(120);
        while h.state().viewer.linked_reading() {
            assert!(Instant::now() < end, "never read");
            h.state_mut().viewer.logic(&ctx);
            sleep(Duration::from_millis(10));
        }
        settle(&mut h, |s| &s.viewer);
    }
    h
}

#[test]
fn a_linked_presentation_that_cannot_be_read_is_told() {
    let frame = "뷰어 · 슬라이드 쇼 · 연결된 프레젠테이션 열 수 없음";
    let dir = std::fs::canonicalize(scratch("frames-links-unreadable")).unwrap();
    std::fs::write(dir.join("연간 계획.pptx"), b"not a package").unwrap();
    let h = linked_pressed(&dir, "연간 계획.pptx", 1, frame);
    h.get_by_role_and_label(Role::Dialog, "프레젠테이션을 열 수 없습니다");
    held(h, frame, "links_unreadable");
}

#[test]
fn a_link_past_the_deepest_linked_show_is_told() {
    let frame = "뷰어 · 슬라이드 쇼 · 연결된 쇼 깊이";
    let dir = std::fs::canonicalize(scratch("frames-links-depth")).unwrap();
    for (name, next) in [
        ("a.pptx", "b.pptx"),
        ("b.pptx", "c.pptx"),
        ("c.pptx", "a.pptx"),
    ] {
        std::fs::write(dir.join(name), package("ppaction://hlinkfile", Some(next))).unwrap();
    }
    let h = linked_pressed(&dir, "a.pptx", 3, frame);
    h.get_by_role_and_label(Role::Dialog, "프레젠테이션을 더 열 수 없습니다");
    held(h, frame, "links_depth");
}

/// The link dialogs fit the display in the pseudo language, Korean and English: no text is cut or
/// leaves the screen.
#[test]
fn every_link_dialog_fits_in_every_language() {
    let frame = "뷰어 · 슬라이드 쇼 · 파일 링크 확인";
    let (w, h) = window(frame);
    let screen = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(w, h));
    let target = format!("{DOCS}/분기 실적.xlsx");
    pseudo::every_language(|language| {
        for (action, target) in [
            ("ppaction://hlinkfile", Some(target.as_str())),
            ("ppaction://program", Some("/Applications/계산기.app")),
            ("ppaction://macro?name=Module1.ShowTotals", None),
        ] {
            let h = pressed_in(package(action, target), frame, language);
            pseudo::assert_fits(h.output(), screen, &format!("{action}, {language:?}"));
        }
    });
}
