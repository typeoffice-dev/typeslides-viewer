//! Pictures drawn ahead, off the UI frame: a canvas drawn ahead shows nothing of a slide in
//! the frame that first asks for it and draws nothing there, and shows the picture once the
//! drawing threads land it; a slide a build changed is drawn again alone, its old picture
//! standing in meanwhile; a picture asked for before its slide changed is not taken; and
//! asking for every slide again and again keeps what the cache holds flat. The slides next to
//! the one shown are drawn ahead at its size once it is drawn, as far as they fit in the budget
//! beside it: the picture on the screen is never let go for one drawn ahead. A slide shown
//! otherwise than the build has it is drawn from a source of its own. Of the drawings as
//! large as a slide at a show's size one is on the threads at a time, a page or a layer of a change
//! between slides, so what the screen has left holds up what it shows by one at most. A fitted slide
//! keeps the margin it is given, and a finger dragged over a zoomed slide scrolls it where a
//! mouse drag does not.

// The deck the drawing threads share nests deep enough that the compiler checks it is `Send`
// and `Sync` past its default depth.

use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::harness;
use typeslides_doc::DeckModel;

use egui::{Context, Event, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};
use egui::{pos2, vec2};
use egui_kittest::Harness;
use harness::{State, state, state_edited};
use typecore_canvas::Need;
use typecore_canvas::Zoom;
use typecore_canvas::ahead::{Source, Task};
use typecore_canvas::canvas::AheadLimits;
use typecore_canvas::page::PageSource;
use typecore_canvas::{
    Ahead, CanvasError, DRAWERS, DRAWN_LIMIT, Mode, PICTURE_BUDGET, PageCache, Prepared,
    SHOWN_OTHERWISE,
};
use typecore_registry::part::PartChanges;
use typeslides_canvas::{
    Canvas, DrawSource, DrawnSlide, PlayedScene, Playing, SlideCache, SlideDrawer,
};
use typeslides_model::deck::{Deck, Slide};
use typeslides_playback::SlideTimeline;
use typeslides_registry::kinds::SLIDE;
use typeslides_render::RenderOptions;

/// The source the drawing threads draw the state's deck from.
fn source(s: &State) -> DrawSource {
    let built = s.session.built().unwrap();
    let deck_model = DeckModel::of(built);
    DrawSource::new(Arc::clone(&deck_model.deck), s.fonts.clone())
}

/// What a frame of [`ahead_harness`] saw.
#[derive(Default)]
struct Seen {
    waiting: bool,
    slide: Option<egui::Rect>,
    space: Option<egui::Rect>,
    drawn_in_frame: u64,
}

/// The canvas drawn ahead in view mode with a 28 point fit margin and touch panning, the cache
/// pumped after it as a host does, in a 1280 by 720 window.
fn ahead_harness(mut s: State) -> Harness<'static, (State, Seen)> {
    let source = source(&s);
    s.canvas.cache_mut().set_source(Some(source));
    Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, (s, seen): &mut (State, Seen)| {
                let deck = &DeckModel::of(s.session.built().unwrap()).deck;
                let options = s.fonts.options();
                let before = s.canvas.cache().work().drawn;
                let out = Canvas::new(SlideDrawer::new(deck, &options), s.index)
                    .ahead()
                    .fit_margin(28.0)
                    .touch_pan()
                    .show(ui, &mut s.canvas);
                seen.drawn_in_frame = s.canvas.cache().work().drawn - before;
                seen.waiting = out.waiting;
                let size = s.canvas.cache().size_ahead(deck, s.index);
                seen.slide = out.transform.map(|t| t.page_rect(size.into()));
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
    // The slide shown, then the one a move on goes to, drawn ahead once it is drawn.
    until(&mut h, |(s, _)| s.canvas.cache().ahead_count() == (0, 0));
    let (s, _) = h.state();
    assert!(s.canvas.cache().pictures().0 >= 2);
    let key = &DeckModel::of(s.session.built().unwrap()).deck.slides[0].key;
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

/// Asks the state's cache for every slide of the state's deck at `scale`, pumping until each
/// is drawn.
fn draw_all(ctx: &Context, s: &mut State, scale: f64) {
    let deck = Arc::clone(&DeckModel::of(s.session.built().unwrap()).deck);
    let options = s.fonts.options();
    draw_every(ctx, s.canvas.cache_mut(), &deck, &options, scale, false);
}

/// Asks `cache` for every slide of `deck` at `scale`, keeping their drawings when `keep`,
/// pumping until each is drawn.
fn draw_every(
    ctx: &Context,
    cache: &mut SlideCache,
    deck: &Deck,
    options: &RenderOptions<'_>,
    scale: f64,
    keep: bool,
) {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let mut all = true;
        for index in 0..deck.slides.len() {
            let got = cache.picture_ahead(ctx, deck, index, scale, Need::Shown, keep);
            all &= matches!(got, Ahead::Drawn(_));
        }
        cache.pump(ctx, deck, options, true);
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
    let deck = DeckModel::of(s.session.built().unwrap()).deck.clone();
    let changed = deck.slides[1].key.clone();
    s.canvas
        .invalidate(&PartChanges::of(SLIDE, [changed.as_str()]));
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

/// Where no thread draws (the web, which gives the cache no source), a frame in which something
/// moves draws nothing and each still frame draws one slide; a slide a build changed keeps its
/// old picture until the still frame that draws the new one.
#[test]
fn without_drawing_threads_a_still_frame_draws_one_slide_and_a_moving_one_none() {
    let ctx = Context::default();
    let mut s = state(Mode::View, 0, false);
    let deck = DeckModel::of(s.session.built().unwrap()).deck.clone();
    let options = s.fonts.options();
    let count = deck.slides.len();
    assert!(count >= 3, "the deck holds slides to draw one by one");
    let ask = |cache: &mut SlideCache| -> Vec<Ahead> {
        (0..count)
            .map(|i| cache.picture_ahead(&ctx, &deck, i, 0.5, Need::Shown, false))
            .collect()
    };
    ask(s.canvas.cache_mut());
    s.canvas.cache_mut().pump(&ctx, &deck, &options, false);
    assert_eq!(
        s.canvas.cache().work().drawn,
        0,
        "a frame that moves draws none"
    );
    for drawn in 1..=count as u64 {
        ask(s.canvas.cache_mut());
        s.canvas.cache_mut().pump(&ctx, &deck, &options, true);
        assert_eq!(s.canvas.cache().work().drawn, drawn, "one a still frame");
    }
    let all = ask(s.canvas.cache_mut());
    assert!(all.iter().all(|a| matches!(a, Ahead::Drawn(_))), "{all:?}");

    let changed = deck.slides[1].key.clone();
    s.canvas
        .invalidate(&PartChanges::of(SLIDE, [changed.as_str()]));
    let asked = ask(s.canvas.cache_mut());
    assert!(matches!(asked[1], Ahead::Standing(_)), "{:?}", asked[1]);
    s.canvas.cache_mut().pump(&ctx, &deck, &options, false);
    assert!(matches!(ask(s.canvas.cache_mut())[1], Ahead::Standing(_)));
    s.canvas.cache_mut().pump(&ctx, &deck, &options, true);
    assert!(matches!(ask(s.canvas.cache_mut())[1], Ahead::Drawn(_)));
}

#[test]
fn a_picture_asked_for_before_its_slide_changed_is_not_taken() {
    let ctx = Context::default();
    let mut s = with_source(state(Mode::View, 0, false));
    let deck = DeckModel::of(s.session.built().unwrap()).deck.clone();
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
        .invalidate(&PartChanges::of(SLIDE, [deck.slides[0].key.as_str()]));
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

/// The state's deck with copies of its slides under keys of their own, `n` slides in all.
fn many_slides(s: &State, n: usize) -> Deck {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let mut out = Deck::clone(deck);
    while out.slides.len() < n {
        let mut copy = Slide::clone(&deck.slides[out.slides.len() % deck.slides.len()]);
        copy.key = format!("copy-{}", out.slides.len());
        out.slides.push(copy.shared());
    }
    out
}

#[test]
fn asking_for_every_slide_k_times_keeps_what_the_cache_holds_flat() {
    const K: usize = 12;
    let ctx = Context::default();
    let s = state(Mode::View, 0, false);
    let deck = Arc::new(many_slides(&s, DRAWN_LIMIT + 3));
    let options = s.fonts.options();
    let mut cache = SlideCache::default();
    cache.set_source(Some(DrawSource::new(Arc::clone(&deck), s.fonts.clone())));
    // Every pass asks at three sizes, as a list, a sorter and a slide do (the slide keeping
    // its drawing), and drops one slide, as a build does.
    let mut first = None;
    for pass in 0..K {
        let draw = |cache: &mut SlideCache| {
            for (scale, keep) in [(0.25, false), (0.5, false), (1.0, true)] {
                draw_every(&ctx, cache, &deck, &options, scale, keep);
            }
        };
        draw(&mut cache);
        let key = deck.slides[pass % deck.slides.len()].key.clone();
        cache.invalidate(&PartChanges::of(SLIDE, [key.as_str()]));
        draw(&mut cache);
        let now = held(&cache);
        assert!(now.1 <= PICTURE_BUDGET, "pass {pass}: {now:?}");
        assert!(now.2 <= DRAWN_LIMIT, "pass {pass}: {now:?}");
        assert!(now.3.1 <= DRAWERS);
        match first {
            None => first = Some(now),
            Some(was) => assert_eq!(now, was, "pass {pass}"),
        }
    }
}

/// A source whose slides are drawn one at a time, each when the test says so.
struct Held {
    slides: DrawSource,
    go: Mutex<Receiver<()>>,
    begun: Mutex<BTreeSet<usize>>,
}

impl PageSource for Held {
    type Drawing = DrawnSlide;

    fn draw(&self, page: usize) -> Result<DrawnSlide, CanvasError> {
        self.begun.lock().unwrap().insert(page);
        self.go.lock().unwrap().recv().unwrap();
        self.slides.draw(page)
    }
}

#[test]
fn a_large_slide_the_screen_has_left_is_not_drawn_before_the_one_it_shows() {
    // 2880 by 1620 pixels, past what the threads draw beside another large one.
    const LARGE: f64 = 2.25;
    let ctx = Context::default();
    ctx.input_mut(|i| i.max_texture_side = 16384);
    let s = state(Mode::View, 0, false);
    let deck = Arc::new(many_slides(&s, 4));
    let options = s.fonts.options();
    let (go, wait) = mpsc::channel();
    let held = Arc::new(Held {
        slides: DrawSource::new(Arc::clone(&deck), s.fonts.clone()),
        go: Mutex::new(wait),
        begun: Mutex::default(),
    });
    let mut cache = SlideCache::default();
    PageCache::set_source(&mut cache, Some(Arc::clone(&held) as _));
    let ask = |cache: &mut SlideCache, index: usize| {
        let got = cache.picture_ahead(&ctx, &deck, index, LARGE, Need::Shown, true);
        // A list beside the slide shows the first one small.
        cache.picture_ahead(&ctx, &deck, 0, 0.25, Need::Shown, false);
        cache.pump(&ctx, &deck, &options, true);
        matches!(got, Ahead::Drawn(_))
    };
    // The screen moves on to slide 3 while slide 1 is drawn.
    for index in [1, 2, 3] {
        assert!(!ask(&mut cache, index));
    }
    assert_eq!(cache.ahead_count(), (1, 2), "slide 3 waits for slide 1");
    for _ in 0..deck.slides.len() {
        go.send(()).unwrap();
    }
    let end = Instant::now() + Duration::from_secs(60);
    while !ask(&mut cache, 3) {
        assert!(Instant::now() < end, "the drawing threads never landed");
        sleep(Duration::from_millis(5));
    }
    assert_eq!(*held.begun.lock().unwrap(), BTreeSet::from([0, 1, 3]));
}

#[test]
fn a_change_between_slides_waits_for_the_large_drawing_on_the_threads() {
    let ctx = Context::default();
    ctx.input_mut(|i| i.max_texture_side = 16384);
    let mut s = with_source(state_edited("tests/deck", Mode::View, 0, false, |files| {
        let source = String::from_utf8(files["slides/columns.tsx"].clone()).unwrap();
        let faded = source.replacen("<Slide ", "<Slide transition={{ fade: true }} ", 1);
        assert_ne!(faded, source, "the slide's element");
        files.insert("slides/columns.tsx".into(), faded.into_bytes());
    }));
    let deck = Arc::clone(&DeckModel::of(s.session.built().unwrap()).deck);
    let options = s.fonts.options();
    let (go, wait) = mpsc::channel::<()>();
    // A drawing as large as the slides are shown, held back until the test lets it go.
    let other = Task {
        id: u64::MAX,
        bytes: 2880 * 1620 * 4,
        run: Box::new(move || Box::new(wait.recv().is_ok())),
    };
    assert!(
        s.canvas
            .cache_mut()
            .drawers()
            .send_task(&ctx, other)
            .is_ok()
    );
    let [from, to] = [0, 1].map(|i| SlideTimeline::read(&deck, i).unwrap());
    let space = egui::Rect::from_min_size(Pos2::ZERO, vec2(2880.0, 1620.0));
    let mut prepared = || {
        let (page, played) = s.canvas.split();
        let change = Playing::Transition {
            from: Some(0),
            from_timeline: &from,
            timeline: &to,
            t: 0,
        };
        let scene = PlayedScene::new(change, played);
        let all = AheadLimits {
            layers: usize::MAX,
            lay_out: true,
            pixels: None,
        };
        let got = Canvas::new(SlideDrawer::new(&deck, &options), 1)
            .zoom(Zoom::Fit)
            .scene(&scene)
            .ahead()
            .prepared(&ctx, space, page, all)
            .unwrap();
        s.canvas.cache_mut().pump(&ctx, &deck, &options, true);
        (got, s.canvas.cache().ahead_count())
    };
    // The slides are laid out by the threads, then their layers wait for the other drawing.
    let end = Instant::now() + Duration::from_secs(60);
    while !matches!(prepared(), (Prepared::Waiting, (1.., 1))) {
        assert!(Instant::now() < end, "{:?}", prepared());
        sleep(Duration::from_millis(5));
    }
    go.send(()).unwrap();
    while prepared().0 != Prepared::Ready {
        assert!(Instant::now() < end, "{:?}", prepared());
        sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_picture_on_the_screen_is_never_let_go_for_one_drawn_ahead() {
    // Two pictures of this size fit in the budget and three do not.
    const SCALE: f64 = 4.0;
    let ctx = Context::default();
    ctx.input_mut(|i| i.max_texture_side = 16384);
    let s = state(Mode::View, 0, false);
    let deck = Arc::new(many_slides(&s, 4));
    let options = s.fonts.options();
    let mut cache = SlideCache::default();
    cache.set_source(Some(DrawSource::new(Arc::clone(&deck), s.fonts.clone())));
    // A show's frame: the slide shown, then the next and the previous ones ahead.
    let frame = |cache: &mut SlideCache, [shown, next, previous]: [usize; 3]| {
        let shown = cache.picture_ahead(&ctx, &deck, shown, SCALE, Need::Shown, true);
        let ahead =
            [next, previous].map(|i| cache.picture_ahead(&ctx, &deck, i, SCALE, Need::Ahead, true));
        cache.pump(&ctx, &deck, &options, true);
        (shown, ahead)
    };
    let settle = |cache: &mut SlideCache, slides: [usize; 3]| {
        let end = Instant::now() + Duration::from_secs(60);
        let mut came = false;
        loop {
            let (shown, _) = frame(cache, slides);
            let drawn = matches!(shown, Ahead::Drawn(_));
            assert!(drawn || !came, "the picture shown went: {shown:?}");
            came = drawn;
            if came && cache.ahead_count() == (0, 0) {
                break;
            }
            assert!(Instant::now() < end, "the drawing threads never landed");
            sleep(Duration::from_millis(2));
        }
    };
    settle(&mut cache, [1, 2, 0]);
    let one = cache.pictures().1 / cache.pictures().0;
    assert!(
        2 * one <= PICTURE_BUDGET && 3 * one > PICTURE_BUDGET,
        "{one}"
    );
    let (_, [next, previous]) = frame(&mut cache, [1, 2, 0]);
    assert!(matches!(next, Ahead::Drawn(_)), "the next slide: {next:?}");
    assert!(matches!(previous, Ahead::Waiting), "no room: {previous:?}");
    // What does not fit is not drawn over and over.
    let rastered = cache.work().rastered;
    for _ in 0..8 {
        frame(&mut cache, [1, 2, 0]);
        assert_eq!(cache.ahead_count(), (0, 0));
    }
    assert_eq!(cache.work().rastered, rastered);
    // The turn shows the slide drawn ahead at once, and it stays while the one after is drawn.
    let (shown, _) = frame(&mut cache, [2, 3, 1]);
    assert!(matches!(shown, Ahead::Drawn(_)), "{shown:?}");
    settle(&mut cache, [2, 3, 1]);
    assert_eq!(cache.work().rastered, rastered + 1);
}

#[test]
fn a_picture_too_large_to_stay_beside_the_one_shown_goes_once_it_is_off_the_screen() {
    // One picture of this size fits in the budget and two do not.
    const SCALE: f64 = 6.0;
    let ctx = Context::default();
    ctx.input_mut(|i| i.max_texture_side = 16384);
    let s = state(Mode::View, 0, false);
    let deck = Arc::new(many_slides(&s, 2));
    let options = s.fonts.options();
    let mut cache = SlideCache::default();
    cache.set_source(Some(DrawSource::new(Arc::clone(&deck), s.fonts.clone())));
    let end = Instant::now() + Duration::from_secs(60);
    // The first slide is shown, then stays on the screen while the second one is waited for.
    for shown in [&[0][..], &[0, 1][..]] {
        loop {
            let drawn = shown.iter().all(|i| {
                let picture = cache.picture_ahead(&ctx, &deck, *i, SCALE, Need::Shown, true);
                matches!(picture, Ahead::Drawn(_))
            });
            cache.pump(&ctx, &deck, &options, true);
            if drawn {
                break;
            }
            assert!(Instant::now() < end, "the drawing threads never landed");
            sleep(Duration::from_millis(2));
        }
    }
    let (count, bytes) = cache.pictures();
    assert!(count == 2 && bytes > PICTURE_BUDGET, "{count}: {bytes}");
    // The frame that shows the second slide alone lets go of the first.
    let shown = cache.picture_ahead(&ctx, &deck, 1, SCALE, Need::Shown, true);
    assert!(matches!(shown, Ahead::Drawn(_)), "{shown:?}");
    cache.pump(&ctx, &deck, &options, true);
    let (count, bytes) = cache.pictures();
    assert!(count == 1 && bytes <= PICTURE_BUDGET, "{count}: {bytes}");
}

#[test]
fn a_canvas_whose_cache_is_not_pumped_lets_go_of_the_pictures_it_showed() {
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, s: &mut State| {
                let deck = &DeckModel::of(s.session.built().unwrap()).deck;
                let options = s.fonts.options();
                Canvas::new(SlideDrawer::new(deck, &options), s.index).show(ui, &mut s.canvas);
            },
            state(Mode::View, 0, false),
        );
    // Each zoom is a picture of its own; together they pass the budget.
    let mut made = 0;
    for step in 0..40 {
        let zoom = 1.2 + 0.01 * step as f32;
        h.state_mut().canvas.zoom = Zoom::Scale(zoom);
        h.step();
        made += (1280.0 * 720.0 * 4.0 * zoom * zoom) as usize;
        assert!(h.state().canvas.cache().pictures().1 <= PICTURE_BUDGET);
    }
    assert!(made > PICTURE_BUDGET, "{made}");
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
fn a_finger_on_a_zoomed_slide_scrolls_it_and_a_mouse_drag_does_not() {
    let mut h = ahead_harness(state(Mode::View, 0, false));
    h.state_mut().0.canvas.zoom = Zoom::Scale(3.0);
    h.step();
    let at = pos2(640.0, 360.0);
    touch_drag(&mut h, at, at + vec2(-200.0, -100.0), 1);
    let pan = h.state().0.canvas.pan;
    assert!(pan.x > 150.0 && pan.y > 50.0, "{pan:?}");

    let mut h = ahead_harness(state(Mode::View, 0, false));
    h.state_mut().0.canvas.zoom = Zoom::Scale(3.0);
    h.step();
    h.drag_at(at);
    h.step();
    for step in 1..=8 {
        h.hover_at(at + vec2(-25.0 * step as f32, 0.0));
        h.step();
    }
    h.drop_at(at + vec2(-200.0, 0.0));
    h.step();
    assert_eq!(h.state().0.canvas.pan, egui::Vec2::ZERO, "a mouse drag");
}

#[test]
fn the_slides_next_to_the_one_shown_are_drawn_ahead_at_its_size() {
    let mut h = ahead_harness(state(Mode::View, 1, false));
    until(&mut h, |(_, seen)| !seen.waiting);
    // The neighbours are asked for once the slide shown is drawn, and land later.
    until(&mut h, |(s, _)| {
        let deck = &DeckModel::of(s.session.built().unwrap()).deck;
        deck.slides
            .iter()
            .all(|slide| s.canvas.cache().holds_drawing(&slide.key))
            && s.canvas.cache().ahead_count() == (0, 0)
    });
    let (s, _) = h.state();
    assert_eq!(
        s.canvas.cache().pictures().0,
        3,
        "the slide shown and both neighbours"
    );
    let drawn = s.canvas.cache().work().drawn;

    // A move on shows the next slide drawn in its first frame, with nothing drawn for it.
    h.state_mut().0.index = 2;
    h.step();
    assert!(!h.state().1.waiting, "the next slide is drawn at once");
    assert_eq!(h.state().0.canvas.cache().work().drawn, drawn);
}

/// What the canvas of [`otherwise_harness`] shows.
struct Otherwise {
    s: State,
    /// The deck shown in place of the build's.
    other: Option<Arc<Deck>>,
    waiting: bool,
    standing: bool,
}

/// The first slide drawn ahead, of the build's deck or of another one from a source of its own.
fn otherwise_harness(mut s: State) -> Harness<'static, Otherwise> {
    let source = source(&s);
    s.canvas.cache_mut().set_source(Some(source));
    Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, o: &mut Otherwise| {
                let Otherwise { s, other, .. } = o;
                let deck = &DeckModel::of(s.session.built().unwrap()).deck;
                let options = s.fonts.options();
                let shown = other.as_ref().unwrap_or(deck);
                let own: Option<Source<DrawnSlide>> = match &*other {
                    Some(deck) => {
                        Some(Arc::new(DrawSource::new(Arc::clone(deck), s.fonts.clone())))
                    }
                    None => None,
                };
                let out = Canvas::new(SlideDrawer::new(shown, &options), 0)
                    .ahead_from(own)
                    .show(ui, &mut s.canvas);
                s.canvas.cache_mut().pump(ui.ctx(), deck, &options, true);
                (o.waiting, o.standing) = (out.waiting, out.standing);
            },
            Otherwise {
                s,
                other: None,
                waiting: true,
                standing: false,
            },
        )
}

/// A slide shown otherwise than the build has it, under a key of its own, is drawn from the
/// source its canvas names. The build's picture stands in for it meanwhile, and its own for the
/// build's; a build that changes the slide drops what is kept of both.
#[test]
fn a_slide_shown_otherwise_than_the_build_has_it_is_drawn_from_its_own_source() {
    let mut h = otherwise_harness(state(Mode::View, 0, false));
    let settled =
        |o: &Otherwise| !o.waiting && !o.standing && o.s.canvas.cache().ahead_count() == (0, 0);
    until(&mut h, settled);
    let build = Arc::clone(&DeckModel::of(h.state().s.session.built().unwrap()).deck);
    let key = build.slides[0].key.clone();
    let marked = format!("{key}{SHOWN_OTHERWISE}other");
    // The first slide with what the second one holds.
    let mut other = Deck::clone(&build);
    let mut slide = Slide::clone(&build.slides[1]);
    slide.key.clone_from(&marked);
    other.slides[0] = slide.shared();
    h.state_mut().other = Some(Arc::new(other));
    h.step();
    assert!(h.state().standing, "the build's picture stands in");
    until(&mut h, settled);
    let boxes = |o: &Otherwise, key: &str, index: usize| {
        let kept = o.s.canvas.cache().kept(key, index);
        kept.map(|drawn| {
            drawn
                .boxes
                .iter()
                .map(|b| b.key.clone())
                .collect::<Vec<_>>()
        })
    };
    let shown = boxes(h.state(), &marked, 0).expect("the slide shown keeps its drawing");
    let of_build = boxes(h.state(), &key, 0).expect("the build's stays beside it");
    assert_ne!(shown, of_build, "drawn from the build's deck");

    // Back to the build's slide, whose picture is here.
    h.state_mut().other = None;
    h.step();
    assert!(settled(h.state()), "nothing is drawn for it");

    let changed = PartChanges::of(SLIDE, [key.as_str()]);
    h.state_mut().s.canvas.invalidate(&changed);
    assert_eq!(boxes(h.state(), &key, 0), None);
    assert_eq!(
        boxes(h.state(), &marked, 0),
        None,
        "dropped with the build's"
    );
    h.step();
    assert!(h.state().standing, "an old picture stands in");
    until(&mut h, settled);
}
