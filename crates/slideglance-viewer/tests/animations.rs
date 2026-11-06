//! The animation display of the normal view (viewer.md 「보기」 애니메이션 표시) over the motion
//! deck's slide 2, which has two click steps: the shape `a` fades in on the first, `b` flies in
//! on the second. The tags on the slide and the pane's rows come from the slide's own timing, a
//! row pressed selects its shape and a shape selected lights its row.
#![cfg(not(target_arch = "wasm32"))]

#[path = "../../slideglance-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_doc::ENTRY;
use slideglance_l10n::Language;
use slideglance_session::Session;
use slideglance_viewer::commands::Command;
use slideglance_viewer::{Viewer, resources};
use std::path::PathBuf;
use support::motion::MotionDeck;
use support::{Framed, common, framed, scratch, settle};

fn viewer_on(name: &str, slide: usize) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let root = MotionDeck::default().write(&dir, "motion");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let mut v = Viewer::new(Session::view_files(files, ENTRY, Some(common::app_fonts())));
    support::opened(&mut v);
    v.go_to(slide);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    h
}

fn run(h: &mut Harness<'static, Framed>, command: Command) -> bool {
    let ctx = h.ctx.clone();
    let ran = h.state_mut().viewer.run(&ctx, command);
    h.run();
    settle(h, |s| &s.viewer);
    ran
}

#[test]
fn the_display_is_off_until_the_command_turns_it_on() {
    let mut h = viewer_on("animations-off", 1);
    assert!(!h.state().viewer.animations_open());
    assert!(
        h.query_all_by_label_contains("애니메이션 1단계")
            .next()
            .is_none()
    );
    assert!(run(&mut h, Command::Animations));
    assert!(h.state().viewer.animations_open());
    h.get_by_label("애니메이션 창 닫기");
    assert!(run(&mut h, Command::Animations));
    assert!(!h.state().viewer.animations_open());
}

#[test]
fn the_shapes_of_two_click_steps_carry_a_tag_each_and_the_pane_lists_the_effects_in_order() {
    let mut h = viewer_on("animations-tags", 1);
    assert!(run(&mut h, Command::Animations));
    // One tag a shape, named by its step and shape.
    h.get_by_label_contains("애니메이션 1단계");
    h.get_by_label_contains("애니메이션 2단계");
    // The pane's rows, in sequence order.
    let rows: Vec<String> = h
        .query_all_by_label_contains("번째 효과")
        .map(|n| n.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].starts_with("1번째 효과"), "{rows:?}");
    assert!(rows[1].starts_with("2번째 효과"), "{rows:?}");
    assert!(
        rows[0].contains("클릭할 때") && rows[0].contains("나타내기"),
        "{rows:?}"
    );
}

#[test]
fn a_slide_without_animations_says_so_and_carries_no_tag() {
    let mut h = viewer_on("animations-none", 0);
    assert!(run(&mut h, Command::Animations));
    h.get_by_label("이 슬라이드에는 애니메이션이 없습니다.");
    assert!(
        h.query_all_by_label_contains("애니메이션 1단계")
            .next()
            .is_none()
    );
}

#[test]
fn a_row_pressed_selects_its_shape_and_a_selected_shape_lights_its_row() {
    let mut h = viewer_on("animations-select", 1);
    assert!(run(&mut h, Command::Animations));
    let selected = |h: &Harness<'static, Framed>| {
        h.query_all_by_label_contains("번째 효과")
            .map(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
            .collect::<Vec<_>>()
    };
    assert_eq!(selected(&h), vec![false, false]);
    h.query_all_by_label_contains("번째 효과")
        .nth(1)
        .expect("the second row")
        .click();
    h.run();
    settle(&mut h, |s| &s.viewer);
    assert_eq!(selected(&h), vec![false, true]);
    // The tag of the other shape selects that one.
    h.get_by_label_contains("애니메이션 1단계").click();
    h.run();
    settle(&mut h, |s| &s.viewer);
    assert_eq!(selected(&h), vec![true, false]);
}

#[test]
fn every_animation_text_is_in_both_languages() {
    let _ = resources();
    for language in [Language::Korean, Language::English] {
        let l10n = slideglance_l10n::Localizer::new(language, &resources());
        for key in [
            slideglance_viewer::keys::VIEWER_COMMAND_ANIMATIONS,
            slideglance_viewer::keys::VIEWER_ANIMATIONS_PANE_NAME,
            slideglance_viewer::keys::VIEWER_ANIMATIONS_PLAY_ALL,
            slideglance_viewer::keys::VIEWER_ANIMATIONS_CLOSE,
            slideglance_viewer::keys::VIEWER_ANIMATIONS_EMPTY,
            slideglance_viewer::keys::VIEWER_ANIMATIONS_TAG_AUTO,
            slideglance_viewer::keys::VIEWER_SETTINGS_OPEN_ANIMATIONS,
        ] {
            let text = l10n.text(key);
            assert!(!text.as_str().is_empty(), "{language:?}");
        }
    }
}

/// The mockup's presentation with four animated shapes on its third slide (the frame
/// 「뷰어 · 애니메이션 표시」): the title appears on the first click and the key figures fly in
/// with it, the chart wipes in on the second and the note exits after it.
/// A viewer over [`animated_frame_deck`] in `dir`, opened by its path, drawing the title bar
/// under the macOS window buttons as the frames do.
fn opened_deck(dir: &std::path::Path) -> Viewer {
    let root = animated_frame_deck(dir);
    let mut v = support::viewer_in(dir);
    v.open_path(&root);
    support::opened(&mut v);
    v.draw_title_bar(slideglance_look::tokens::window::WINDOW_BUTTONS_WIDTH);
    v
}

fn animated_frame_deck(dir: &std::path::Path) -> PathBuf {
    let root = support::frame_deck(dir, "분기 보고");
    let file = root.join("slides/slide3.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    let source = source
        .replace(
            "import { Comment, Notes, P, Slide, Title }",
            "import { Animate, Appear, Comment, FadeOut, FlyIn, Notes, P, Slide, TextBox, Title, Wipe }",
        )
        .replace(
            "<Title>분기 핵심 지표</Title>",
            "<Title key=\"제목\">분기 핵심 지표</Title>\n      <TextBox key=\"핵심 지표\" frame={{ x: \"2cm\", y: \"6cm\", width: \"10cm\", height: \"3cm\" }}>매출 412억</TextBox>\n      <TextBox key=\"분기 막대\" frame={{ x: \"2cm\", y: \"10cm\", width: \"12cm\", height: \"5cm\" }}>1분기 2분기 3분기</TextBox>\n      <TextBox key=\"설명\" frame={{ x: \"20cm\", y: \"10cm\", width: \"8cm\", height: \"5cm\" }}>신규 계약 34건</TextBox>\n      <Animate>\n        <Appear target=\"제목\" />\n        <FlyIn target=\"핵심 지표\" from=\"left\" start=\"withPrevious\" />\n        <Wipe target=\"분기 막대\" from=\"left\" />\n        <FadeOut target=\"설명\" start=\"afterPrevious\" />\n      </Animate>",
        );
    std::fs::write(&file, source).unwrap();
    root
}

#[test]
fn the_mockups_slide_with_four_effects_lists_them_in_order_with_their_steps() {
    let dir = scratch("animations-frame-deck");
    let mut v = opened_deck(&dir);
    v.go_to(2);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    assert!(run(&mut h, Command::Animations));
    let rows: Vec<String> = h
        .query_all_by_label_contains("번째 효과")
        .map(|n| n.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(rows.len(), 4, "{rows:?}");
    for (row, (start, class, name)) in rows.iter().zip([
        ("클릭할 때", "나타내기", "분기 핵심 지표"),
        ("이전 효과와 함께", "나타내기", "매출 412억"),
        ("클릭할 때", "나타내기", "1분기 2분기 3분기"),
        ("이전 효과 다음에", "끝내기", "신규 계약 34건"),
    ]) {
        assert!(
            row.contains(start) && row.contains(class) && row.ends_with(name),
            "{row} in {rows:?}"
        );
    }
}

fn held(h: &mut Harness<'static, Framed>, frame: &str) {
    support::board::hold(
        h,
        frame,
        &support::board::Options::new().ignore(&["0", "1", "2", "3"]),
    );
}

/// The pane and the tags fit in the pseudo language, Korean and English.
#[test]
fn the_animation_display_fits_in_every_language() {
    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0));
    pseudo::every_language(|language| {
        let dir = scratch(&format!("animations-fits-{language:?}"));
        let mut v = opened_deck(&dir);
        v.set_language(language);
        v.go_to(2);
        let mut h = framed(v, language, (1280.0, 800.0));
        settle(&mut h, |s| &s.viewer);
        assert!(run(&mut h, Command::Animations));
        pseudo::assert_fits_with_status_bar(
            h.output(),
            screen,
            &format!("animation display, {language:?}"),
        );
    });
}

#[test]
fn the_animation_display_snapshot() {
    let frame = "뷰어 · 애니메이션 표시";
    let dir = scratch("animations-frame");
    let mut v = opened_deck(&dir);
    v.go_to(2);
    let mut h = framed(v, Language::Korean, support::board::window(frame));
    settle(&mut h, |s| &s.viewer);
    assert!(run(&mut h, Command::Animations));
    // The frame stands with the third effect's row selected: its button plays from it.
    h.get_by_label_contains("3번째 효과").click();
    h.run();
    settle(&mut h, |s| &s.viewer);
    h.get_by_label("재생 시작");
    held(&mut h, frame);
    h.snapshot("animations_display");
}

#[test]
fn the_animation_display_of_a_slide_without_animations_snapshot() {
    let frame = "뷰어 · 애니메이션 표시 · 애니메이션 없음";
    let dir = scratch("animations-frame-none");
    let mut v = opened_deck(&dir);
    v.go_to(1);
    let mut h = framed(v, Language::Korean, support::board::window(frame));
    settle(&mut h, |s| &s.viewer);
    assert!(run(&mut h, Command::Animations));
    held(&mut h, frame);
    h.snapshot("animations_none");
}

fn playing(h: &Harness<'static, Framed>) -> bool {
    h.state().viewer.animations_playing()
}

/// Steps the harness until the play has ended, at most `most` frames.
fn play_out(h: &mut Harness<'static, Framed>, most: usize) {
    for _ in 0..most {
        if !playing(h) {
            return;
        }
        h.step();
    }
    panic!("the play did not end in {most} frames");
}

#[test]
fn all_played_draws_the_slides_animations_and_gives_the_canvas_back_unchanged() {
    let mut h = viewer_on("animations-play", 1);
    assert!(run(&mut h, Command::Animations));
    // The pointer stands on the button both before and after the play.
    h.get_by_label("모두 재생").hover();
    h.run();
    let rest = h.render().expect("the slide at rest draws");
    h.get_by_label("모두 재생").click();
    h.step();
    h.step();
    assert!(playing(&h), "the press starts the play");
    // The button says what it does now.
    h.get_by_label("재생 중지");
    let start = h.render().expect("the first state draws");
    assert!(
        start.as_raw() != rest.as_raw(),
        "the slide at the play's start is not the slide at rest: its entrances are not in yet"
    );
    play_out(&mut h, 80);
    settle(&mut h, |s| &s.viewer);
    h.get_by_label("모두 재생");
    assert_eq!(
        h.render().unwrap().as_raw(),
        rest.as_raw(),
        "the canvas is back in the editing state"
    );
}

#[test]
fn a_play_stops_on_the_button_and_on_escape() {
    let mut h = viewer_on("animations-stop", 1);
    assert!(run(&mut h, Command::Animations));
    h.get_by_label("모두 재생").click();
    h.step();
    h.step();
    assert!(playing(&h));
    h.get_by_label("재생 중지").click();
    h.step();
    h.step();
    assert!(!playing(&h), "the button stops it");
    h.get_by_label("모두 재생").click();
    h.step();
    h.step();
    assert!(playing(&h));
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
    assert!(!playing(&h), "Escape stops it");
}

#[test]
fn a_play_changes_nothing_of_the_deck() {
    let mut h = viewer_on("animations-deck", 1);
    let before = h
        .state()
        .viewer
        .session()
        .unwrap()
        .built()
        .map(|b| std::sync::Arc::as_ptr(&b.deck));
    assert!(run(&mut h, Command::Animations));
    h.get_by_label("모두 재생").click();
    h.step();
    h.step();
    play_out(&mut h, 80);
    let after = h
        .state()
        .viewer
        .session()
        .unwrap()
        .built()
        .map(|b| std::sync::Arc::as_ptr(&b.deck));
    assert_eq!(before, after, "the play asked the session for no build");
}

/// The frame deck exported to a PPTX file whose first slide holds three boxes, one click playing
/// two effects of which the middle box's cannot be drawn (testing/e2e/web/skipped_element_deck.py).
fn skipped_element_pptx(dir: &std::path::Path) -> std::path::PathBuf {
    let root = support::frame_deck(dir, "분기 보고");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let bytes = slideglance_doc::export_pptx(&files, ENTRY, Some(&common::app_fonts())).unwrap();
    let exported = dir.join("frame.pptx");
    std::fs::write(&exported, bytes).unwrap();
    let out = dir.join("skipped.pptx");
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/e2e/web/skipped_element_deck.py");
    let status = std::process::Command::new("python3")
        .arg("-I")
        .arg(script)
        .arg(&exported)
        .arg(&out)
        .status()
        .expect("python3 runs");
    assert!(status.success());
    out
}

#[test]
fn an_effect_the_play_leaves_out_has_a_lowered_row_and_the_information_bar_says_so() {
    let dir = scratch("animations-left-out");
    let file = skipped_element_pptx(&dir);
    let session = Session::view_pptx(
        slideglance_pptx::PackageOrigin::File(file),
        &slideglance_viewer::READ_LIMITS,
        Some(common::app_fonts()),
    );
    let mut v = Viewer::new(session.expect("the package opens"));
    support::opened(&mut v);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    assert!(run(&mut h, Command::Animations));
    h.get_by_label("모두 재생").click();
    h.step();
    h.step();
    play_out(&mut h, 80);
    settle(&mut h, |s| &s.viewer);
    let lowered: Vec<String> = h
        .query_all_by_label_contains("그리지 못해 빼고 그립니다")
        .map(|n| n.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(
        lowered.len(),
        1,
        "one row says its effect is left out: {lowered:?}"
    );
    assert!(lowered[0].contains("번째 효과"), "{lowered:?}");
    h.get_by_label_contains("효과를 그리지 못한 요소는 빼고 그렸습니다");
}

#[test]
fn the_animation_display_while_the_animations_play_snapshot() {
    let frame = "뷰어 · 애니메이션 표시 · 재생 중";
    let dir = scratch("animations-frame-play");
    let mut v = opened_deck(&dir);
    v.go_to(2);
    let mut h = framed(v, Language::Korean, support::board::window(frame));
    settle(&mut h, |s| &s.viewer);
    assert!(run(&mut h, Command::Animations));
    h.get_by_label("모두 재생").click();
    h.step();
    h.step();
    assert!(playing(&h));
    h.get_by_label("재생 중지");
    held(&mut h, frame);
    h.snapshot("animations_playing");
}

#[test]
fn the_animation_pane_of_a_phone_is_a_sheet_snapshot() {
    let frame = "뷰어 휴대폰 · 애니메이션 시트";
    let dir = scratch("animations-frame-phone");
    let root = animated_frame_deck(&dir);
    let mut v = support::viewer_in(&dir);
    v.set_touch_input(true);
    v.open_path(&root);
    support::opened(&mut v);
    v.go_to(2);
    let mut h = framed(v, Language::Korean, support::board::window(frame));
    settle(&mut h, |s| &s.viewer);
    assert!(run(&mut h, Command::Animations));
    h.get_by_label("모두 재생");
    held(&mut h, frame);
    h.snapshot("animations_phone");
}

#[test]
fn with_an_effect_selected_the_button_plays_from_it_and_a_row_menu_offers_the_same() {
    let mut h = viewer_on("animations-from", 1);
    assert!(run(&mut h, Command::Animations));
    h.get_by_label("모두 재생");
    h.get_by_label_contains("2번째 효과").click();
    h.run();
    settle(&mut h, |s| &s.viewer);
    // The selected effect changes the button's name, which plays from that effect's step.
    h.get_by_label("재생 시작").click();
    h.step();
    h.step();
    assert!(playing(&h));
    h.get_by_label("재생 중지").click();
    h.step();
    h.step();
    h.step();
    h.step();
    assert!(!playing(&h));
    // A press with the other button on a row opens its menu: 「재생 시작」 only (「삭제」 changes
    // the effect and is edit mode's).
    h.get_by_label_contains("1번째 효과").click_secondary();
    h.run();
    assert_eq!(h.query_all_by_label("재생 시작").count(), 2);
    assert!(h.query_all_by_label("삭제").next().is_none());
}
