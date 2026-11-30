//! The screen state the viewer owns and lets go of with the deck (viewer.md 「상태의 소유와
//! 한도」 지금 보기, 지금 슬라이드, 확대 배율, 스크롤 위치, 열린 창, 접힌 섹션): the slide list's scroll
//! position is the window's, and a presentation opened over another shows the list from its top.
//! The windows of the app are the desktop host's own list (`apps/desktop`, `host::windows`).
#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::time::Instant;

use egui::{
    Event, Modifiers, MouseWheelSource, MouseWheelUnit, Role, TouchPhase, Vec2, pos2, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_doc::{DeckModel, DeckOrigin, locate, locator_work};
use slideglance_viewer::View;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use support::Framed;
use support::live::{Live, frame_with};
use typecore_canvas::Zoom;
use typecore_l10n::Language;

/// A window short enough that the list holds fewer slides than the deck has.
const WINDOW: (f32, f32) = (1600.0, 320.0);

/// The top edge of the slide list in this window: the first tile stands there before the list
/// scrolls.
const LIST_TOP: f32 = 65.0;

/// Whether the list has the tile of slide `number` (from 1) in its view: a tile scrolled past the
/// list's top edge is out of it.
fn shows(h: &Harness<'static, Framed>, number: f64) -> bool {
    let first = format!("{number}");
    h.query_all_by_role(Role::ListItem).any(|n| {
        n.rect().max.y > LIST_TOP
            && n.accesskit_node()
                .label()
                .is_some_and(|label| label == first || label.starts_with(&format!("{first},")))
    })
}

/// The list is scrolled by the wheel with the slide shown unchanged; a presentation opened over
/// this one is shown from its first slide with the list at its top, whatever the first one was
/// scrolled to.
#[test]
fn the_slide_list_scroll_is_let_go_when_another_presentation_opens() {
    let dir = support::scratch("rules-d-state-scroll");
    let (first, second) = (
        support::deck_in(&dir, "first"),
        support::deck_in(&dir, "second"),
    );
    let mut v = support::viewer_in(&dir);
    v.open_path(&first);
    support::opened(&mut v);
    let mut h = support::framed(v, Language::Korean, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    assert!(shows(&h, 1.0), "the list starts at its top");

    // A trackpad gesture scrolls by what its events carry in the frame they arrive in; a wheel's
    // lines are spread over later frames by egui's smoothing, which this window's fixed clock
    // does not advance.
    let gesture = |phase, dy| Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        phase,
        source: MouseWheelSource::Trackpad,
        modifiers: Modifiers::NONE,
    };
    h.hover_at(pos2(120.0, 160.0));
    h.run();
    h.event(gesture(TouchPhase::Start, 0.0));
    h.event(gesture(TouchPhase::Move, -2000.0));
    h.run();
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.slide(), 0, "the wheel moved the list only");
    assert!(shows(&h, 3.0), "the list scrolled to the last slide");
    assert!(!shows(&h, 1.0), "and the first is out of its view");

    h.state_mut().viewer.open_path(&second);
    support::opened(&mut h.state_mut().viewer);
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.slide(), 0);
    assert!(
        shows(&h, 1.0),
        "the other presentation's list is at its top"
    );
}

/// A pasted locator is read once and resolved once, costs one content hash for each slide of the
/// deck, and calls the session for nothing: it works on the build the window already shows.
#[test]
fn a_pasted_locator_is_read_once_hashes_each_slide_once_and_calls_no_session() {
    let mut live = Live::open("rules-d-state-paste", View::Normal);
    let built = live.viewer.session().unwrap().built().unwrap();
    let deck_model = DeckModel::of(built);
    let slides = deck_model.deck.slides.len() as u64;
    let second = locate(built, 1, &[], &DeckOrigin::Folder).expect("the slide has a locator");
    assert!(second.hash.is_some(), "{second}");
    assert_eq!(live.viewer.slide(), 0);
    let work = live.viewer.session().unwrap().work();
    let before = locator_work();
    // Within a sentence, as a person pastes it from a message.
    let text = format!("please look at {second} today");
    frame_with(
        &live.ctx,
        &mut live.viewer,
        Instant::now(),
        vec![Event::Paste(text)],
    );
    let after = locator_work();
    assert_eq!(live.viewer.slide(), 1, "the paste went to the slide");
    assert_eq!(
        (
            after.reads - before.reads,
            after.resolutions - before.resolutions
        ),
        (1, 1),
        "read once, resolved once"
    );
    assert_eq!(
        after.hashes - before.hashes,
        slides,
        "one hash for each slide"
    );
    assert_eq!(
        live.viewer.session().unwrap().work(),
        work,
        "the session built, evaluated and laid out nothing"
    );
}

/// A zoomed slide larger than its space is scrolled by the window's own state, and a presentation
/// opened over this one lets that scroll position go along with the zoom.
#[test]
fn the_scroll_position_of_a_zoomed_slide_is_let_go_when_another_presentation_opens() {
    let dir = support::scratch("rules-d-state-pan");
    let mut live = Live::over(support::deck_in(&dir, "first"), View::Normal);
    live.viewer.set_zoom(Some(4.0));
    live.draw();
    let centre = pos2(760.0, 420.0);
    // A trackpad gesture scrolls by what its events carry in the frame they arrive in; a wheel's
    // lines are spread over later frames by egui's smoothing, which this window's fixed clock
    // does not advance, so a notch scrolled in some runs only.
    let gesture = |phase, dy| Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        phase,
        source: MouseWheelSource::Trackpad,
        modifiers: Modifiers::NONE,
    };
    frame_with(
        &live.ctx,
        &mut live.viewer,
        Instant::now(),
        vec![
            Event::PointerMoved(centre),
            gesture(TouchPhase::Start, 0.0),
            gesture(TouchPhase::Move, -120.0),
        ],
    );
    live.draw();
    assert_ne!(
        live.viewer.canvas().pan,
        Vec2::ZERO,
        "the slide is scrolled"
    );
    assert_eq!(live.viewer.slide(), 0, "and stays");

    let other = support::deck_in(&dir, "second");
    live.viewer.open_path(&other);
    support::opened(&mut live.viewer);
    live.draw();
    assert_eq!(live.viewer.canvas().pan, Vec2::ZERO, "the scroll position");
    assert_eq!(live.viewer.canvas().zoom, Zoom::Fit, "the zoom");
}
