//! The show's playback over the motion deck (`support::motion`): 「다음」 and 「이전」 step through
//! a slide's click steps before the slides, the transitions and the animations drawn through
//! the playback, the deck's timings, loop and kiosk settings, the presenter's preview of what
//! comes next, frames asked for only while something moves, 「애니메이션과 화면 전환」 reduced,
//! the work one step costs, what the show holds after many rounds, and an edit made while the
//! show plays.

use crate::support;
use typecore_look::fit as pseudo;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui::{
    Context, CursorIcon, Event, FullOutput, Key, Modifiers, MouseWheelSource, MouseWheelUnit,
    PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase, ViewportId, pos2,
    vec2,
};
use egui_kittest::kittest::Queryable;
use support::motion::{
    ADVANCE_MS, FADE_MS, MANY, MORPH_MS, MotionDeck, POINT_MS, RECORDED_MS, STEP_1_MS, STEP_2_MS,
    STEPS, STROKE_MS, STROKE_POINTS,
};
use support::touch::tap;
use support::{KITTEST_MARGIN, common, framed, scratch, settle};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::hosts::HostsCore;
use typecore_app::settings::Motion;
use typecore_app::settings::SettingsCore;
use typecore_draw::Item;
use typecore_l10n::Language;
use typecore_look::pace::FALLBACK_INTERVAL;
use typecore_package::deferred::PackageOrigin;
use typecore_session::DRAIN_INTERVAL;
use typecore_session::Session;
use typeslides_canvas::{MAX_LAYERS, PLAYED_BUDGET, PLAYED_SLOTS};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_panels::tokens::show::TOOLS_SHOWN;
use typeslides_playback::{At, HELD, PlaybackError, Position, Skipped, SlideTimeline};
use typeslides_render::{RenderOptions, render_slide};
use typeslides_session::SlidesSession;
use typeslides_viewer::commands::{Command, ViewerCommand};
use typeslides_viewer::presenter::{DisplayHost, DisplayInfo};
use typeslides_viewer::settings::ToolsBar;
use typeslides_viewer::{AheadLimits, READ_LIMITS, View, Viewer};

/// Whether a frame asked for the next one within a display interval, as a moving show does
/// (`typecore_look::pace`; the 60 Hz interval with no app telling the rate). A frame that
/// also lands pictures drawn ahead asks at once.
fn moves(out: &FullOutput) -> bool {
    asked(out).is_some_and(|d| d <= FALLBACK_INTERVAL)
}

/// A viewer over the motion deck `deck`, read from the folder it was written to.
fn viewer(deck: &MotionDeck, name: &str) -> Viewer {
    let dir = scratch(name);
    let root = deck.write(&dir, "motion");
    let files = typeslides_doc::read_folder(&root).unwrap();
    built(Viewer::new(Session::view_files(
        files,
        ENTRY,
        Some(common::app_fonts()),
    )))
}

/// A viewer over the motion deck exported as a PPTX file whose show settings are `show`.
fn viewer_showing(show: &str, name: &str) -> Viewer {
    let dir = scratch(name);
    let file = MotionDeck::default().pptx(&dir, "motion.pptx", show);
    let session = Session::view_pptx(
        PackageOrigin::File(file),
        &READ_LIMITS,
        Some(common::app_fonts()),
    )
    .unwrap();
    built(Viewer::new(session))
}

/// `v`, its deck built.
fn built(v: Viewer) -> Viewer {
    let session = v.session().unwrap();
    assert!(session.problem().is_none(), "{:?}", session.problem());
    assert_eq!(DeckModel::of(session.built().unwrap()).deck.slides.len(), 4);
    v
}

/// A frame at egui's input time `ms`, with `events`.
/// A time past the tools bar a show starts with, in ms (`TOOLS_SHOWN` and a frame).
const TOOLS_HIDDEN_MS: u32 = (TOOLS_SHOWN * 1000.0) as u32 + 50;

///
/// A transition that waits for the drawing threads to draw its slides is drawn again at the
/// same time once they land, as their landing wakes the window: its time passes only after.
fn frame_at(ctx: &Context, v: &mut Viewer, ms: u32, events: Vec<Event>) -> FullOutput {
    let mut output = frame_once(ctx, v, ms, events);
    let drawing = Instant::now() + Duration::from_secs(60);
    while v.show_waits() == Some(true) && Instant::now() < drawing {
        std::thread::sleep(Duration::from_millis(2));
        output = frame_once(ctx, v, ms, Vec::new());
    }
    output
}

/// Frames from `from` to `to` ms, as far apart as a frame inside a transition counts at most.
fn frames_to(ctx: &Context, v: &mut Viewer, from: u32, to: u32) -> FullOutput {
    let mut ms = from;
    loop {
        ms = to.min(ms + 100);
        let output = frame_at(ctx, v, ms, Vec::new());
        if ms == to {
            return output;
        }
    }
}

/// Frames at `ms` until what the drawing threads draw for `v` has landed.
fn drawn_by_threads(ctx: &Context, v: &mut Viewer, ms: u32) {
    let drawing = Instant::now() + Duration::from_secs(60);
    while v.canvas().cache().ahead_count().1 > 0 && Instant::now() < drawing {
        std::thread::sleep(Duration::from_millis(5));
        frame_at(ctx, v, ms, Vec::new());
    }
}

/// One frame at egui's input time `ms`, with `events`.
fn frame_once(ctx: &Context, v: &mut Viewer, ms: u32, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(f64::from(ms) / 1000.0),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic_at(ui.ctx(), Instant::now());
        v.show(ui);
    });
    output.textures_delta.clear();
    output
}

/// A press and release of `k`.
fn key(k: Key) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key: k,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        })
        .to_vec()
}

/// What the show asks for once the frames egui draws after an input have passed (egui draws
/// the frame after one with input, and one more after a frame that asked for one): the frames
/// at `ms` and `ms + 10`, the last one's answer.
fn settled(ctx: &Context, v: &mut Viewer, ms: u32) -> Option<Duration> {
    frame_at(ctx, v, ms, Vec::new());
    asked(&frame_at(ctx, v, ms + 10, Vec::new()))
}

/// When the frame asked for the next one: `None` for no frame at all.
/// The frame `v` asks for once it has drawn ahead what the next press shows, a frame each
/// 16 ms from `ms` while it asks for one to draw ahead in or the drawing threads draw for it
/// (whose landing asks for one); the time it ends at is in `ms`.
fn still(ctx: &Context, v: &mut Viewer, ms: &mut u32) -> Option<Duration> {
    let start = *ms;
    let drawing = Instant::now() + Duration::from_secs(60);
    loop {
        let out = frame_at(ctx, v, *ms, Vec::new());
        if v.canvas().cache().ahead_count().1 > 0 && Instant::now() < drawing {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        match asked(&out) {
            Some(d) if d <= Duration::from_millis(200) && *ms < start + 2000 => *ms += 16,
            other => return other,
        }
    }
}

/// The frame at `ms` once nothing is being drawn ahead: a drawing in flight, or one that has
/// just landed, asks for the frame that shows it, which is no frame the show asked for (the
/// show's count stays), so the frame is drawn again at the same time until neither holds, as
/// [`still`] waits. A frame the show asks for is returned at once.
fn drawn_ahead_at(ctx: &Context, v: &mut Viewer, ms: u32) -> FullOutput {
    let drawing = Instant::now() + Duration::from_secs(60);
    loop {
        let counted = v.show_frames_asked();
        let out = frame_at(ctx, v, ms, Vec::new());
        let drawn_ahead = v.canvas().cache().ahead_count().1 > 0
            || (asked(&out).is_some() && v.show_frames_asked() == counted);
        if drawn_ahead && Instant::now() < drawing {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        return out;
    }
}

fn asked(out: &FullOutput) -> Option<Duration> {
    let delay = out.viewport_output.get(&ViewportId::ROOT)?.repaint_delay;
    (delay != Duration::MAX).then_some(delay)
}

/// The slide, step and time the show stands at; `None` for a transition or the end.
fn step(v: &Viewer) -> Option<(usize, usize, u32)> {
    match v.show_position()? {
        Position::Step { slide, step, t, .. } => Some((*slide, *step, *t)),
        Position::Transition { .. } | Position::End => None,
    }
}

fn in_transition(v: &Viewer) -> Option<(usize, u32)> {
    match v.show_position()? {
        Position::Transition { slide, t, .. } => Some((*slide, *t)),
        _ => None,
    }
}

/// The keys of the groups drawing the shapes slide `slide`'s effects target.
fn animated(v: &Viewer, slide: usize) -> BTreeSet<String> {
    let deck = &DeckModel::of(v.session().unwrap().built().unwrap()).deck;
    let timeline = SlideTimeline::read(deck, slide).unwrap();
    let targets = timeline.targets();
    timeline
        .state(&At::step(0, 0))
        .shapes
        .keys()
        .filter_map(|spid| targets.get(spid))
        .map(|t| t.key.clone())
        .collect()
}

/// The keys of the top-level groups of slide `slide` drawn at rest.
fn elements(v: &Viewer, slide: usize) -> Vec<String> {
    let deck = &DeckModel::of(v.session().unwrap().built().unwrap()).deck;
    let rendered = render_slide(deck, slide, &RenderOptions::default()).unwrap();
    rendered
        .list
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Group(g) => g.key.as_ref().map(|k| k.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

fn slide_key(v: &Viewer, slide: usize) -> String {
    DeckModel::of(v.session().unwrap().built().unwrap())
        .deck
        .slides[slide]
        .key
        .clone()
}

#[test]
fn the_next_command_steps_through_the_click_steps_before_the_slides() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-steps");
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    assert_eq!(step(&v), Some((0, 0, 0)));
    frame_at(&ctx, &mut v, 10, key(Key::Space));
    assert_eq!(
        in_transition(&v).map(|(s, _)| s),
        Some(1),
        "the fade into slide 2"
    );
    let mut ms = 10;
    while in_transition(&v).is_some() {
        ms += 50;
        frame_at(&ctx, &mut v, ms, Vec::new());
        assert!(ms < 10 + FADE_MS + 200, "the fade ends");
    }
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((1, 0)));
    frame_at(&ctx, &mut v, ms + 10, key(Key::ArrowRight));
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((1, 1)),
        "the first click step"
    );
    frame_at(&ctx, &mut v, ms + 20, key(Key::N));
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((1, 2)),
        "the second click step"
    );
    frame_at(&ctx, &mut v, ms + 30, key(Key::ArrowLeft));
    assert_eq!(
        step(&v),
        Some((1, 1, STEP_1_MS)),
        "back: the step before at its end"
    );
    frame_at(&ctx, &mut v, ms + 40, key(Key::Space));
    frame_at(&ctx, &mut v, ms + 50, key(Key::Space));
    assert_eq!(
        in_transition(&v).map(|(s, _)| s),
        Some(2),
        "then the next slide"
    );
    frame_at(&ctx, &mut v, ms + 60, key(Key::ArrowLeft));
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((1, 2)),
        "back from the transition: the slide before at its last step"
    );
    assert_eq!(v.showing(), Some(1));
}

/// Steps the show of `v` from slide 1 onto slide 2's first step, the fade into it played to
/// its end; the time it stands at, in ms.
fn onto_steps(ctx: &Context, v: &mut Viewer) -> u32 {
    v.set_view(View::Show);
    frame_at(ctx, v, 0, Vec::new());
    frame_at(ctx, v, 10, key(Key::Space));
    let mut ms = 10;
    while in_transition(v).is_some() {
        ms += 50;
        frame_at(ctx, v, ms, Vec::new());
        assert!(ms < 10 + FADE_MS + 500, "the fade ends");
    }
    ms
}

#[test]
fn the_change_out_of_a_slide_that_cannot_be_drawn_names_no_error_on_the_slide_it_comes_into() {
    let ctx = Context::default();
    let dir = scratch("play-failed-outgoing");
    let deck = MotionDeck {
        broken: Some(1),
        ..MotionDeck::default()
    };
    let file = deck.pptx(&dir, "broken.pptx", r#"<p:showPr loop="0"/>"#);
    let session = Session::view_pptx(
        PackageOrigin::File(file),
        &READ_LIMITS,
        Some(common::app_fonts()),
    )
    .unwrap();
    let mut v = built(Viewer::new(session));
    v.set_view(View::Show);
    let mut ms = 0;
    let drawing = Instant::now() + Duration::from_secs(60);
    while v.slide_problem().is_none() {
        assert!(
            Instant::now() < drawing,
            "slide 1 never said it cannot be drawn"
        );
        std::thread::sleep(Duration::from_millis(5));
        ms += 16;
        frame_at(&ctx, &mut v, ms, Vec::new());
    }
    let first = v.slide_problem().cloned();
    ms += 10;
    frame_at(&ctx, &mut v, ms, key(Key::Space));
    assert_eq!(
        in_transition(&v).map(|(s, _)| s),
        Some(1),
        "the fade into slide 2"
    );
    let played = v.canvas().played().work().played;
    ms += FADE_MS / 2;
    frame_at(&ctx, &mut v, ms, Vec::new());
    assert_eq!(
        v.slide_problem().cloned(),
        first,
        "the change names no error on slide 2: it only says slide 1 cannot be drawn"
    );
    assert!(
        v.canvas().played().work().played > played,
        "the fade is drawn through the playback, from black"
    );
    frames_to(&ctx, &mut v, ms, ms + FADE_MS);
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((1, 0)));
    assert_eq!(v.slide_problem().cloned(), first);
}

#[test]
fn a_slide_that_cannot_be_drawn_stands_as_its_card_through_the_change_into_it() {
    let dir = scratch("play-failed-incoming");
    let deck = MotionDeck {
        broken: Some(2),
        ..MotionDeck::default()
    };
    let file = deck.pptx(&dir, "broken.pptx", r#"<p:showPr loop="0"/>"#);
    let session = Session::view_pptx(
        PackageOrigin::File(file),
        &READ_LIMITS,
        Some(common::app_fonts()),
    )
    .unwrap();
    let mut v = built(Viewer::new(session));
    v.set_view(View::Show);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    h.run();
    h.key_press(Key::Space);
    h.step();
    assert_eq!(
        in_transition(&h.state().viewer).map(|(s, _)| s),
        Some(1),
        "the fade into slide 2"
    );
    h.get_by_role_and_label(Role::Image, "슬라이드 2를 그리지 못했습니다");
}

#[test]
fn a_line_with_no_height_wipes_in_without_the_slide_failing_to_draw() {
    let ctx = Context::default();
    let deck = MotionDeck {
        line: true,
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-line-wipe");
    let mut ms = onto_steps(&ctx, &mut v);
    for click in 1..=3 {
        ms += 10;
        frame_at(&ctx, &mut v, ms, key(Key::Space));
        // Half way through the step's effect, and at its end.
        for part in [STEP_1_MS / 2, STEP_1_MS + 20] {
            ms += part;
            frame_at(&ctx, &mut v, ms, Vec::new());
            assert_eq!(
                v.slide_problem(),
                None,
                "click {click}, {part} ms in: the slide is drawn"
            );
        }
    }
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((1, 3)));
}

/// A computer with a main display and a projector, which puts a show on two screens.
struct TwoDisplays;

impl DisplayHost for TwoDisplays {
    fn displays(&self) -> Vec<DisplayInfo> {
        ["Built-in Display", "Projector"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| DisplayInfo {
                name: name.to_owned(),
                main: i == 0,
            })
            .collect()
    }
}

#[test]
fn the_slide_on_each_screen_and_the_preview_keep_their_layers_between_frames() {
    let ctx = Context::default();
    // The show's second window is run, as an app that opens windows of its own runs it.
    ctx.set_embed_viewports(false);
    let mut v = viewer(&MotionDeck::default(), "play-two-screens");
    v.set_display_host(Arc::new(TwoDisplays));
    v.set_view(View::Presenter);
    frame_at(&ctx, &mut v, 0, Vec::new());
    let mut ms = 10;
    frame_at(&ctx, &mut v, ms, key(Key::Space));
    while in_transition(&v).is_some() {
        ms += 50;
        frame_at(&ctx, &mut v, ms, Vec::new());
        assert!(ms < 10 + FADE_MS + 500, "the fade ends");
    }
    // Half way through the first step's effect, with the time held where it is.
    ms += 10;
    frame_at(&ctx, &mut v, ms, key(Key::Space));
    ms += STEP_1_MS / 2;
    for _ in 0..4 {
        frame_at(&ctx, &mut v, ms, Vec::new());
    }
    assert_eq!(
        v.canvas().played().held().0,
        PLAYED_SLOTS,
        "the slide on both screens and the preview are each a place"
    );
    let layers = v.canvas().played().work().layers;
    for _ in 0..6 {
        frame_at(&ctx, &mut v, ms, Vec::new());
    }
    assert_eq!(
        v.canvas().played().work().layers,
        layers,
        "frames at one time rasterise nothing: the places do not release each other's layers"
    );
}

#[test]
fn a_slide_drawn_without_an_element_says_so_once_however_many_frames_repeat_it() {
    let mut v = viewer(&MotionDeck::default(), "play-skipped");
    let left_out = [Skipped {
        key: "steps/a".to_owned(),
        error: PlaybackError::SizeMismatch,
    }];
    for _ in 0..500 {
        v.drew_without(1, &left_out);
    }
    assert_eq!(
        v.skipped_causes().len(),
        1,
        "500 frames of one cause are one record"
    );
    assert_eq!(
        v.slide_problem().map(|m| m.key),
        Some(typeslides_viewer::keys::VIEWER_SLIDE_PARTIAL),
        "the status line says the slide is drawn without an element"
    );
    v.drew(1, None);
    assert_eq!(v.slide_problem(), None, "a slide drawn whole takes it back");
    v.drew_without(
        1,
        &[Skipped {
            key: "steps/b".to_owned(),
            error: PlaybackError::TooManyEntries,
        }],
    );
    assert_eq!(
        v.skipped_causes().len(),
        2,
        "another cause is another record"
    );
}

#[test]
fn a_slide_drawn_without_an_element_is_told_by_one_bar_the_window_names_once() {
    let mut v = viewer(&MotionDeck::default(), "play-skipped-bar");
    let left_out = [Skipped {
        key: "steps/a".to_owned(),
        error: PlaybackError::SizeMismatch,
    }];
    for _ in 0..200 {
        v.drew_without(1, &left_out);
    }
    let bar = v.bar().expect("the window shows a bar");
    assert_eq!(bar.kind, typecore_look::widgets::MessageKind::Info);
    assert_eq!(
        bar.message.key,
        typeslides_viewer::keys::VIEWER_SLIDE_PARTIAL
    );
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    h.run();
    let said = "슬라이드 2에서 효과를 그리지 못한 요소는 빼고 그렸습니다.";
    assert_eq!(
        h.query_all_by_label(said).count(),
        1,
        "the bar is named once, for 200 frames of one cause"
    );
    // The same cause again tells nothing more.
    h.state_mut().viewer.drew_without(1, &left_out);
    h.run();
    assert_eq!(h.query_all_by_label(said).count(), 1);
}

#[test]
fn the_show_starts_with_the_first_slides_transition_from_black() {
    let ctx = Context::default();
    let deck = MotionDeck {
        opening: true,
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-opening");
    v.set_view(View::Show);
    let out = frame_at(&ctx, &mut v, 0, Vec::new());
    assert_eq!(
        in_transition(&v),
        Some((0, 0)),
        "the show opens with slide 1's fade"
    );
    assert_eq!(asked(&out), Some(Duration::ZERO), "the fade moves");
    frames_to(&ctx, &mut v, 0, FADE_MS / 2);
    assert_eq!(in_transition(&v), Some((0, FADE_MS / 2)));
    assert_eq!(
        v.canvas().played().work().played,
        4,
        "each frame of the fade drawn through the playback, from black"
    );
    frames_to(&ctx, &mut v, FADE_MS / 2, FADE_MS + 20);
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((0, 0)),
        "the fade ends on the slide's first step"
    );
}

#[test]
fn a_transition_is_drawn_through_the_playback_between_the_two_slides() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-transition");
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    let still = v.canvas().played().work();
    assert_eq!(still.played, 0, "a slide at rest is its picture at rest");
    frame_at(&ctx, &mut v, 10, key(Key::Space));
    assert_eq!(
        in_transition(&v),
        Some((1, 0)),
        "the fade starts at the press"
    );
    // The fade's frames: each one a position the playback answered and drew, the press's
    // frame the first.
    let mut frames = 1;
    for ms in [60, 160, 260, 360, 460] {
        let out = frame_at(&ctx, &mut v, ms, Vec::new());
        let (slide, t) = in_transition(&v).expect("in the fade");
        assert_eq!((slide, t), (1, ms - 10));
        assert!(moves(&out), "a transition moves: {:?}", asked(&out));
        frames += 1;
    }
    let fade = v.canvas().played().work();
    assert_eq!(
        fade.played - still.played,
        frames,
        "one played picture a frame"
    );
    assert!(
        fade.layers - still.layers <= 4 && fade.composed - still.composed >= frames - 1,
        "each slide rasterised once and composed from its picture as it fades, and the two \
         layers of the step it ends on drawn ahead: {still:?} {fade:?}"
    );
    assert!(
        v.canvas()
            .played()
            .rastered(&slide_key(&v, 1), &elements(&v, 1)[0])
            > 0,
        "the change is drawn from the incoming slide's elements"
    );
    frame_at(&ctx, &mut v, 10 + FADE_MS + 20, Vec::new());
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((1, 0)),
        "the fade ends on the slide's first step"
    );
}

#[test]
fn a_still_show_draws_the_next_slide_ahead_and_its_change_rasterises_nothing_new() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-ahead");
    v.set_view(View::Show);
    // Slide 1 stands still: its frames draw the fade into slide 2 ahead, its layers drawn by
    // the drawing threads and uploaded a few a frame, asking for the next frame while some
    // are left.
    let mut ms = 0;
    still(&ctx, &mut v, &mut ms);
    let ahead = v.canvas().played().work();
    assert!(ahead.prepared > 0, "the change drawn ahead: {ahead:?}");
    assert_eq!(ahead.played, 0, "nothing played on the screen yet");
    let out = frame_at(&ctx, &mut v, ms, key(Key::Space));
    assert!(in_transition(&v).is_some(), "the fade starts at the press");
    assert_eq!(asked(&out), Some(Duration::ZERO), "the fade moves");
    let pressed = v.canvas().played().work();
    assert_eq!(
        pressed.layers, ahead.layers,
        "the press's frame composes what was drawn ahead: {ahead:?} {pressed:?}"
    );
}

#[test]
fn a_host_sharing_its_thread_draws_ahead_no_layout_and_no_large_raster() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-ahead-limits");
    // The web page's limits: slides already laid out only, rasters of at most 4096 pixels.
    v.set_ahead(AheadLimits {
        layers: 1,
        lay_out: false,
        pixels: Some(4096),
    });
    v.set_view(View::Show);
    let mut ms = 0;
    for _ in 0..20 {
        frame_at(&ctx, &mut v, ms, Vec::new());
        ms += 16;
    }
    // Slides at rest are drawn by the canvas's threads where it has them, off the window's
    // thread whatever its limits; the change into slide 2 is drawn in frames, which the limits
    // keep from laying slide 2 out or rasterising its layers.
    let played = v.canvas().played().work();
    assert_eq!(played.prepared, 0, "nothing rasterised ahead: {played:?}");
    // Laid out once (shown and left), slide 2's change still draws ahead no whole-slide raster.
    frame_at(&ctx, &mut v, ms, key(Key::Space));
    for _ in 0..40 {
        ms += 16;
        frame_at(&ctx, &mut v, ms, Vec::new());
    }
    frame_at(&ctx, &mut v, ms, key(Key::ArrowLeft));
    frame_at(&ctx, &mut v, ms, key(Key::ArrowLeft));
    let before = v.canvas().played().work();
    for _ in 0..20 {
        ms += 16;
        frame_at(&ctx, &mut v, ms, Vec::new());
    }
    assert_eq!(v.showing(), Some(0));
    assert_eq!(
        v.canvas().played().work().prepared,
        before.prepared,
        "no raster past the limit drawn ahead"
    );
}

#[test]
fn a_still_show_draws_the_previous_slide_ahead_and_going_back_draws_nothing_new() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-back-ahead");
    v.go_to(3);
    v.set_view(View::Show);
    // Slide 4 stands still on its first step: its frames draw ahead slide 3 as a press back
    // shows it, at the step it ended on, once the drawing threads have drawn it.
    let mut ms = 0;
    for _ in 0..20 {
        frame_at(&ctx, &mut v, ms, Vec::new());
        ms += 16;
    }
    drawn_by_threads(&ctx, &mut v, ms);
    assert_eq!(v.showing(), Some(3));
    let before = v.canvas().cache().work();
    let ahead = v.canvas().played().work();
    frame_at(&ctx, &mut v, ms, key(Key::ArrowLeft));
    assert_eq!(v.showing(), Some(2), "back to slide 3");
    let after = v.canvas().cache().work();
    assert_eq!(
        after.rastered, before.rastered,
        "slide 3 was drawn ahead: {before:?} {after:?}"
    );
    assert_eq!(
        v.canvas().played().work(),
        ahead,
        "the press's frame draws nothing ahead"
    );

    // Back from slide 2's first step to slide 1, which the fade into slide 2 leaves: the press's
    // frame shows slide 1 and draws nothing ahead; the show stands still again first.
    let mut v = viewer(&MotionDeck::default(), "play-back-still");
    v.go_to(1);
    v.set_view(View::Show);
    let mut ms = 0;
    for _ in 0..60 {
        frame_at(&ctx, &mut v, ms, Vec::new());
        ms += 16;
    }
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((1, 0)));
    let ahead = v.canvas().played().work();
    frame_at(&ctx, &mut v, ms, key(Key::ArrowLeft));
    assert_eq!(v.showing(), Some(0), "back to slide 1");
    assert_eq!(
        v.canvas().played().work(),
        ahead,
        "the press's frame draws nothing ahead: the show stands still again first"
    );
}

#[test]
fn an_animation_is_drawn_by_its_state_and_a_step_rasterises_only_the_shape_it_moves() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-animation");
    let mut ms = onto_steps(&ctx, &mut v);
    let slide = slide_key(&v, 1);
    let moving = animated(&v, 1);
    assert_eq!(moving.len(), 2, "a and b: {moving:?}");
    let elements = elements(&v, 1);
    let still: Vec<&String> = elements.iter().filter(|k| !moving.contains(*k)).collect();
    assert!(still.len() >= 3, "the title, fixed and kept: {still:?}");
    frame_at(&ctx, &mut v, ms + 10, key(Key::Space));
    ms += 10;
    let before = v.canvas().played().work();
    // The fade of `a` over its second: ten frames, each moving it.
    let mut frames = 0;
    for _ in 0..10 {
        ms += 100;
        let out = frame_at(&ctx, &mut v, ms, Vec::new());
        frames += 1;
        if frames < 10 {
            assert!(moves(&out), "the fade moves: {:?}", asked(&out));
        }
    }
    let after = v.canvas().played().work();
    let a: Vec<u64> = moving
        .iter()
        .map(|k| v.canvas().played().rastered(&slide, k))
        .collect();
    for key in &still {
        assert_eq!(
            v.canvas().played().rastered(&slide, key),
            1,
            "{key} does not move: drawn once in the scene"
        );
    }
    assert!(
        a.iter().all(|n| *n <= 2),
        "the fading shape rasterised once, not every frame it moved: {a:?}"
    );
    assert!(
        after.composed - before.composed >= frames - 1,
        "the fading shape composed from its picture every frame it moved, the last at rest: \
         {before:?} {after:?}"
    );
    assert!(
        after.layers == before.layers,
        "a frame of the step rasterises nothing: {before:?} {after:?}"
    );
    assert_eq!(step(&v), Some((1, 1, STEP_1_MS)), "settled at its end");
    // Settled: frames draw nothing again.
    let settled = v.canvas().played().work();
    for _ in 0..5 {
        ms += 100;
        frame_at(&ctx, &mut v, ms, Vec::new());
    }
    assert_eq!(v.canvas().played().work().layers, settled.layers);
}

#[test]
fn a_recorded_stroke_grows_point_by_point_and_a_frame_of_it_rasterises_its_ink_alone() {
    let ctx = Context::default();
    let deck = MotionDeck {
        recorded: true,
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-recorded-ink");
    v.set_view(View::Show);
    // The first frame draws the slide, which is no time of the show; the next is a frame of the
    // screen later.
    frame_at(&ctx, &mut v, 0, Vec::new());
    frame_at(&ctx, &mut v, 16, Vec::new());
    let slide = slide_key(&v, 0);
    let ink = {
        let deck = &DeckModel::of(v.session().unwrap().built().unwrap()).deck;
        let timeline = SlideTimeline::read(deck, 0)
            .unwrap()
            .with_recorded_ink(deck, 0);
        let keys: Vec<String> = timeline.recorded_keys().map(str::to_owned).collect();
        assert_eq!(keys.len(), 1, "one part of ink: {keys:?}");
        keys[0].clone()
    };
    let elements = elements(&v, 0);
    assert!(elements.contains(&ink), "{ink} in {elements:?}");
    let rastered = |v: &Viewer| {
        let played = v.canvas().played();
        let others: Vec<u64> = elements
            .iter()
            .filter(|k| **k != ink)
            .map(|k| played.rastered(&slide, k))
            .collect();
        (played.rastered(&slide, &ink), others)
    };
    // Before its first point the part draws nothing, and the show waits for it.
    let out = frame_at(&ctx, &mut v, STROKE_MS - 10, Vec::new());
    assert!(
        asked(&out).is_some_and(|d| d <= Duration::from_millis(10)),
        "a frame at the stroke's start: {:?}",
        asked(&out)
    );
    let (drawn, still) = rastered(&v);
    // The layers the frames themselves rasterised: what comes next is drawn ahead meanwhile.
    let shown = |v: &Viewer| {
        let work = v.canvas().played().work();
        work.layers - work.prepared
    };
    let layers = shown(&v);
    for point in 0..STROKE_POINTS {
        let at = STROKE_MS + POINT_MS * point;
        frame_at(&ctx, &mut v, at, Vec::new());
        // Between two points nothing changes.
        let out = drawn_ahead_at(&ctx, &mut v, at + POINT_MS / 2);
        let last = point + 1 == STROKE_POINTS;
        assert_eq!(
            asked(&out).is_some_and(|d| d <= Duration::from_millis(u64::from(POINT_MS / 2))),
            !last,
            "a frame at the next point: {:?}",
            asked(&out)
        );
        let more = u64::from(point) + 1;
        assert_eq!(
            rastered(&v),
            (drawn + more, still.clone()),
            "point {point}: the ink alone"
        );
        assert_eq!(shown(&v), layers + more);
    }
    const { assert!(STROKE_MS + POINT_MS * STROKE_POINTS < RECORDED_MS) };
    assert_eq!(step(&v).map(|(s, ..)| s), Some(0), "still on the slide");
}

#[test]
fn a_step_rasterises_as_much_after_many_steps_as_after_the_first() {
    let ctx = Context::default();
    let deck = MotionDeck {
        many: true,
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-many");
    let mut ms = onto_steps(&ctx, &mut v);
    // Each click fades in one more shape over half a second; the shapes faded in before rest,
    // and past the layers the cache keeps apart each is folded onto the layer below it.
    let mut per_step = Vec::new();
    for _ in 0..MANY {
        let before = v.canvas().played().work();
        ms += 10;
        frame_at(&ctx, &mut v, ms, key(Key::Space));
        for _ in 0..4 {
            ms += 200;
            frame_at(&ctx, &mut v, ms, Vec::new());
        }
        let after = v.canvas().played().work();
        // What is drawn ahead of the next scene is not this step's drawing.
        per_step.push((
            (after.layers - before.layers) - (after.prepared - before.prepared),
            (after.items - before.items) - (after.prepared_items - before.prepared_items),
        ));
    }
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((1, MANY)),
        "every shape faded in"
    );
    // On the last step the change into the next slide is drawn ahead on a thread, and what of it has
    // landed in these frames is counted with the step's own: that step is left out.
    per_step.pop();
    // One step, the first fold, draws the layer below again to keep its pixels for the folds.
    let heavy: Vec<usize> = per_step
        .iter()
        .enumerate()
        .filter(|(_, (layers, items))| *layers > 3 || *items > 3)
        .map(|(k, _)| k)
        .collect();
    assert!(
        heavy.len() <= 1 && per_step.iter().all(|(_, items)| *items <= 6),
        "each step rasterises its own shape and folds what settles, not the shapes before: \
         {heavy:?} {per_step:?}"
    );
    assert!(
        v.canvas().played().work().folded >= (MANY - MAX_LAYERS) as u64,
        "the shapes past the layers kept apart folded: {:?}",
        v.canvas().played().work()
    );
}

#[test]
fn large_shapes_faded_in_together_never_hold_more_than_the_budget() {
    let ctx = Context::default();
    let deck = MotionDeck {
        large: true,
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-large");
    // 2560 by 1600 pixels: each shape's layer takes about 10 MiB.
    ctx.set_pixels_per_point(2.0);
    let mut ms = onto_steps(&ctx, &mut v);
    ms += 10;
    frame_at(&ctx, &mut v, ms, key(Key::Space));
    for _ in 0..2 {
        ms += 100;
        frame_at(&ctx, &mut v, ms, Vec::new());
        let work = v.canvas().played().work();
        assert!(
            work.peak <= PLAYED_BUDGET,
            "{} bytes held at an allocation, past the budget: {work:?}",
            work.peak
        );
    }
    assert!(
        v.canvas().played().work().played > 0,
        "the fades drawn played"
    );
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((1, 1)));
}

#[test]
fn an_idle_show_asks_for_no_frame_and_a_moving_one_for_every_frame() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-pacing");
    v.set_view(View::Show);
    // The first frames take the whole screen, which asks for the frame after, and show the
    // tools bar, which asks for the frame it hides at; then frames are asked for while the
    // change into slide 2 is drawn ahead, a few layers each, and no more.
    frame_at(&ctx, &mut v, 0, Vec::new());
    let mut ms = TOOLS_HIDDEN_MS;
    assert_eq!(
        still(&ctx, &mut v, &mut ms),
        None,
        "drawn ahead, then no frame"
    );
    let asked_before = v.show_frames_asked().unwrap();
    for ms in [ms + 50, ms + 150, ms + 5000] {
        let out = drawn_ahead_at(&ctx, &mut v, ms);
        assert_eq!(
            asked(&out),
            None,
            "slide 1 stands still: no frame asked for"
        );
    }
    assert_eq!(v.show_frames_asked(), Some(asked_before), "counted: none");
    let mut ms = onto_steps(&ctx, &mut v);
    frame_at(&ctx, &mut v, ms + 10, key(Key::Space));
    ms += 10;
    let moving = v.show_frames_asked().unwrap();
    for _ in 0..5 {
        ms += 100;
        let out = frame_at(&ctx, &mut v, ms, Vec::new());
        assert!(moves(&out), "{:?}", asked(&out));
    }
    assert_eq!(
        v.show_frames_asked(),
        Some(moving + 5),
        "one a frame while it moves"
    );
    ms += STEP_1_MS;
    frame_at(&ctx, &mut v, ms, Vec::new());
    // Past the tools bar the show started with, which asks for the frame it hides at.
    ms = (ms + 100).max(TOOLS_HIDDEN_MS);
    assert_eq!(still(&ctx, &mut v, &mut ms), None, "settled: no frame");
}

#[test]
fn a_slide_moves_on_by_its_timing_and_the_frame_is_asked_for_when_it_is_due() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-timed");
    let mut ms = onto_steps(&ctx, &mut v);
    for _ in 0..3 {
        ms += 10;
        frame_at(&ctx, &mut v, ms, key(Key::Space));
    }
    let began = ms;
    while in_transition(&v).is_some() {
        ms += 50;
        frame_at(&ctx, &mut v, ms, Vec::new());
        assert!(ms < began + 1000, "the push ends");
    }
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((2, 0)),
        "the timed slide"
    );
    // What the slide draws ahead lands and is uploaded first, a frame each at once. A drawing thread
    // asks for its frame after it has handed its page over, so that can come once the page is shown.
    drawn_by_threads(&ctx, &mut v, ms);
    let drawing = Instant::now() + Duration::from_secs(60);
    let due = loop {
        let due = asked(&frame_at(&ctx, &mut v, ms + 1, Vec::new())).expect("the advance is due");
        if !due.is_zero() || Instant::now() >= drawing {
            break due;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(
        due > Duration::from_millis(u64::from(ADVANCE_MS) - 200)
            && due <= Duration::from_millis(u64::from(ADVANCE_MS)),
        "asked for at the time it moves on: {due:?}"
    );
    frame_at(&ctx, &mut v, ms + ADVANCE_MS + 60, Vec::new());
    assert_eq!(v.showing(), Some(3), "moved on by itself");
}

#[test]
fn rehearsed_timings_are_not_used_when_the_deck_turns_them_off() {
    let ctx = Context::default();
    let mut v = viewer_showing(r#"<p:showPr useTimings="0"/>"#, "play-no-timings");
    let mut ms = onto_steps(&ctx, &mut v);
    for _ in 0..3 {
        ms += 10;
        frame_at(&ctx, &mut v, ms, key(Key::Space));
    }
    for _ in 0..40 {
        ms += 100;
        frame_at(&ctx, &mut v, ms, Vec::new());
    }
    assert_eq!(v.showing(), Some(2), "stays on the timed slide");
}

#[test]
fn a_looping_show_goes_from_its_last_slide_to_its_first_and_a_kiosk_restarts_alone() {
    let ctx = Context::default();
    let mut v = viewer_showing(r#"<p:showPr loop="1"/>"#, "play-loop");
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    frame_at(&ctx, &mut v, 5, key(Key::End));
    assert_eq!(v.showing(), Some(3));
    frame_at(&ctx, &mut v, 10, key(Key::Space));
    assert_eq!(v.showing(), Some(0), "past the last slide, the first again");

    let mut v = viewer_showing(
        r#"<p:showPr><p:kiosk restart="2000"/></p:showPr>"#,
        "play-kiosk",
    );
    v.go_to(2);
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    frame_at(&ctx, &mut v, 10, key(Key::Space));
    assert_eq!(v.showing(), Some(2), "a kiosk show takes no click");
    // The show starts with slide 3's push, then its time runs.
    frames_to(&ctx, &mut v, 10, FADE_MS + ADVANCE_MS + 50);
    assert_eq!(v.showing(), Some(3), "it moves on by its timings");
    let out = frame_at(&ctx, &mut v, FADE_MS + ADVANCE_MS + 100, Vec::new());
    let due = asked(&out).expect("the restart is due");
    assert!(due <= Duration::from_millis(2000 - 1000), "{due:?}");
    frame_at(&ctx, &mut v, 2010, Vec::new());
    assert_eq!(
        v.showing(),
        Some(0),
        "two seconds without input: from the start"
    );
}

/// The deck decides where its show is seen: one that asks for a show browsed in a window starts
/// it in the reading view, from the first slide and from the slide shown, and goes back to the
/// normal view when it ends.
#[test]
fn a_show_browsed_in_a_window_starts_in_the_reading_view() {
    let ctx = Context::default();
    let mut v = viewer_showing("<p:showPr><p:browse/></p:showPr>", "play-browsed");
    v.go_to(1);
    for (command, slide) in [
        (ViewerCommand::FromStart, 0),
        (ViewerCommand::FromCurrent, 1),
    ] {
        assert!(v.run(&ctx, Command::Product(command)), "{command:?}");
        assert_eq!(v.view(), View::Reading, "{command:?}");
        frame_at(&ctx, &mut v, 0, Vec::new());
        assert_eq!(v.showing(), Some(slide), "{command:?}");
        frame_at(&ctx, &mut v, 5, key(Key::Escape));
        assert_eq!(v.view(), View::Normal, "{command:?}");
        v.go_to(1);
    }
}

#[test]
fn a_kiosk_restarts_while_a_transition_waits_for_its_slides() {
    let ctx = Context::default();
    let mut v = viewer_showing(
        r#"<p:showPr><p:kiosk restart="2000"/></p:showPr>"#,
        "play-kiosk-waiting",
    );
    v.go_to(2);
    v.set_view(View::Show);
    // The show starts with slide 3's push, whose slides the drawing threads draw: the frame
    // after its first is the first the push could play in.
    frame_once(&ctx, &mut v, 0, Vec::new());
    assert!(in_transition(&v).is_some(), "the push into slide 3");
    assert_eq!(v.show_waits(), Some(true), "it waits for its slides");
    // No frame drew the push before the restart is due.
    frame_once(&ctx, &mut v, 2010, Vec::new());
    assert_eq!(
        v.showing(),
        Some(0),
        "two seconds without input: from the start, waiting or not"
    );
}

#[test]
fn reduced_motion_draws_each_step_at_its_end_and_skips_the_transitions() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-reduced");
    v.change_settings(|s| s.motion = Motion::Reduce);
    assert!(v.reduced_motion());
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    frame_at(&ctx, &mut v, 10, key(Key::Space));
    assert_eq!(in_transition(&v), None, "no fade");
    assert_eq!(step(&v), Some((1, 0, 0)));
    frame_at(&ctx, &mut v, 20, key(Key::Space));
    assert_eq!(
        step(&v),
        Some((1, 1, STEP_1_MS)),
        "the step drawn at its end"
    );
    // Past the tools bar the show started with, which asks for the frame it hides at.
    let t = TOOLS_HIDDEN_MS;
    assert_eq!(settled(&ctx, &mut v, t), None, "nothing moves");
    frame_at(&ctx, &mut v, t + 40, key(Key::Space));
    assert_eq!(step(&v), Some((1, 2, STEP_2_MS)));
    // The timed slide still moves on by itself, without its push.
    frame_at(&ctx, &mut v, t + 50, key(Key::Space));
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((2, 0)));
    let out = frame_at(&ctx, &mut v, t + 60, Vec::new());
    assert!(asked(&out).is_some(), "the advance is still due");
    frame_at(&ctx, &mut v, t + 60 + ADVANCE_MS, Vec::new());
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((3, 0)));

    // Following the system: reduced while it asks, played again when it stops.
    let mut v = viewer(&MotionDeck::default(), "play-system");
    assert_eq!(v.settings().motion, Motion::System);
    v.set_system_motion(true);
    assert!(v.reduced_motion());
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    frame_at(&ctx, &mut v, 10, key(Key::Space));
    assert_eq!(step(&v), Some((1, 0, 0)), "no fade while the system asks");
    v.set_system_motion(false);
    frame_at(&ctx, &mut v, 20, key(Key::Space));
    assert_eq!(step(&v), Some((1, 1, 0)), "the step plays from its start");
}

#[test]
fn the_presenter_previews_the_next_step_at_its_end_then_the_next_slide_at_its_start() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-preview");
    let mut ms = onto_steps(&ctx, &mut v);
    v.set_view(View::Normal);
    v.go_to(1);
    v.set_view(View::Presenter);
    // The show starts with slide 2's fade.
    ms += 10;
    frame_at(&ctx, &mut v, ms, Vec::new());
    frames_to(&ctx, &mut v, ms, ms + FADE_MS + 20);
    ms += FADE_MS + 20;
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((1, 0)));
    assert_eq!(
        v.show_preview(),
        Some((1, 1, STEP_1_MS)),
        "step 1 at its end"
    );
    frame_at(&ctx, &mut v, ms + 10, key(Key::Space));
    assert_eq!(
        v.show_preview(),
        Some((1, 2, STEP_2_MS)),
        "step 2 at its end"
    );
    frame_at(&ctx, &mut v, ms + 20, key(Key::Space));
    assert_eq!(
        v.show_preview(),
        Some((2, 0, 0)),
        "after the last step: the next slide at its start"
    );
    let played = v.canvas().played().held();
    // The next slide at its start stands at rest: the preview shows its picture, and what its
    // place drew played before is let go. Beside the slide shown is the push into the next
    // slide, drawn ahead from the moment the last step played.
    assert_eq!(
        played.0, 2,
        "the slide shown and the change drawn ahead, the preview at rest: {played:?}"
    );
    frame_at(&ctx, &mut v, ms + 30, key(Key::End));
    assert_eq!(v.show_preview(), None, "after the last slide: the end");
}

#[test]
fn many_rounds_of_the_show_leave_what_it_holds_flat() {
    let ctx = Context::default();
    let mut v = viewer(&MotionDeck::default(), "play-rounds");
    let mut ms = 0;
    let mut held = Vec::new();
    for round in 0..8 {
        let view = if round % 2 == 0 {
            View::Show
        } else {
            View::Presenter
        };
        v.go_to(0);
        v.set_view(view);
        // Each frame's drawing threads land before the next, so every round draws the same.
        for _ in 0..12 {
            ms += 10;
            frame_at(&ctx, &mut v, ms, key(Key::Space));
            drawn_by_threads(&ctx, &mut v, ms);
            for _ in 0..4 {
                ms += 150;
                frame_at(&ctx, &mut v, ms, Vec::new());
                drawn_by_threads(&ctx, &mut v, ms);
            }
        }
        held.push((
            v.canvas().played().held().0,
            v.canvas().played().held().1,
            v.canvas().played().rests(),
            v.canvas().cache().drawn_count(),
            v.show_timelines(),
        ));
        frame_at(&ctx, &mut v, ms + 5, key(Key::Escape));
        ms += 5;
        assert_eq!(v.view(), View::Normal, "round {round} ends");
    }
    // From the third round on, each round holds what the round of its view before it held.
    for i in 4..held.len() {
        assert_eq!(held[i], held[i - 2], "round {i}: {held:?}");
    }
    for h in &held {
        assert!(h.0 <= PLAYED_SLOTS, "{held:?}");
        assert!(h.2 <= PLAYED_SLOTS + 1, "{held:?}");
        assert!(h.4.is_none_or(|n| n <= HELD), "{held:?}");
    }
    let bytes = v.canvas().played().held().2;
    assert!(bytes <= PLAYED_BUDGET, "{bytes}");
}

#[test]
fn a_press_on_a_trigger_plays_its_sequence_and_elsewhere_steps_on() {
    let ctx = Context::default();
    let deck = MotionDeck {
        trigger: true,
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-trigger");
    v.go_to(3);
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    assert_eq!(v.showing(), Some(3));
    frame_at(&ctx, &mut v, 10, Vec::new());
    assert!(
        v.canvas().played().work().played > 0,
        "the shape the trigger shows waits hidden: the slide is drawn played"
    );
    // The button stands at 2 cm, 5 cm on a 33.867 cm slide fitted to 1280 by 800.
    let scale = 1280.0 / 33.867;
    let at = pos2(5.0 * scale, (800.0 - 19.05 * scale) / 2.0 + 7.0 * scale);
    let hover = frame_at(&ctx, &mut v, 15, vec![Event::PointerMoved(at)]);
    assert_eq!(
        hover.platform_output.cursor_icon,
        CursorIcon::PointingHand,
        "the hand pointer over the trigger shape"
    );
    // After the slide's last main step, as before it.
    frame_at(&ctx, &mut v, 17, key(Key::Space));
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((3, 1)),
        "the main step"
    );
    press(&ctx, &mut v, 20, at);
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((3, 1)),
        "the press played the trigger, not 「다음」"
    );
    // Both shapes shown: the slide stands at rest, drawn from the layers its steps left.
    frame_at(&ctx, &mut v, 40, Vec::new());
    let layers = v.canvas().played().work().layers;
    frame_at(&ctx, &mut v, 50, Vec::new());
    assert_eq!(
        v.canvas().played().work().layers,
        layers,
        "the shape the trigger shows is shown, nothing drawn again"
    );
    let empty = pos2(1200.0, 700.0);
    press(&ctx, &mut v, 60, empty);
    assert_eq!(v.showing(), None, "elsewhere the press steps on: the end");
}

#[test]
fn the_pointer_moving_onto_off_and_double_clicking_a_shape_plays_its_sequence() {
    // The button stands at 2 cm, 5 cm on a 33.867 cm slide fitted to 1280 by 800.
    let scale = 1280.0 / 33.867;
    let on = pos2(5.0 * scale, (800.0 - 19.05 * scale) / 2.0 + 7.0 * scale);
    let off = pos2(1200.0, 700.0);
    for (evt, name) in [
        ("onMouseOver", "play-pointer-over"),
        ("onMouseOut", "play-pointer-out"),
        ("onDblClick", "play-double-click"),
    ] {
        let ctx = Context::default();
        let deck = MotionDeck {
            trigger: true,
            pointer: Some(evt),
            ..MotionDeck::default()
        };
        let mut v = viewer(&deck, name);
        v.go_to(3);
        v.set_view(View::Show);
        frame_at(&ctx, &mut v, 0, Vec::new());
        frame_at(&ctx, &mut v, 10, vec![Event::PointerMoved(off)]);
        let played = |v: &Viewer| v.show_triggers().map(|played| played.len());
        assert_eq!(
            played(&v),
            Some(0),
            "{evt}: nothing before the pointer comes"
        );
        frame_at(&ctx, &mut v, 20, vec![Event::PointerMoved(on)]);
        frame_at(&ctx, &mut v, 30, vec![Event::PointerMoved(on)]);
        match evt {
            "onMouseOver" => assert_eq!(played(&v), Some(1), "{evt}: onto the shape"),
            _ => assert_eq!(played(&v), Some(0), "{evt}: onto the shape plays nothing"),
        }
        match evt {
            "onMouseOut" => {
                frame_at(&ctx, &mut v, 40, vec![Event::PointerMoved(off)]);
                assert_eq!(played(&v), Some(1), "{evt}: off the shape");
            }
            "onDblClick" => {
                let button = |pressed| Event::PointerButton {
                    pos: on,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                for (k, pressed) in [true, false, true, false].into_iter().enumerate() {
                    frame_at(&ctx, &mut v, 40 + 20 * k as u32, vec![button(pressed)]);
                }
                assert_eq!(played(&v), Some(1), "{evt}: a double click on the shape");
            }
            _ => {}
        }
        assert_eq!(v.showing(), Some(3), "{evt}: the show stays on the slide");
    }
}

/// A single press on a shape that waits for a double press does not step the show: the slide
/// stays at its step, nothing plays, and the double press then plays the sequence.
#[test]
fn a_single_press_on_a_shape_waiting_for_a_double_press_does_not_step_on() {
    let scale = 1280.0 / 33.867;
    let on = pos2(5.0 * scale, (800.0 - 19.05 * scale) / 2.0 + 7.0 * scale);
    let ctx = Context::default();
    let deck = MotionDeck {
        trigger: true,
        pointer: Some("onDblClick"),
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-single-press-on-double");
    v.go_to(3);
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    let before = step(&v);
    assert_eq!(before.map(|(s, k, _)| (s, k)), Some((3, 0)));
    press(&ctx, &mut v, 20, on);
    frame_at(&ctx, &mut v, 700, Vec::new());
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((3, 0)),
        "the show did not step"
    );
    assert_eq!(v.show_triggers(), Some(Vec::new()), "nothing played");
    assert_eq!(v.showing(), Some(3));
}

/// A press and release of the primary button at `at`, at `ms` and 10 ms later.
fn press(ctx: &Context, v: &mut Viewer, ms: u32, at: Pos2) {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame_at(ctx, v, ms, vec![Event::PointerMoved(at)]);
    frame_at(ctx, v, ms + 1, vec![button(true)]);
    frame_at(ctx, v, ms + 2, vec![button(false)]);
}

#[test]
fn an_edit_while_the_show_plays_rereads_its_slide_and_keeps_the_step() {
    let dir = scratch("play-edit");
    let root = MotionDeck::default().write(&dir, "motion");
    let ctx = Context::default();
    let mut v = Viewer::new(Session::view(&root, Some(common::app_fonts())).unwrap());
    let mut ms = onto_steps(&ctx, &mut v);
    ms += 10;
    frame_at(&ctx, &mut v, ms, key(Key::Space));
    ms += 10;
    frame_at(&ctx, &mut v, ms, key(Key::Space));
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((1, 2)));
    let drawn = v.canvas().cache().work().drawn;
    // A colour changed: the slide is drawn again and the show stays on its step.
    let file = root.join("slides/steps.tsx");
    std::fs::write(&file, STEPS.replace("accent3", "accent4")).unwrap();
    drain(&ctx, &mut v, &mut ms);
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((1, 2)),
        "on its step"
    );
    assert_eq!(
        v.canvas().cache().work().drawn - drawn,
        1,
        "the edited slide alone drawn again"
    );
    // The second effect taken away: the show stands on the slide's last step.
    let one = STEPS.replace(
        "        <FlyIn target=\"b\" from=\"left\" duration={0.5} />\n",
        "",
    );
    assert_ne!(one, STEPS);
    std::fs::write(&file, one).unwrap();
    drain(&ctx, &mut v, &mut ms);
    let (slide, at, t) = step(&v).unwrap();
    assert_eq!((slide, at), (1, 1), "the step taken away: the last one");
    assert!(t >= STEP_1_MS, "at its end: {t}");
    assert!(v.show_timelines().is_some_and(|n| n <= HELD));
}

/// A show plays on while another slide is edited: only the slide shown is drawn again when it
/// changes, so an edit of a slide not shown draws nothing, keeps the step and the timelines held.
#[test]
fn an_edit_of_a_slide_not_shown_draws_nothing_and_keeps_the_step() {
    let dir = scratch("play-edit-other");
    let root = MotionDeck::default().write(&dir, "motion");
    let ctx = Context::default();
    let mut v = Viewer::new(Session::view(&root, Some(common::app_fonts())).unwrap());
    let mut ms = onto_steps(&ctx, &mut v);
    ms += 10;
    frame_at(&ctx, &mut v, ms, key(Key::Space));
    assert_eq!(step(&v).map(|(s, k, _)| (s, k)), Some((1, 1)));
    drawn_by_threads(&ctx, &mut v, ms);
    let drawn = v.canvas().cache().work().drawn;
    let held = v.show_timelines();
    std::fs::write(
        root.join("slides/last.tsx"),
        std::fs::read_to_string(root.join("slides/last.tsx"))
            .unwrap()
            .replace("accent5", "accent6"),
    )
    .unwrap();
    drain(&ctx, &mut v, &mut ms);
    drawn_by_threads(&ctx, &mut v, ms);
    assert_eq!(
        step(&v).map(|(s, k, _)| (s, k)),
        Some((1, 1)),
        "the show stays on its step"
    );
    assert_eq!(
        v.canvas().cache().work().drawn,
        drawn,
        "no slide is drawn: the slide shown did not change"
    );
    assert_eq!(v.show_timelines(), held, "the timelines held are the same");
}

/// Waits for the watch to report a change, then drains it in a frame.
fn drain(ctx: &Context, v: &mut Viewer, ms: &mut u32) {
    let start = Instant::now();
    while v.session().unwrap().watch_pending() == Some(0) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the watch reported nothing"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    *ms += 10;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(f64::from(*ms) / 1000.0),
        ..RawInput::default()
    };
    let now = Instant::now() + DRAIN_INTERVAL;
    let mut out = ctx.run_ui(input, |ui| {
        v.logic_at(ui.ctx(), now);
        v.show(ui);
    });
    out.textures_delta.clear();
    *ms += 10;
    frame_at(ctx, v, *ms, Vec::new());
}

#[test]
fn a_followed_deck_nobody_changes_asks_for_no_frame_until_its_writer_changes_it() {
    let dir = scratch("play-watch-idle");
    let root = MotionDeck::default().write(&dir, "motion");
    let ctx = Context::default();
    let mut v = Viewer::new(Session::view(&root, Some(common::app_fonts())).unwrap());
    v.set_view(View::Show);
    // What the watch still reports of the deck being written is drained first.
    for ms in 0..20 {
        std::thread::sleep(Duration::from_millis(25));
        frame_at(&ctx, &mut v, ms, Vec::new());
    }
    // Past the tools bar the show starts with.
    let mut ms = TOOLS_HIDDEN_MS;
    assert_eq!(still(&ctx, &mut v, &mut ms), None, "drawn ahead");
    for ms in [ms + 100, ms + 200, ms + 300, ms + 400] {
        let out = frame_at(&ctx, &mut v, ms, Vec::new());
        assert_eq!(
            asked(&out),
            None,
            "the watch holds nothing: no frame at {ms}"
        );
    }
    let file = root.join("slides/still.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, source.replace("Still", "Calm")).unwrap();
    let start = Instant::now();
    while !ctx.has_requested_repaint() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the watch asked for no frame"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    frame_at(&ctx, &mut v, 500, Vec::new());
    assert_eq!(v.session().unwrap().watch_pending(), Some(0), "drained");
}

/// The trigger shape is a button the keyboard and the screen reader reach, named after the
/// shape: pressing it plays the sequence as a press on the shape does, after the last main step
/// as before it.
#[test]
fn a_trigger_shape_is_a_button_named_after_it_that_plays_its_sequence() {
    let deck = MotionDeck {
        trigger: true,
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-trigger-button");
    v.go_to(3);
    v.set_view(View::Show);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    // Between the main steps: before the first.
    let hidden = elements(&h.state().viewer, 3)[2].clone();
    let slide = slide_key(&h.state().viewer, 3);
    assert_eq!(
        h.state().viewer.canvas().played().rastered(&slide, &hidden),
        0,
        "hidden"
    );
    h.get_by_role_and_label(Role::Button, "Start button")
        .click();
    h.run();
    assert_eq!(
        step(&h.state().viewer).map(|(s, k, _)| (s, k)),
        Some((3, 0)),
        "the button played the trigger, not 「다음」"
    );
    assert!(
        h.state().viewer.canvas().played().rastered(&slide, &hidden) > 0,
        "the shape the trigger shows is drawn"
    );
}

/// A sequence waiting for a bookmark of a shape that names none is reported as not played, and one
/// waiting for a shape's sound to stop never starts, as PowerPoint plays neither; the shape is no
/// trigger a press plays, so a press on it steps on.
#[test]
fn a_shape_whose_media_event_a_sequence_waits_for_leaves_a_press_to_the_show() {
    for (name, deck) in [
        (
            "play-bookmark",
            MotionDeck {
                bookmark: true,
                ..MotionDeck::default()
            },
        ),
        (
            "play-stop-audio",
            MotionDeck {
                stop_audio: true,
                ..MotionDeck::default()
            },
        ),
    ] {
        let ctx = Context::default();
        let mut v = viewer(&deck, name);
        {
            let built = v.session().unwrap().built().unwrap();
            let timeline = SlideTimeline::read(&DeckModel::of(built).deck, 3).unwrap();
            assert!(
                timeline.trigger_shapes().is_empty(),
                "{name}: no shape starts it"
            );
            let reported = timeline.unplayed().iter().any(|u| {
                u.what
                    .contains("trigger sequence started by something other")
            });
            assert_eq!(reported, deck.bookmark, "{name}: {:?}", timeline.unplayed());
            assert_eq!(
                timeline.steps(),
                2,
                "{name}: the main sequence is read beside it"
            );
        }
        v.go_to(3);
        v.set_view(View::Show);
        frame_at(&ctx, &mut v, 0, Vec::new());
        let scale = 1280.0 / 33.867;
        let at = pos2(5.0 * scale, (800.0 - 19.05 * scale) / 2.0 + 7.0 * scale);
        press(&ctx, &mut v, 20, at);
        assert_eq!(
            step(&v).map(|(s, k, _)| (s, k)),
            Some((3, 1)),
            "{name}: the press on the shape is the show's: the main step"
        );
    }
}

/// The show tools bar shows when the pointer moves or a touch presses, holds 「쇼 마침」,
/// 「이전」 and 「다음」, and hides 3 seconds later (viewer.md 「터치」 쇼 도구): the way a show on
/// a screen without keys ends.
/// The show with its tools bar and a trigger shape's button fits in the pseudo language,
/// Korean and English, in a laptop's window and the smallest the viewer opens.
#[test]
fn the_show_with_its_tools_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in [(1280.0, 800.0), (800.0, 600.0)] {
            let deck = MotionDeck {
                trigger: true,
                ..MotionDeck::default()
            };
            let mut v = viewer(&deck, "play-fits");
            v.go_to(3);
            v.set_view(View::Show);
            let mut h = framed(v, language, size);
            h.input_mut()
                .events
                .push(Event::PointerMoved(pos2(100.0, 100.0)));
            h.run();
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            pseudo::assert_fits(
                h.output(),
                screen,
                &format!("show tools, {language:?}, {size:?}"),
            );
        }
    });
}

#[test]
fn the_show_tools_show_at_the_start_and_on_a_move_not_on_a_press_and_end_the_show() {
    let mut v = viewer(&MotionDeck::default(), "play-tools");
    v.set_view(View::Show);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    assert!(
        h.query_by_label("모든 슬라이드 보기").is_some(),
        "the show starts with them"
    );
    h.input_mut()
        .events
        .push(Event::PointerMoved(pos2(600.0, 400.0)));
    h.run();
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now + 3.5);
    h.run();
    assert!(
        h.query_by_label("모든 슬라이드 보기").is_none(),
        "hidden 3 seconds after the pointer rested"
    );
    // A press where the pointer stands steps the show and leaves them hidden.
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos: pos2(600.0, 400.0),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    // Frame by frame on from there: the step the press plays asks for every frame.
    for i in 1..=3 {
        h.input_mut().time = Some(now + 3.5 + f64::from(i) * 0.1);
        h.step();
    }
    assert!(
        h.query_by_label("모든 슬라이드 보기").is_none(),
        "a press does not show them"
    );
    // A move shows them; 「쇼 마침」 pressed in 「기타 슬라이드 쇼 옵션」 ends the show. The frames keep the time going on
    // from the press, the step it plays asking for every frame.
    h.input_mut()
        .events
        .push(Event::PointerMoved(pos2(610.0, 400.0)));
    for (i, click) in [false, false, true, false, false, false]
        .into_iter()
        .enumerate()
    {
        if click {
            h.get_by_label("기타 슬라이드 쇼 옵션").click();
            for _ in 0..3 {
                h.step();
            }
            h.get_by_label("쇼 마침").click();
        }
        h.input_mut().time = Some(now + 3.8 + 0.05 * i as f64);
        h.step();
    }
    assert_eq!(
        h.state().viewer.view(),
        View::Normal,
        "「쇼 마침」 ends the show"
    );
}

/// With 「쇼 도구 표시」 set to 「표시 안 함」 the bar never shows with a pointer: not at the show's
/// start and not on a move.
#[test]
fn the_show_tools_never_show_with_a_pointer_when_the_setting_says_never() {
    let mut v = viewer(&MotionDeck::default(), "play-tools-never");
    v.change_settings(|s| s.show_tools = ToolsBar::Never);
    v.set_view(View::Show);
    let mut h = framed(v, Language::Korean, (1280.0, 800.0));
    assert!(
        h.query_by_label("모든 슬라이드 보기").is_none(),
        "not at the start"
    );
    h.input_mut()
        .events
        .push(Event::PointerMoved(pos2(600.0, 400.0)));
    h.run();
    h.input_mut()
        .events
        .push(Event::PointerMoved(pos2(640.0, 420.0)));
    h.run();
    assert!(
        h.query_by_label("모든 슬라이드 보기").is_none(),
        "not on a move"
    );
}

/// One finger touching at `from`, moving and lifting at `to`, over three frames.
fn swipe(ctx: &Context, v: &mut Viewer, ms: u32, from: Pos2, to: Pos2) {
    let touch = |phase, pos| Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(7),
        phase,
        pos,
        force: None,
    };
    frame_at(ctx, v, ms, vec![touch(TouchPhase::Start, from)]);
    frame_at(
        ctx,
        v,
        ms + 30,
        vec![touch(TouchPhase::Move, from.lerp(to, 0.5))],
    );
    frame_at(ctx, v, ms + 60, vec![touch(TouchPhase::End, to)]);
}

/// A finger swiped left is 「다음」 and right is 「이전」 in the show and the reading view; a short
/// move, a mostly vertical one and one from the screen's edge are no swipe (viewer.md 「터치
/// 제스처」, 「터치 치수」).
#[test]
fn a_swipe_steps_the_show_and_the_reading_view_by_the_touch_distances() {
    for view in [View::Show, View::Reading] {
        let ctx = Context::default();
        let mut v = viewer(&MotionDeck::default(), "play-swipe");
        v.go_to(0);
        v.set_view(view);
        frame_at(&ctx, &mut v, 0, Vec::new());
        assert_eq!(v.showing(), Some(0));
        swipe(&ctx, &mut v, 10, pos2(600.0, 400.0), pos2(560.0, 410.0));
        assert_eq!(v.showing(), Some(1), "{view:?}: left is 「다음」");
        swipe(&ctx, &mut v, 200, pos2(600.0, 400.0), pos2(640.0, 400.0));
        assert_eq!(v.showing(), Some(0), "{view:?}: right is 「이전」");
        swipe(&ctx, &mut v, 400, pos2(600.0, 400.0), pos2(575.0, 400.0));
        swipe(&ctx, &mut v, 600, pos2(600.0, 400.0), pos2(560.0, 375.0));
        swipe(&ctx, &mut v, 800, pos2(8.0, 400.0), pos2(200.0, 400.0));
        assert_eq!(
            v.showing(),
            Some(0),
            "{view:?}: 25 points, a move half across and one from the edge step nothing"
        );
    }
}

/// With touch input the show tools stand the touch gap apart, 16 points from the left in the
/// band below the slide, each button 44 points (viewer.md 「터치 치수」).
#[test]
fn with_touch_the_show_tools_take_their_touch_place_and_sizes() {
    let mut v = viewer(&MotionDeck::default(), "play-touch-tools");
    v.set_touch_input(true);
    v.set_view(View::Show);
    let mut h = framed(v, Language::Korean, (1024.0, 768.0));
    // The slides are drawn first: a frame that waits for their drawing threads shows no tools.
    settle(&mut h, |s| &s.viewer);
    // A press in the black band under the slide shows the tools for 3 seconds.
    tap(&mut h, pos2(512.0, 764.0));
    // Each button's touch target is 44 by 44 at least, the targets do not overlap, and the
    // small buttons stand a whole target apart (viewer.md 「치수」 도구 막대 크기).
    let end = h.get_by_label("쇼 마침").rect();
    let previous = h.get_by_label("이전").rect();
    let next = h.get_by_label("다음").rect();
    for r in [end, previous, next] {
        assert!(r.height() >= 44.0 && r.width() >= 44.0, "{r:?}");
    }
    assert!(previous.left() >= end.right() - 0.5, "{end:?} {previous:?}");
    assert!(
        next.left() >= previous.right() - 0.5,
        "{previous:?} {next:?}"
    );
    assert!(
        (next.center().x - previous.center().x - 44.0).abs() < 0.5,
        "{previous:?} {next:?}"
    );
    // A 1024 by 768 screen leaves 96 points below the slide: the bar stands in that band.
    let slide_bottom = (768.0 + 1024.0 * 9.0 / 16.0) / 2.0 + KITTEST_MARGIN;
    assert!(end.top() > slide_bottom, "{end:?} below {slide_bottom}");
}

/// A wheel event of `unit` from `source`, `delta` points or lines.
fn wheel_event(
    unit: MouseWheelUnit,
    source: MouseWheelSource,
    phase: TouchPhase,
    delta: egui::Vec2,
) -> Event {
    Event::MouseWheel {
        unit,
        delta,
        phase,
        source,
        modifiers: Modifiers::NONE,
    }
}

/// A wheel notch either way steps the show and the reading view as PowerPoint's show does:
/// down or right is 「다음」, up or left 「이전」; a trackpad gesture steps nothing (viewer.md
/// 「스크롤로 슬라이드 넘기기」).
#[test]
fn a_wheel_notch_steps_the_show_and_the_reading_view() {
    let line = |d| {
        wheel_event(
            MouseWheelUnit::Line,
            MouseWheelSource::Wheel,
            TouchPhase::Move,
            d,
        )
    };
    for view in [View::Show, View::Reading] {
        let ctx = Context::default();
        let mut v = viewer(&MotionDeck::default(), "play-wheel");
        v.go_to(0);
        v.set_view(view);
        frame_at(&ctx, &mut v, 0, Vec::new());
        let at = Event::PointerMoved(pos2(600.0, 400.0));
        frame_at(&ctx, &mut v, 10, vec![at.clone(), line(vec2(0.0, -1.0))]);
        assert_eq!(v.showing(), Some(1), "{view:?}: down is 「다음」");
        frame_at(&ctx, &mut v, 200, vec![at.clone(), line(vec2(0.0, 1.0))]);
        assert_eq!(v.showing(), Some(0), "{view:?}: up is 「이전」");
        frame_at(&ctx, &mut v, 400, vec![at.clone(), line(vec2(-1.0, 0.0))]);
        assert_eq!(v.showing(), Some(1), "{view:?}: right is 「다음」");
        frame_at(&ctx, &mut v, 600, vec![at.clone(), line(vec2(1.0, 0.0))]);
        assert_eq!(v.showing(), Some(0), "{view:?}: left is 「이전」");
        let precise = |phase, dy| {
            wheel_event(
                MouseWheelUnit::Point,
                MouseWheelSource::Trackpad,
                phase,
                vec2(0.0, dy),
            )
        };
        frame_at(
            &ctx,
            &mut v,
            800,
            vec![at.clone(), precise(TouchPhase::Start, 0.0)],
        );
        frame_at(
            &ctx,
            &mut v,
            820,
            vec![at.clone(), precise(TouchPhase::Move, -200.0)],
        );
        frame_at(&ctx, &mut v, 840, vec![at, precise(TouchPhase::End, 0.0)]);
        assert_eq!(
            v.showing(),
            Some(0),
            "{view:?}: a trackpad gesture steps nothing"
        );
    }
}

#[test]
fn a_morph_by_word_and_by_letter_draws_both_slides_with_their_units_apart() {
    // Slide 3 is entered from slide 2 by a morph by word, slide 4 from slide 3 by letter.
    let deck = MotionDeck {
        morph: true,
        ..MotionDeck::default()
    };
    let mut v = viewer(&deck, "play-morph-units");
    let ctx = Context::default();
    let units = |v: &Viewer, index: usize| {
        let key = slide_key(v, index);
        v.canvas()
            .cache()
            .kept(&key, index)
            .is_some_and(|d| d.units)
    };
    v.go_to(1);
    v.set_view(View::Show);
    frame_at(&ctx, &mut v, 0, Vec::new());
    let mut at = 10;
    for (from, into) in [(1, 2), (2, 3)] {
        let before = v.canvas().played().work().played;
        frame_at(&ctx, &mut v, at, key(Key::Space));
        at += MORPH_MS / 2;
        frames_to(&ctx, &mut v, at - MORPH_MS / 2, at);
        assert_eq!(
            in_transition(&v).map(|(s, _)| s),
            Some(into),
            "in the morph"
        );
        assert!(
            v.canvas().played().work().played > before,
            "the morph is played"
        );
        assert!(
            units(&v, from),
            "the outgoing slide {from} is drawn with its units apart"
        );
        assert!(
            units(&v, into),
            "the incoming slide {into} is drawn with its units apart"
        );
        frames_to(&ctx, &mut v, at, at + MORPH_MS / 2 + 100);
        at += MORPH_MS / 2 + 110;
    }
}
