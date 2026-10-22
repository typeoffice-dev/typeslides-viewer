//! Pictures drawn ahead, off the UI frame: a canvas drawn ahead shows nothing of a slide in
//! the frame that first asks for it and draws nothing there, and shows the picture once the
//! drawing threads land it; a slide a build changed is drawn again alone, its old picture
//! standing in meanwhile; a picture asked for before its slide changed is not taken; and
//! asking for every slide again and again keeps what the cache holds flat. A fitted slide
//! keeps the margin it is given, and a finger moved across the slide is a swipe where a mouse
//! drag, two fingers or a zoomed slide's scroll are not.

// The deck the drawing threads share nests deep enough that the compiler checks it is `Send`
// and `Sync` past its default depth.
#![recursion_limit = "256"]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

mod common;
mod harness;

use egui::{Context, Event, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};
use egui::{pos2, vec2};
use egui_kittest::Harness;
use harness::{State, state};
use slideglance_canvas::{
    Ahead, Canvas, DRAWERS, DrawSource, Mode, Need, PICTURE_BUDGET, SWIPE_REACH, SlideCache, Swipe,
    Zoom,
};
use slideglance_render::UiLanguage;

/// The source the drawing threads draw the state's deck from.
fn source(s: &State) -> DrawSource {
    let built = s.session.built().unwrap();
    DrawSource::new(
        Arc::new(built.deck.clone()),
        Arc::new(s.session.files().clone()),
        s.session.fonts().cloned(),
        UiLanguage::default(),
    )
}

/// What a frame of [`ahead_harness`] saw.
#[derive(Default)]
struct Seen {
    waiting: bool,
    swipe: Option<Swipe>,
    slide: Option<egui::Rect>,
    space: Option<egui::Rect>,
    drawn_in_frame: u64,
}

/// The canvas drawn ahead in view mode with a 28 point fit margin and swipes read, the cache
/// pumped after it as a host does, in a 1280 by 720 window.
fn ahead_harness(mut s: State) -> Harness<'static, (State, Seen)> {
    let source = source(&s);
    s.canvas.cache_mut().set_source(Some(source));
    Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, (s, seen): &mut (State, Seen)| {
                let deck = &s.session.built().unwrap().deck;
                let options = s.fonts.options();
                let before = s.canvas.cache().work().drawn;
                let out = Canvas::new(deck, s.index, &options)
                    .ahead()
                    .fit_margin(28.0)
                    .swipes()
                    .show(ui, &mut s.canvas);
                seen.drawn_in_frame = s.canvas.cache().work().drawn - before;
                seen.waiting = out.waiting;
                seen.swipe = seen.swipe.or(out.swipe);
                let size = s.canvas.cache().size_ahead(deck, s.index);
                seen.slide = out.transform.map(|t| t.slide_rect(size));
                seen.space = Some(out.response.rect);
                s.canvas.cache_mut().pump(ui.ctx(), deck, &options, true);
            },
            (s, Seen::default()),
        )
}

/// Steps `h` until `done` holds, waiting for the drawing threads between steps.
fn until<T>(h: &mut Harness<'static, T>, done: impl Fn(&T) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(h.state()) {
        assert!(Instant::now() < end, "the drawing threads never landed");
        sleep(Duration::from_millis(5));
        h.step();
    }
}

#[test]
fn a_slide_drawn_ahead_is_drawn_off_its_frame_and_shown_once_it_lands() {
    let mut h = ahead_harness(state(Mode::View, 0, false));
    h.step();
    assert!(
        h.state().1.waiting,
        "the first frame has nothing of the slide"
    );
    assert_eq!(h.state().1.drawn_in_frame, 0, "the frame drew no slide");
    assert_eq!(h.state().0.canvas.cache().ahead_count(), (0, 1));
    until(&mut h, |(_, seen)| !seen.waiting);
    let (s, _) = h.state();
    assert!(s.canvas.cache().pictures().0 >= 1);
    assert_eq!(s.canvas.cache().ahead_count(), (0, 0));
    let key = &s.session.built().unwrap().deck.slides[0].key;
    assert!(
        s.canvas.cache().holds_drawing(key),
        "the slide shown keeps its drawing"
    );
}

#[test]
fn a_fitted_slide_keeps_its_margin_on_the_side_that_holds_it() {
    let mut h = ahead_harness(state(Mode::View, 0, false));
    h.step();
    let (slide, space) = (h.state().1.slide.unwrap(), h.state().1.space.unwrap());
    let gaps = [
        slide.left() - space.left(),
        space.right() - slide.right(),
        slide.top() - space.top(),
        space.bottom() - slide.bottom(),
    ];
    // The side that holds the slide leaves 28 points at each end, the other at least that,
    // the slide centred.
    let held = gaps.iter().copied().fold(f32::MAX, f32::min);
    assert!(
        (held - 28.0).abs() < 0.5,
        "{gaps:?} of {slide:?} in {space:?}"
    );
    assert!((gaps[0] - gaps[1]).abs() < 0.5 && (gaps[2] - gaps[3]).abs() < 0.5);
}

/// Asks `cache` for every slide of the state's deck at `scale`, pumping until each is drawn.
fn draw_all(ctx: &Context, s: &mut State, scale: f64) {
    let deck = &s.session.built().unwrap().deck;
    let options = s.fonts.options();
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let mut all = true;
        for index in 0..deck.slides.len() {
            let got =
                s.canvas
                    .cache_mut()
                    .picture_ahead(ctx, deck, index, scale, Need::Shown, false);
            all &= matches!(got, Ahead::Drawn(_));
        }
        s.canvas.cache_mut().pump(ctx, deck, &options, true);
        if all {
            return;
        }
        assert!(Instant::now() < end, "the drawing threads never landed");
        sleep(Duration::from_millis(5));
    }
}

fn with_source(mut s: State) -> State {
    let source = source(&s);
    s.canvas.cache_mut().set_source(Some(source));
    s
}

#[test]
fn a_changed_slide_is_drawn_again_alone_with_its_old_picture_standing_in() {
    let ctx = Context::default();
    let mut s = with_source(state(Mode::View, 0, false));
    draw_all(&ctx, &mut s, 0.5);
    let before = s.canvas.cache().work();
    let deck = s.session.built().unwrap().deck.clone();
    let changed = deck.slides[1].key.clone();
    s.canvas.invalidate(false, &BTreeSet::from([changed]));
    let options = s.fonts.options();
    for index in 0..deck.slides.len() {
        let got = s
            .canvas
            .cache_mut()
            .picture_ahead(&ctx, &deck, index, 0.5, Need::Shown, false);
        match index {
            1 => assert!(matches!(got, Ahead::Standing(_)), "{got:?}"),
            _ => assert!(matches!(got, Ahead::Drawn(_)), "{index}: {got:?}"),
        }
    }
    assert_eq!(
        s.canvas.cache().ahead_count(),
        (1, 0),
        "only the changed slide"
    );
    s.canvas.cache_mut().pump(&ctx, &deck, &options, true);
    draw_all(&ctx, &mut s, 0.5);
    let after = s.canvas.cache().work();
    assert_eq!(after.drawn - before.drawn, 1, "one slide drawn again");
    assert_eq!(after.rastered - before.rastered, 1);
}

#[test]
fn a_picture_asked_for_before_its_slide_changed_is_not_taken() {
    let ctx = Context::default();
    let mut s = with_source(state(Mode::View, 0, false));
    let deck = s.session.built().unwrap().deck.clone();
    let options = s.fonts.options();
    let got = s
        .canvas
        .cache_mut()
        .picture_ahead(&ctx, &deck, 0, 0.5, Need::Shown, false);
    assert!(matches!(got, Ahead::Waiting));
    s.canvas.cache_mut().pump(&ctx, &deck, &options, true);
    assert_eq!(s.canvas.cache().ahead_count(), (0, 1));
    // The slide changes while its picture is drawn: what lands is from before.
    s.canvas
        .invalidate(false, &BTreeSet::from([deck.slides[0].key.clone()]));
    let end = Instant::now() + Duration::from_secs(60);
    while s.canvas.cache().ahead_count().1 > 0 {
        assert!(Instant::now() < end, "the drawing threads never landed");
        sleep(Duration::from_millis(5));
        s.canvas.cache_mut().pump(&ctx, &deck, &options, true);
    }
    assert_eq!(
        s.canvas.cache().pictures().0,
        0,
        "the old picture was not taken"
    );
    assert_eq!(s.canvas.cache().work().drawn, 0);
    let again = s
        .canvas
        .cache_mut()
        .picture_ahead(&ctx, &deck, 0, 0.5, Need::Shown, false);
    assert!(matches!(again, Ahead::Waiting), "{again:?}");
}

/// What the cache holds: pictures and their bytes, drawings, and what waits or is drawn.
fn held(cache: &SlideCache) -> (usize, usize, usize, (usize, usize)) {
    let (pictures, bytes) = cache.pictures();
    (pictures, bytes, cache.drawn_count(), cache.ahead_count())
}

#[test]
fn asking_for_every_slide_k_times_keeps_what_the_cache_holds_flat() {
    const K: usize = 12;
    let ctx = Context::default();
    let mut s = with_source(state(Mode::View, 0, false));
    // Every pass asks at three sizes, as a list, a sorter and a slide do, and drops one
    // slide, as a build does.
    let mut first = None;
    for pass in 0..K {
        for scale in [0.25, 0.5, 1.0] {
            draw_all(&ctx, &mut s, scale);
        }
        let deck = s.session.built().unwrap().deck.clone();
        let key = deck.slides[pass % deck.slides.len()].key.clone();
        s.canvas.invalidate(false, &BTreeSet::from([key]));
        for scale in [0.25, 0.5, 1.0] {
            draw_all(&ctx, &mut s, scale);
        }
        let now = held(s.canvas.cache());
        assert!(now.1 <= PICTURE_BUDGET, "pass {pass}: {now:?}");
        assert!(now.3.1 <= DRAWERS);
        match first {
            None => first = Some(now),
            Some(was) => assert_eq!(now, was, "pass {pass}"),
        }
    }
}

/// A finger touching at `from`, moved to `to` in `steps` and lifted; `fingers` 2 puts a
/// second finger beside the first for the whole move.
fn touch_drag(h: &mut Harness<'static, (State, Seen)>, from: Pos2, to: Pos2, fingers: u64) {
    let device = TouchDeviceId(1);
    let touch = |h: &Harness<'static, (State, Seen)>, phase, at: Pos2| {
        for finger in 0..fingers {
            h.event(Event::Touch {
                device_id: device,
                id: TouchId(finger),
                phase,
                pos: at + vec2(0.0, 60.0 * finger as f32),
                force: None,
            });
        }
    };
    touch(h, TouchPhase::Start, from);
    h.event(Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    for step in 1..=8 {
        let at = from + (to - from) * (step as f32 / 8.0);
        touch(h, TouchPhase::Move, at);
        h.event(Event::PointerMoved(at));
        h.step();
    }
    h.event(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.event(Event::PointerGone);
    touch(h, TouchPhase::End, to);
    h.step();
    h.step();
}

#[test]
fn a_finger_moved_across_the_slide_is_a_swipe_each_way() {
    for (dx, dy, want) in [
        (-200.0, 0.0, Swipe::Forward),
        (200.0, 0.0, Swipe::Back),
        (0.0, -150.0, Swipe::Forward),
        (0.0, 150.0, Swipe::Back),
    ] {
        let mut h = ahead_harness(state(Mode::View, 0, false));
        h.step();
        let at = pos2(640.0, 360.0);
        touch_drag(&mut h, at, at + vec2(dx, dy), 1);
        assert_eq!(h.state().1.swipe, Some(want), "{dx}, {dy}");
    }
}

#[test]
fn a_short_move_a_mouse_drag_and_two_fingers_are_no_swipe() {
    let at = pos2(640.0, 360.0);
    let mut h = ahead_harness(state(Mode::View, 0, false));
    h.step();
    touch_drag(&mut h, at, at + vec2(-(SWIPE_REACH - 10.0), 0.0), 1);
    assert_eq!(h.state().1.swipe, None, "short of the reach");

    let mut h = ahead_harness(state(Mode::View, 0, false));
    h.step();
    h.drag_at(at);
    h.step();
    for step in 1..=8 {
        h.hover_at(at + vec2(-25.0 * step as f32, 0.0));
        h.step();
    }
    h.drop_at(at + vec2(-200.0, 0.0));
    h.step();
    assert_eq!(h.state().1.swipe, None, "a mouse drag");

    let mut h = ahead_harness(state(Mode::View, 0, false));
    h.step();
    touch_drag(&mut h, at, at + vec2(-200.0, 0.0), 2);
    assert_eq!(h.state().1.swipe, None, "two fingers");
}

#[test]
fn a_finger_on_a_zoomed_slide_scrolls_it_and_does_not_swipe() {
    let mut h = ahead_harness(state(Mode::View, 0, false));
    h.state_mut().0.canvas.zoom = Zoom::Scale(3.0);
    h.step();
    let at = pos2(640.0, 360.0);
    touch_drag(&mut h, at, at + vec2(-200.0, -100.0), 1);
    assert_eq!(h.state().1.swipe, None);
    let pan = h.state().0.canvas.pan;
    assert!(pan.x > 150.0 && pan.y > 50.0, "{pan:?}");
}
