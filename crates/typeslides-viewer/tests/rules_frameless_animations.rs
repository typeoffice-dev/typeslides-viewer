//! The animation display of a frameless viewer (embedding.md 「애니메이션 표시」): the order tags
//! on the canvas, the effect rows a host draws in its own pane, the effect selected and the play
//! of the slide's timeline. Every call reads and acts through what the viewer's own pane runs,
//! so the rows are held against the framed viewer's pane.
#![cfg(not(target_arch = "wasm32"))]

use std::fs;

use crate::support;

use egui::{Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use image::RgbaImage;
use support::{Framed, framed, scratch, settle, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Args, Language, Localizer};
use typecore_session::Session;
use typeslides_panels::keys::VIEWER_ANIMATIONS_ROW;
use typeslides_session::SlidesSession;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::frameless::{
    CallArgs, CallError, EffectInfo, EffectsEnd, EffectsError, FrameEvent,
};
use typeslides_viewer::{View, Viewer, resources};

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The slide of the frame deck that holds four effects: the title and the figures on the first
/// click, the chart on the second and the note exiting after it.
const ANIMATED: usize = 2;

fn open_frame_deck(name: &str, frameless: bool) -> Viewer {
    let dir = scratch(name);
    let root = support::animated_frame_deck(&dir);
    let mut v = viewer_in(&dir);
    v.set_frameless(frameless);
    v.open_path(&root);
    support::opened(&mut v);
    v.go_to(ANIMATED);
    v
}

fn bare(name: &str) -> Harness<'static, Framed> {
    let mut h = framed(open_frame_deck(name, true), Language::English, WINDOW);
    settle(&mut h, |s| &s.viewer);
    h
}

fn pane(name: &str) -> Harness<'static, Framed> {
    let mut h = framed(open_frame_deck(name, false), Language::English, WINDOW);
    settle(&mut h, |s| &s.viewer);
    h
}

/// Runs the frame the call asked for and lets the slide settle.
fn after(h: &mut Harness<'static, Framed>) {
    h.run();
    settle(h, |s| &s.viewer);
}

fn call(h: &mut Harness<'static, Framed>, id: &str) -> Result<(), CallError> {
    let ctx = h.ctx.clone();
    let result = h.state_mut().viewer.run_by_id(&ctx, id, &CallArgs::none());
    after(h);
    result
}

fn rows(h: &Harness<'static, Framed>, slide: usize) -> Vec<EffectInfo> {
    h.state().viewer.effect_infos(slide).expect("a slide")
}

fn events(h: &mut Harness<'static, Framed>) -> Vec<FrameEvent> {
    h.state_mut().viewer.take_events()
}

fn selections(events: &[FrameEvent]) -> Vec<(usize, Option<usize>, Option<String>)> {
    events
        .iter()
        .filter_map(|e| match e {
            FrameEvent::EffectSelected {
                slide,
                index,
                shape,
            } => Some((*slide, *index, shape.clone())),
            _ => None,
        })
        .collect()
}

fn ends(events: &[FrameEvent]) -> Vec<EffectsEnd> {
    events
        .iter()
        .filter_map(|e| match e {
            FrameEvent::EffectsEnded(reason) => Some(*reason),
            _ => None,
        })
        .collect()
}

fn playing(h: &Harness<'static, Framed>) -> bool {
    h.state().viewer.frame_state().effects_playing
}

fn image(h: &mut Harness<'static, Framed>) -> RgbaImage {
    h.render().expect("the harness renders")
}

fn differing(a: &RgbaImage, b: &RgbaImage) -> usize {
    assert_eq!(a.dimensions(), b.dimensions());
    a.pixels().zip(b.pixels()).filter(|(p, q)| p != q).count()
}

#[test]
fn the_rows_are_the_effects_of_the_slide_in_order() {
    let h = bare("fa-rows");
    let rows = rows(&h, ANIMATED);
    let shown: Vec<_> = rows
        .iter()
        .map(|r| {
            (
                r.index,
                r.step,
                r.tag.expect("a tag with a number"),
                r.start,
                r.class,
                r.name.as_str(),
                r.playable,
                r.selected,
            )
        })
        .collect();
    assert_eq!(
        shown,
        vec![
            (0, 1, 1, "click", "entrance", "분기 핵심 지표", true, false),
            (1, 1, 1, "with", "entrance", "매출 412억", true, false),
            (
                2,
                2,
                2,
                "click",
                "entrance",
                "1분기 2분기 3분기",
                true,
                false
            ),
            (3, 2, 2, "after", "exit", "신규 계약 34건", true, false),
        ]
    );
    for row in &rows {
        assert!(
            !row.shape.is_empty() && row.shape.parse::<i64>().is_ok(),
            "{row:?}"
        );
        let key = row.key.as_deref().expect("the slide holds the shape");
        assert!(key.starts_with("slide3/"), "{key}");
    }
}

#[test]
fn the_rows_equal_the_framed_viewers_pane_rows() {
    let bare = bare("fa-pane-bare");
    let mut framed = pane("fa-pane-framed");
    let ctx = framed.ctx.clone();
    assert!(
        framed
            .state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::Animations))
    );
    after(&mut framed);
    let labels: Vec<String> = framed
        .query_all_by_label_contains(" · ")
        .map(|n| n.accesskit_node().label().unwrap_or_default().to_owned())
        .filter(|l| l.starts_with("Effect "))
        .collect();
    let l10n = Localizer::new(Language::English, &resources());
    let expected: Vec<String> = rows(&bare, ANIMATED)
        .iter()
        .map(|r| {
            l10n.text_with(
                VIEWER_ANIMATIONS_ROW,
                &Args::new()
                    .number("number", r.index as f64 + 1.0)
                    .text("code", r.start)
                    .text("area", r.class)
                    .text("name", &r.name),
            )
            .as_str()
            .to_owned()
        })
        .collect();
    assert_eq!(expected.len(), 4);
    assert_eq!(labels, expected);
}

/// The frame deck with two more effects, which clicks on the key figures start.
fn open_triggered_deck(name: &str, frameless: bool) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let root = support::animated_frame_deck(&dir);
    let file = root.join("slides/slide3.tsx");
    let source = fs::read_to_string(&file).unwrap().replace(
        "      </Animate>",
        "        <Wipe target=\"설명\" trigger=\"핵심 지표\" />\n        <Wipe target=\"제목\" trigger=\"핵심 지표\" />\n      </Animate>",
    );
    fs::write(&file, source).unwrap();
    let mut v = viewer_in(&dir);
    v.set_frameless(frameless);
    v.open_path(&root);
    support::opened(&mut v);
    v.go_to(ANIMATED);
    let mut h = framed(v, Language::Korean, WINDOW);
    settle(&mut h, |s| &s.viewer);
    h
}

/// The effects a click on a shape starts stand after the slide's own, each click on the shape a
/// step, under a heading that names the shape; their tags show a bolt.
#[test]
fn the_effects_a_click_on_a_shape_starts_stand_under_a_heading_of_their_own() {
    let h = open_triggered_deck("fa-triggered", true);
    let all = rows(&h, ANIMATED);
    let key_figures = all[1].shape.as_str();
    let shown: Vec<_> = all
        .iter()
        .map(|r| (r.step, r.tag, r.trigger.as_deref(), r.name.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            (1, Some(1), None, "분기 핵심 지표"),
            (1, Some(1), None, "매출 412억"),
            (2, Some(2), None, "1분기 2분기 3분기"),
            (2, Some(2), None, "신규 계약 34건"),
            (1, None, Some(key_figures), "신규 계약 34건"),
            (2, None, Some(key_figures), "분기 핵심 지표"),
        ]
    );

    let mut h = open_triggered_deck("fa-triggered-pane", false);
    let ctx = h.ctx.clone();
    let shown = Command::Product(ViewerCommand::Animations);
    assert!(h.state_mut().viewer.run(&ctx, shown));
    after(&mut h);
    let heads: Vec<_> = h.query_all_by_label_contains("시작 옵션: ").collect();
    assert_eq!(heads.len(), 1, "one heading for the two effects");
    let head = heads[0].accesskit_node().value().unwrap_or_default();
    assert!(head.ends_with("매출 412억"), "{head}");
    let tops: Vec<f32> = h
        .query_all_by_label_contains("번째 효과 · ")
        .map(|row| row.rect().top())
        .collect();
    assert_eq!(tops.len(), 6);
    assert!(tops[3] < heads[0].rect().top() && heads[0].rect().bottom() <= tops[4]);
    let bolts = h.query_all_by_label_contains("트리거로 시작하는 애니메이션");
    assert_eq!(bolts.count(), 2);
}

/// The frame deck with a sound that has a bookmark, one more effect started by a click on the
/// sound and one by the bookmark.
fn open_marked_deck(name: &str, frameless: bool) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let root = support::animated_frame_deck(&dir);
    let file = root.join("slides/slide3.tsx");
    let source = fs::read_to_string(&file).unwrap();
    let source = source
        .replace("import { Animate,", "import { Sound, Animate,")
        .replace(
            "      <Animate>",
            "      <Sound key=\"종소리\" src=\"media/tone.mp3\" bookmarks={[{ name: \"둘째\", at: 0.4 }]} />\n      <Animate>",
        )
        .replace(
            "      </Animate>",
            "        <Wipe target=\"설명\" trigger=\"종소리\" />\n        <Wipe target=\"제목\" trigger={{ media: \"종소리\", bookmark: \"둘째\" }} />\n      </Animate>",
        );
    fs::write(&file, source).unwrap();
    fs::create_dir_all(root.join("media/sound")).unwrap();
    fs::write(root.join("media/tone.mp3"), b"ID3\x04\0\0\0\0\0\0tone").unwrap();
    RgbaImage::new(16, 16)
        .save(root.join("media/sound/icon.png"))
        .unwrap();
    let mut v = viewer_in(&dir);
    v.set_frameless(frameless);
    v.open_path(&root);
    support::opened(&mut v);
    v.go_to(ANIMATED);
    let mut h = framed(v, Language::Korean, WINDOW);
    settle(&mut h, |s| &s.viewer);
    h
}

/// The effects a bookmark of a sound starts stand under a heading that names the sound and the
/// bookmark, apart from those a click on the sound starts, and a play from one plays its
/// sequence and not the one before it.
#[test]
fn the_effects_a_bookmark_starts_stand_under_the_sound_and_the_bookmark() {
    let mut h = open_marked_deck("fa-bookmark", false);
    let all = rows(&h, ANIMATED);
    let started: Vec<_> = all.iter().filter(|r| r.trigger.is_some()).collect();
    let by = |name: &str| {
        let of = started.iter().filter(|r| r.name == name);
        of.map(|r| (r.tag, r.bookmark.as_deref()))
            .collect::<Vec<_>>()
    };
    assert_eq!(by("신규 계약 34건"), [(None, None)]);
    assert_eq!(by("분기 핵심 지표"), [(None, Some("둘째"))]);
    assert!(
        started
            .windows(2)
            .all(|two| two[0].trigger == two[1].trigger)
    );
    let from = all
        .iter()
        .position(|r| r.bookmark.is_some())
        .expect("the effect the bookmark starts");

    let ctx = h.ctx.clone();
    let shown = Command::Product(ViewerCommand::Animations);
    assert!(h.state_mut().viewer.run(&ctx, shown));
    after(&mut h);
    let heads: Vec<String> = h
        .query_all_by_label_contains("시작 옵션: ")
        .map(|head| head.accesskit_node().value().unwrap_or_default())
        .collect();
    assert_eq!(heads.len(), 2, "{heads:?}");
    let marked: Vec<_> = heads.iter().filter(|h| h.ends_with(" - 둘째")).collect();
    assert_eq!(marked.len(), 1, "{heads:?}");

    // The end of a play is told to a host, which a viewer with its own frame has not.
    let mut h = open_marked_deck("fa-bookmark-play", true);
    events(&mut h);
    h.state_mut().viewer.play_effects(Some(from)).unwrap();
    h.step();
    h.step();
    assert!(playing(&h));
    for _ in 0..200 {
        if !playing(&h) {
            break;
        }
        h.step();
    }
    assert_eq!(ends(&events(&mut h)), [EffectsEnd::Settled]);
}

/// A play from an effect a click on a shape starts plays the clicks from it on and ends.
#[test]
fn a_play_from_a_triggered_effect_plays_its_clicks_and_ends() {
    let mut h = open_triggered_deck("fa-triggered-play", true);
    let before = image(&mut h);
    events(&mut h);
    h.state_mut().viewer.play_effects(Some(4)).unwrap();
    h.step();
    h.step();
    assert!(playing(&h));
    assert!(differing(&before, &image(&mut h)) > 0, "the note wipes in");
    for _ in 0..200 {
        if !playing(&h) {
            break;
        }
        h.step();
    }
    assert_eq!(ends(&events(&mut h)), [EffectsEnd::Settled]);
}

#[test]
fn another_slides_rows_are_read_without_selecting_or_showing_it() {
    let mut h = bare("fa-other-slide");
    h.state_mut().viewer.go_to(0);
    after(&mut h);
    let viewer = &h.state().viewer;
    assert_eq!(viewer.effect_infos(0), Ok(Vec::new()));
    let rows = viewer.effect_infos(ANIMATED).unwrap();
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| r.playable && !r.selected));
    assert_eq!(viewer.effect_infos(9), Err(EffectsError::NoSlide(9)));
    assert_eq!(viewer.frame_state().slide, 0, "no slide was shown");
}

#[test]
fn an_effect_the_viewer_cannot_draw_is_a_row_that_is_not_playable() {
    let dir = scratch("fa-left-out");
    let file = support::skipped_element_pptx(&dir);
    let session = Session::view_pptx(
        typecore_package::deferred::PackageOrigin::File(file),
        &typeslides_viewer::READ_LIMITS,
        Some(support::common::app_fonts()),
    );
    let mut v = Viewer::new(session.expect("the package opens"));
    v.set_frameless(true);
    support::opened(&mut v);
    let mut h = framed(v, Language::English, WINDOW);
    settle(&mut h, |s| &s.viewer);
    // The playback names what it leaves out as a play meets it, as the pane's dimmed row does.
    h.state_mut().viewer.play_effects(None).unwrap();
    for _ in 0..80 {
        if !playing(&h) {
            break;
        }
        h.step();
    }
    assert!(!playing(&h));
    settle(&mut h, |s| &s.viewer);
    let all = rows(&h, 0);
    assert_eq!(all.len(), 2, "{all:?}");
    let unplayable: Vec<&str> = all
        .iter()
        .filter(|r| !r.playable)
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(unplayable, ["middle"], "{all:?}");
}

#[test]
fn the_tags_are_drawn_over_the_canvas_by_the_viewers_own_widget_and_nothing_else_changes() {
    let mut h = bare("fa-tags");
    assert!(!h.state().viewer.frame_state().animation_tags);
    assert!(
        h.query_all_by_label_contains("Animation step")
            .next()
            .is_none()
    );
    let without = image(&mut h);
    events(&mut h);

    h.state_mut().viewer.set_animation_tags(true);
    after(&mut h);
    let state_events = events(&mut h);
    assert!(
        state_events.iter().any(|e| matches!(
            e,
            FrameEvent::State { changed, .. } if changed.contains(&"animationTags")
        )),
        "{state_events:?}"
    );
    assert!(h.state().viewer.frame_state().animation_tags);
    let tags: Vec<Rect> = h
        .query_all_by_label_contains("Animation step")
        .map(|n| n.rect())
        .collect();
    // One tag for each shape of the two steps, the figures of step 1 sharing a corner row with
    // the title's.
    assert_eq!(tags.len(), 4, "{tags:?}");
    let with = image(&mut h);
    let differ = differing(&without, &with);
    assert!(differ > 0, "the tags are drawn");
    // Only the tags' boxes changed.
    let (width, height) = with.dimensions();
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (x as f32, y as f32);
            let inside = tags
                .iter()
                .any(|r| r.expand(2.0).contains(egui::pos2(px, py)));
            if !inside {
                assert_eq!(
                    without.get_pixel(x, y),
                    with.get_pixel(x, y),
                    "({x}, {y}) is outside every tag"
                );
            }
        }
    }

    h.state_mut().viewer.set_animation_tags(false);
    after(&mut h);
    assert_eq!(differing(&without, &image(&mut h)), 0, "the tags are gone");
}

#[test]
fn the_animations_command_toggles_the_tags_in_the_normal_view_only() {
    let mut h = bare("fa-command");
    assert!(
        h.state()
            .viewer
            .command_infos()
            .iter()
            .any(|c| c.id == "animations" && c.enabled)
    );
    call(&mut h, "animations").expect("it runs");
    assert!(h.state().viewer.frame_state().animation_tags);
    call(&mut h, "animations").expect("it runs");
    assert!(!h.state().viewer.frame_state().animation_tags);
    h.state_mut().viewer.set_view(View::Sorter);
    after(&mut h);
    assert!(matches!(
        call(&mut h, "animations"),
        Err(CallError::Disabled(_))
    ));
}

#[test]
fn the_choice_of_the_tags_stays_when_another_presentation_opens() {
    let mut h = bare("fa-keeps");
    h.state_mut().viewer.set_animation_tags(true);
    after(&mut h);
    let dir = scratch("fa-keeps-other");
    let other = support::deck_in(&dir, "분기 보고");
    h.state_mut().viewer.open_path(&other);
    let ctx = h.ctx.clone();
    while h.state().viewer.opening_pending() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.state_mut().viewer.logic(&ctx);
    }
    after(&mut h);
    assert!(h.state().viewer.frame_state().animation_tags);
}

#[test]
fn a_shape_selected_by_the_host_is_the_canvas_selection_and_a_press_on_the_canvas_is_told() {
    let mut h = bare("fa-select");
    events(&mut h);
    let all = rows(&h, ANIMATED);

    h.state_mut()
        .viewer
        .select_effect(Some(&all[1].shape))
        .expect("the shape has an effect");
    after(&mut h);
    let told = events(&mut h);
    assert_eq!(
        selections(&told),
        vec![(ANIMATED, Some(1), Some(all[1].shape.clone()))]
    );
    assert_eq!(
        h.state().viewer.frame_state().selection.as_deref(),
        all[1].key.as_deref()
    );
    let selected: Vec<bool> = rows(&h, ANIMATED).iter().map(|r| r.selected).collect();
    assert_eq!(selected, [false, true, false, false]);

    // A press on a tag selects its shape: the canvas selection moves and the host is told.
    h.state_mut().viewer.set_animation_tags(true);
    after(&mut h);
    events(&mut h);
    h.get_by_label_contains("Animation step 2 · 1분기").click();
    after(&mut h);
    // The press lets go of the shape the canvas held before the tag picks its own.
    assert_eq!(
        selections(&events(&mut h)),
        vec![
            (ANIMATED, None, None),
            (ANIMATED, Some(2), Some(all[2].shape.clone()))
        ]
    );
    assert_eq!(
        h.state().viewer.frame_state().selection.as_deref(),
        all[2].key.as_deref()
    );

    // Nothing moved: nothing is told.
    after(&mut h);
    assert!(selections(&events(&mut h)).is_empty());

    h.state_mut().viewer.select_effect(None).unwrap();
    after(&mut h);
    assert_eq!(selections(&events(&mut h)), vec![(ANIMATED, None, None)]);
    assert_eq!(h.state().viewer.frame_state().selection, None);
    assert!(rows(&h, ANIMATED).iter().all(|r| !r.selected));
}

#[test]
fn a_selection_that_is_no_effect_says_why() {
    let mut h = bare("fa-select-errors");
    assert_eq!(
        h.state_mut().viewer.select_effect(Some("987654")),
        Err(EffectsError::NoEffect("987654".to_owned()))
    );
    h.state_mut().viewer.set_view(View::Sorter);
    after(&mut h);
    assert_eq!(
        h.state_mut().viewer.select_effect(None),
        Err(EffectsError::NotNormal)
    );
}

#[test]
fn the_slides_effects_play_and_stop_on_a_call() {
    let mut h = bare("fa-play");
    events(&mut h);
    assert!(!playing(&h));
    h.state_mut().viewer.play_effects(None).unwrap();
    // A frame moves the play by its step, so one frame leaves it playing.
    h.step();
    assert!(playing(&h));
    let told = events(&mut h);
    assert!(
        told.iter().any(|e| matches!(
            e,
            FrameEvent::State { changed, .. } if changed.contains(&"effectsPlaying")
        )),
        "{told:?}"
    );
    h.state_mut().viewer.stop_effects();
    h.step();
    assert!(!playing(&h));
    let told = events(&mut h);
    assert_eq!(ends(&told), [EffectsEnd::Api]);
    assert!(told.iter().any(|e| matches!(
        e,
        FrameEvent::State { changed, .. } if changed.contains(&"effectsPlaying")
    )));

    // Stopping what does not play tells nothing.
    h.state_mut().viewer.stop_effects();
    h.step();
    assert!(ends(&events(&mut h)).is_empty());
}

#[test]
fn a_play_from_an_effect_starts_at_that_effects_click_step() {
    let mut h = bare("fa-play-from");
    let first_frame = |h: &mut Harness<'static, Framed>, from: Option<usize>| {
        h.state_mut().viewer.stop_effects();
        h.state_mut().viewer.play_effects(from).unwrap();
        h.step();
        let shot = image(h);
        h.state_mut().viewer.stop_effects();
        h.step();
        shot
    };
    let from_start = first_frame(&mut h, None);
    let from_third = first_frame(&mut h, Some(2));
    let from_fourth = first_frame(&mut h, Some(3));
    assert!(
        differing(&from_start, &from_third) > 0,
        "step 2 starts with step 1 settled"
    );
    assert_eq!(
        differing(&from_third, &from_fourth),
        0,
        "the third and the fourth effect share the click step"
    );
}

#[test]
fn a_play_that_cannot_start_says_why() {
    let mut h = bare("fa-play-errors");
    assert_eq!(
        h.state_mut().viewer.play_effects(Some(9)),
        Err(EffectsError::BadIndex(9))
    );
    h.state_mut().viewer.go_to(0);
    after(&mut h);
    assert_eq!(
        h.state_mut().viewer.play_effects(None),
        Err(EffectsError::NoEffects)
    );
    h.state_mut().viewer.set_view(View::Sorter);
    after(&mut h);
    assert_eq!(
        h.state_mut().viewer.play_effects(None),
        Err(EffectsError::NotNormal)
    );
}

#[test]
fn a_play_ends_when_it_settles_on_escape_and_when_another_slide_is_shown() {
    let mut h = bare("fa-play-ends");
    events(&mut h);
    h.state_mut().viewer.play_effects(None).unwrap();
    for _ in 0..80 {
        if !playing(&h) {
            break;
        }
        h.step();
    }
    assert!(!playing(&h), "the play settles");
    assert_eq!(ends(&events(&mut h)), [EffectsEnd::Settled]);

    h.state_mut().viewer.play_effects(None).unwrap();
    h.step();
    h.key_press(Key::Escape);
    after(&mut h);
    assert!(!playing(&h));
    assert_eq!(ends(&events(&mut h)), [EffectsEnd::Escape]);

    h.state_mut().viewer.play_effects(None).unwrap();
    h.step();
    h.state_mut().viewer.go_to(0);
    after(&mut h);
    assert!(!playing(&h));
    assert_eq!(ends(&events(&mut h)), [EffectsEnd::Slide]);
}

#[test]
fn a_framed_viewer_collects_no_events_of_the_display() {
    let mut h = pane("fa-framed");
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::Animations))
    );
    h.state_mut().viewer.play_effects(None).unwrap();
    h.step();
    h.state_mut().viewer.stop_effects();
    after(&mut h);
    assert!(events(&mut h).is_empty());
}
