//! Edit mode's controls of the animation pane over the motion deck's slide 2 (two effects):
//! the buttons and the row menu ask for a change as an `EffectEdit` the host takes, nothing of
//! the deck changes in the viewer, and a viewer that only views offers none of them.
#![cfg(not(target_arch = "wasm32"))]

use crate::support;
use typecore_look::fit as pseudo;

use egui::Role;
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::motion::MotionDeck;
use support::{Framed, common, framed, scratch, settle};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Language, Localizer};
use typecore_session::Session;
use typeslides_author::edit::{EffectEdit, EffectValue, WrittenTrigger};
use typeslides_doc::ENTRY;
use typeslides_model::effects::EffectStart;
use typeslides_panels::keys::{
    VIEWER_ANIMATIONS_ADD, VIEWER_ANIMATIONS_DELAY, VIEWER_ANIMATIONS_DELETE,
    VIEWER_ANIMATIONS_DURATION, VIEWER_ANIMATIONS_EARLIER, VIEWER_ANIMATIONS_EFFECT_FLYIN,
    VIEWER_ANIMATIONS_LATER, VIEWER_ANIMATIONS_OPTIONS, VIEWER_ANIMATIONS_START,
    VIEWER_ANIMATIONS_TIMING,
};
use typeslides_panels::widgets::EffectRepeat;
use typeslides_session::SlidesSession;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::{EffectDetail, Viewer, resources};

fn viewer_on(name: &str, editing: bool) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let root = MotionDeck::default().write(&dir, "motion");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let mut v = Viewer::new(Session::view_files(files, ENTRY, Some(common::app_fonts())));
    support::opened(&mut v);
    v.go_to(1);
    v.set_animation_editing(editing);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::Animations))
    );
    h.run();
    settle(&mut h, |s| &s.viewer);
    h
}

fn pump(h: &mut Harness<'static, Framed>) {
    h.run();
    settle(h, |s| &s.viewer);
}

fn select(h: &mut Harness<'static, Framed>, row: usize) {
    h.get_by_label_contains(&format!("{row}번째 효과")).click();
    pump(h);
}

#[test]
fn a_viewer_that_only_views_offers_no_edit_control() {
    let mut h = viewer_on("anim-edit-off", false);
    select(&mut h, 1);
    for label in ["삭제", "앞으로 이동", "뒤로 이동", "애니메이션 추가"] {
        assert!(h.query_all_by_label(label).next().is_none(), "{label}");
    }
    h.get_by_label_contains("1번째 효과").click_secondary();
    pump(&mut h);
    assert!(h.query_all_by_label("삭제").next().is_none());
}

#[test]
fn the_buttons_ask_to_move_and_remove_the_selected_effect() {
    let mut h = viewer_on("anim-edit-buttons", true);
    // Nothing selected: the buttons are there and ask nothing.
    h.get_by_label("삭제");
    select(&mut h, 1);
    h.get_by_label("뒤로 이동").click();
    pump(&mut h);
    h.get_by_label("삭제").click();
    pump(&mut h);
    let asked = h.state_mut().viewer.take_effect_edits();
    assert_eq!(
        asked,
        vec![
            (1, EffectEdit::Move { index: 0, to: 1 }),
            (1, EffectEdit::Remove { index: 0 })
        ]
    );
    assert!(h.state_mut().viewer.take_effect_edits().is_empty());
    // The first effect cannot move earlier, the last cannot move later.
    assert!(h.get_by_label("앞으로 이동").accesskit_node().is_disabled());
    select(&mut h, 2);
    assert!(h.get_by_label("뒤로 이동").accesskit_node().is_disabled());
    h.get_by_label("앞으로 이동").click();
    pump(&mut h);
    assert_eq!(
        h.state_mut().viewer.take_effect_edits(),
        vec![(1, EffectEdit::Move { index: 1, to: 0 })]
    );
}

#[test]
fn the_row_menu_offers_remove_beside_play_from() {
    let mut h = viewer_on("anim-edit-menu", true);
    h.get_by_label_contains("2번째 효과").click_secondary();
    pump(&mut h);
    // The play button's name and the menu row both read 「재생 시작」 only with a selection.
    h.get_by_label("재생 시작");
    let remove: Vec<_> = h.query_all_by_label("삭제").collect();
    assert_eq!(remove.len(), 2, "the header button and the menu row");
    remove.into_iter().last().unwrap().click();
    pump(&mut h);
    assert_eq!(
        h.state_mut().viewer.take_effect_edits(),
        vec![(1, EffectEdit::Remove { index: 1 })]
    );
}

#[test]
fn the_timing_section_shows_the_values_the_host_gave() {
    let mut h = viewer_on("anim-edit-timing", true);
    select(&mut h, 1);
    // Without the values the host reads from the source, the effect has no section.
    assert!(h.query_all_by_label("타이밍").next().is_none());
    let detail = |index| EffectDetail {
        index,
        start: EffectStart::Click,
        delay: 0.0,
        duration: None,
        repeat: Some(EffectRepeat::Times(1.0)),
        rewind: Some(false),
        side: None,
        editable: true,
    };
    h.state_mut()
        .viewer
        .set_effect_details(vec![detail(0), detail(1)]);
    pump(&mut h);
    h.get_by_label("타이밍");
    h.get_by_label("시작");
    // Each is a label and the field it names.
    assert_eq!(h.query_all_by_label("지연(초)").count(), 2);
    assert_eq!(h.query_all_by_label("기간(초)").count(), 2);
    // A build drops the values: the host gives them again.
    h.state_mut().viewer.set_effect_details(Vec::new());
    pump(&mut h);
    assert!(h.query_all_by_label("타이밍").next().is_none());
}

/// The section 「트리거」 offers the slide's shapes and none of its bookmarks, for it has no media:
/// the item 「클릭할 때」 asks for its list's first shape, and 「마우스 클릭 시」 is the one chosen.
#[test]
fn the_trigger_section_asks_for_a_click_on_a_shape() {
    let mut h = viewer_on("anim-edit-trigger", true);
    select(&mut h, 1);
    let detail = |index| EffectDetail {
        index,
        start: EffectStart::Click,
        delay: 0.0,
        duration: None,
        repeat: Some(EffectRepeat::Times(1.0)),
        rewind: Some(false),
        side: None,
        editable: true,
    };
    h.state_mut()
        .viewer
        .set_effect_details(vec![detail(0), detail(1)]);
    pump(&mut h);
    h.get_by_label("트리거").click();
    pump(&mut h);
    let radio = |h: &Harness<'static, Framed>, name: &str| {
        let node = h.get_by_role_and_label(Role::RadioButton, name);
        let node = node.accesskit_node();
        (node.toggled(), node.is_disabled())
    };
    let (on, off) = (Some(Toggled::True), Some(Toggled::False));
    assert_eq!(radio(&h, "마우스 클릭 시"), (on, false));
    assert_eq!(radio(&h, "클릭할 때"), (off, false));
    assert_eq!(radio(&h, "재생될 때"), (off, true));
    h.get_by_role_and_label(Role::RadioButton, "클릭할 때")
        .click();
    pump(&mut h);
    let edits = h.state_mut().viewer.take_effect_edits();
    let [(1, edit)] = edits.as_slice() else {
        panic!("one edit of the slide shown: {edits:?}");
    };
    let EffectEdit::Trigger { indices, by } = edit else {
        panic!("{edit:?}");
    };
    assert_eq!(indices, &[0]);
    let a_shape = match by {
        WrittenTrigger::Value(value) => matches!(value, EffectValue::Text(_)),
        WrittenTrigger::ByShape { bookmark, .. } => bookmark.is_none(),
    };
    assert!(a_shape, "{by:?}");
}

#[test]
fn every_edit_text_is_in_both_languages() {
    for language in [Language::Korean, Language::English] {
        let l10n = Localizer::new(language, &resources());
        for key in [
            VIEWER_ANIMATIONS_DELETE,
            VIEWER_ANIMATIONS_EARLIER,
            VIEWER_ANIMATIONS_LATER,
            VIEWER_ANIMATIONS_ADD,
            VIEWER_ANIMATIONS_OPTIONS,
            VIEWER_ANIMATIONS_TIMING,
            VIEWER_ANIMATIONS_START,
            VIEWER_ANIMATIONS_DELAY,
            VIEWER_ANIMATIONS_DURATION,
            VIEWER_ANIMATIONS_EFFECT_FLYIN,
        ] {
            assert!(!l10n.text(key).as_str().is_empty(), "{language:?}");
        }
    }
}

/// Edit mode's pane fits in the pseudo language, Korean and English.
#[test]
fn the_edit_pane_fits_in_every_language() {
    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0));
    pseudo::every_language(|language| {
        let dir = scratch(&format!("anim-edit-fits-{language:?}"));
        let root = MotionDeck::default().write(&dir, "motion");
        let files = typeslides_doc::read_folder(&root).unwrap();
        let mut v = Viewer::new(Session::view_files(files, ENTRY, Some(common::app_fonts())));
        support::opened(&mut v);
        v.set_language(language);
        v.go_to(1);
        v.set_animation_editing(true);
        let mut h = framed(v, language, (1280.0, 800.0));
        settle(&mut h, |s| &s.viewer);
        let ctx = h.ctx.clone();
        assert!(
            h.state_mut()
                .viewer
                .run(&ctx, Command::Product(ViewerCommand::Animations))
        );
        pump(&mut h);
        let shape = h.state().viewer.effect_infos(1).unwrap()[0].shape.clone();
        h.state_mut().viewer.select_effect(Some(&shape)).unwrap();
        let detail = |index| EffectDetail {
            index,
            start: EffectStart::With,
            delay: 0.5,
            duration: Some(2.0),
            repeat: Some(EffectRepeat::Times(1.0)),
            rewind: Some(false),
            side: Some(3),
            editable: true,
        };
        h.state_mut()
            .viewer
            .set_effect_details(vec![detail(0), detail(1)]);
        pump(&mut h);
        pseudo::assert_fits_with_status_bar(
            h.output(),
            screen,
            &format!("animation edit pane, {language:?}"),
        );
    });
}

/// The frames of edit mode's pane over the frame deck (`support::animated_frame_deck`), held to
/// the mockup's texts: a viewer that is told it edits, the animation display on.
fn edit_frame(frame: &str, slide: usize) -> Harness<'static, Framed> {
    let dir = scratch(&format!("anim-edit-frame-{frame}"));
    let root = support::animated_frame_deck(&dir);
    let mut v = support::viewer_in(&dir);
    v.open_path(&root);
    support::opened(&mut v);
    v.draw_title_bar(typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH);
    v.go_to(slide);
    v.set_animation_editing(true);
    let mut h = framed(v, Language::Korean, support::board::window(frame));
    settle(&mut h, |s| &s.viewer);
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::Animations))
    );
    pump(&mut h);
    h
}

/// Holds the frame's texts to the screen's, leaving out the numbers of the tags (`0` to `3`) and
/// the duration's value `0.5`: the mockup sets it at the left of its field, the pane's drag value
/// centres it (42 pt apart); the field itself and its label are held.
fn held_edit(h: &mut Harness<'static, Framed>, frame: &str) {
    support::board::hold(
        h,
        frame,
        &support::board::Options::new().ignore(&["0", "1", "2", "3", "0.5"]),
    );
}

/// The details the host hands the pane for a slide of four effects: the second starts with the
/// first, the others on a click, each 0.5 s long.
fn four_details(h: &mut Harness<'static, Framed>) {
    let detail = |index, start| EffectDetail {
        index,
        start,
        delay: 0.0,
        duration: Some(0.5),
        repeat: Some(EffectRepeat::Times(1.0)),
        rewind: Some(false),
        // The mockup's effects all fly in, so each has its folded 「효과 옵션」 of a side.
        side: Some(0),
        editable: true,
    };
    h.state_mut().viewer.set_effect_details(vec![
        detail(0, EffectStart::Click),
        detail(1, EffectStart::With),
        detail(2, EffectStart::Click),
        detail(3, EffectStart::After),
    ]);
    pump(h);
}

#[test]
fn the_pane_with_an_effect_chosen_is_the_mockups_frame() {
    let frame = "뷰어 · 애니메이션 편집";
    let mut h = edit_frame(frame, 2);
    four_details(&mut h);
    select(&mut h, 2);
    held_edit(&mut h, frame);
}

#[test]
fn the_pane_with_the_first_effect_chosen_is_the_mockups_frame() {
    let frame = "뷰어 · 애니메이션 편집 · 첫 효과";
    let mut h = edit_frame(frame, 2);
    four_details(&mut h);
    select(&mut h, 1);
    held_edit(&mut h, frame);
}

/// The section opened: the shape its first list shows is the deck's own, so its text is left out.
#[test]
fn the_pane_with_the_trigger_section_open_is_the_mockups_frame() {
    let frame = "뷰어 · 애니메이션 편집 · 트리거";
    let mut h = edit_frame(frame, 2);
    four_details(&mut h);
    select(&mut h, 2);
    h.get_by_label("트리거").click();
    pump(&mut h);
    support::board::hold(
        &mut h,
        frame,
        &support::board::Options::new().ignore(&[
            "0",
            "1",
            "2",
            "3",
            "0.5",
            "제목 1: 분기 핵심 지표",
        ]),
    );
}

#[test]
fn the_row_menu_is_the_mockups_frame() {
    let frame = "뷰어 · 애니메이션 편집 · 줄 메뉴";
    let mut h = edit_frame(frame, 2);
    four_details(&mut h);
    select(&mut h, 2);
    h.get_by_label_contains("2번째 효과").click_secondary();
    pump(&mut h);
    // The menu opens at the pointer; the mockup draws it at a fixed place of the pane, so its
    // two rows are asked for by name and left out of the position hold.
    for label in ["재생 시작", "삭제"] {
        assert_eq!(
            h.query_all_by_label(label).count(),
            2,
            "{label}: the header's button and the menu's row"
        );
    }
    support::board::hold(
        &mut h,
        frame,
        &support::board::Options::new().ignore(&["0", "1", "2", "3", "0.5", "재생 시작", "삭제"]),
    );
}

#[test]
fn a_slide_without_effects_in_edit_mode_is_the_mockups_frame() {
    let frame = "뷰어 · 애니메이션 편집 · 효과 없음";
    let mut h = edit_frame(frame, 1);
    held_edit(&mut h, frame);
}
