//! What a show's screen shows in every frame around a page turn, with the drawing threads
//! running: the slide before, the change between the two and the slide after, one after the
//! other and each at the screen's own size, whether the show was started on the screen or taken
//! there from the presenter view by 「슬라이드 쇼 사용」, on a screen so large that the pictures of
//! three slides do not fit in the canvas's budget, on the audience's display beside the
//! presenter view, on both displays after 「슬라이드 쇼 사용」, for a press that comes before the
//! next slide is drawn, and for a slide whose recorded strokes play on it.

use crate::support;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

#[allow(
    clippy::disallowed_types,
    reason = "reads the pictures a frame painted; it draws nothing"
)]
use egui::Shape;
use egui::{
    Context, Event, FullOutput, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton,
    RawInput, Rect, TextureId, TouchPhase, Vec2, ViewportCommand, ViewportId, ViewportInfo, pos2,
    vec2,
};
use support::motion::{MotionDeck, POINT_MS, STROKE_POINTS, record};
use support::{common, scratch};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_canvas::PICTURE_BUDGET;
use typecore_look::widgets::{Edge, Surface, WindowLayout};
use typecore_session::Session;
use typeslides_doc::ENTRY;
use typeslides_playback::Position;
use typeslides_session::SlidesSession;
use typeslides_viewer::commands::{Command, ViewerCommand};
use typeslides_viewer::presenter::{DisplayHost, DisplayInfo};
use typeslides_viewer::{View, Viewer};

/// The display's size in points, at two device pixels a point: a 5K display.
const LARGE: Vec2 = vec2(2560.0, 1440.0);
/// The size of a notebook's display in points, at two device pixels a point.
const SMALL: Vec2 = vec2(1728.0, 1117.0);
const PIXELS_PER_POINT: f32 = 2.0;
/// The slides of the deck.
const SLIDES: usize = 5;

/// The displays of these names, the first the main one.
struct Displays(&'static [&'static str]);

impl DisplayHost for Displays {
    fn displays(&self) -> Vec<DisplayInfo> {
        (self.0.iter())
            .enumerate()
            .map(|(i, name)| DisplayInfo {
                name: (*name).to_owned(),
                main: i == 0,
            })
            .collect()
    }
}

/// The folder of a deck of [`SLIDES`] still slides, each coming on by `change` (the attribute of
/// `<Slide>`, empty for a cut).
fn deck(name: &str, change: &str) -> PathBuf {
    let root = MotionDeck::default().write(&scratch(name), "turns");
    let (mut imports, mut places) = (String::new(), String::new());
    for i in 0..SLIDES {
        imports += &format!("import P{i} from \"./slides/p{i}\";\n");
        places += &format!("    <P{i} />\n");
        let source = format!(
            r#"import {{ Slide, Title }} from "@typeslides/components";
export default function P() {{
  return (
    <Slide layout="title-content" key="p{i}" {change}>
      <Title>Slide {i}</Title>
    </Slide>
  );
}}
"#
        );
        fs::write(root.join(format!("slides/p{i}.tsx")), source).unwrap();
    }
    let deck = format!(
        r#"import {{ Presentation }} from "@typeslides/components";
import {{ CorporateMaster }} from "./masters/corporate";
{imports}
export default (
  <Presentation slideSize={{{{ width: "33.867cm", height: "19.05cm" }}}}>
    <CorporateMaster />
{places}  </Presentation>
);
"#
    );
    fs::write(root.join("deck.tsx"), deck).unwrap();
    root
}

/// A viewer over the deck in `root`.
fn viewer(root: &Path) -> Viewer {
    let files = typeslides_doc::read_folder(root).unwrap();
    let mut v = Viewer::new(Session::view_files(files, ENTRY, Some(common::app_fonts())));
    let problem = v.session().unwrap().problem();
    assert!(problem.is_none(), "{problem:?}");
    v.set_display_host(Arc::new(Displays(&["Notebook", "Projector"])));
    v
}

/// What a frame showed where the show's slide stands.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    /// The picture of a slide, drawn at the screen's size or a smaller one stretched to it.
    Slide { key: String, sharp: bool },
    /// The layers of a change between two slides, or of a slide something of which plays.
    Layers,
    /// No picture: the show's black.
    Nothing,
}

fn sharp(slide: usize) -> Seen {
    Seen::Slide {
        key: format!("p{slide}"),
        sharp: true,
    }
}

/// The textured places `shape` paints that are not wholly clear.
#[allow(
    clippy::disallowed_types,
    reason = "reads the pictures a frame painted; it draws nothing"
)]
fn pictures(shape: &Shape, out: &mut Vec<(TextureId, Rect)>) {
    match shape {
        Shape::Vec(all) => all.iter().for_each(|s| pictures(s, out)),
        Shape::Rect(r) if r.fill.a() > 0 => {
            if let Some(brush) = &r.brush {
                out.push((brush.fill_texture_id, r.rect));
            }
        }
        Shape::Mesh(m)
            if m.texture_id != TextureId::default()
                && m.vertices.first().is_some_and(|v| v.color.a() > 0) =>
        {
            out.push((m.texture_id, m.calc_bounds()));
        }
        _ => {}
    }
}

/// A notch of the wheel toward the next slide.
fn notch() -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: MouseWheelSource::Wheel,
    }
}

/// The input of a frame of the viewport `id` of `size` points at `ms`.
fn input(id: ViewportId, size: Vec2, ms: u64, events: Vec<Event>) -> RawInput {
    let mut input = RawInput {
        viewport_id: id,
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
        time: Some(ms as f64 / 1000.0),
        max_texture_side: Some(16384),
        events,
        ..RawInput::default()
    };
    input.viewports.insert(
        id,
        ViewportInfo {
            native_pixels_per_point: Some(PIXELS_PER_POINT),
            ..ViewportInfo::default()
        },
    );
    input
}

/// The app's window, and the audience's beside it where the app opens one.
struct Windows {
    ctx: Context,
    v: Viewer,
    ms: u64,
    size: Vec2,
    /// Whether the host draws a bar of its own over the app, which it leaves out of a show.
    bar: bool,
    /// What the audience's window drew this frame.
    audience: Rc<RefCell<Option<FullOutput>>>,
    /// What the audience's window is given in its next frame.
    given: Rc<RefCell<Vec<Event>>>,
    /// What the app's window showed, a run of frames alike once.
    own: Vec<Seen>,
    /// Whether the audience's window stood beside the app's in the last frame.
    beside: bool,
    /// The displays the app's window was sent to, each with what the window showed as it went.
    sent: Vec<(usize, Seen)>,
    /// The name and the width in pixels of each texture the window system holds: one painted
    /// after it was let go of would be drawn from nothing.
    textures: BTreeMap<TextureId, (String, usize)>,
    /// The name of every texture the window system was given, each with its size in it.
    named: BTreeSet<String>,
    /// What the show's screen showed, a run of frames alike once.
    seen: Vec<Seen>,
    /// The most bytes of pixels the canvas held after a frame in its slides' pictures.
    peak: usize,
}

impl Windows {
    /// The app over the deck of [`deck`], its window as large as a document window.
    fn open(name: &str, change: &str) -> Self {
        Self::over(viewer(&deck(name, change)))
    }

    /// The app showing `v`, its window as large as a document window.
    fn over(v: Viewer) -> Self {
        let ctx = Context::default();
        ctx.set_embed_viewports(false);
        let audience: Rc<RefCell<Option<FullOutput>>> = Rc::default();
        let drew = Rc::clone(&audience);
        let given: Rc<RefCell<Vec<Event>>> = Rc::default();
        let events = Rc::clone(&given);
        Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
            let ms = (ctx.input(|i| i.time) * 1000.0).round() as u64;
            let input = input(viewport.ids.this, LARGE, ms, events.take());
            let out = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
            *drew.borrow_mut() = Some(out);
        });
        let mut w = Windows {
            ctx,
            v,
            ms: 0,
            size: vec2(1280.0, 800.0),
            bar: false,
            audience,
            given,
            own: Vec::new(),
            beside: false,
            sent: Vec::new(),
            textures: BTreeMap::new(),
            named: BTreeSet::new(),
            seen: Vec::new(),
            peak: 0,
        };
        w.settle();
        w
    }

    /// What `out` shows of a slide fitted to a window of `size` points, whose pictures are named
    /// by the canvas after their slide.
    fn seen_in(&self, out: &FullOutput, size: Vec2) -> Seen {
        let slide = Rect::from_min_size(pos2(0.0, 0.0), size).area();
        let mut painted = Vec::new();
        for shape in &out.shapes {
            pictures(&shape.shape, &mut painted);
        }
        painted.retain(|(id, rect)| rect.area() > 0.8 * slide && self.textures.contains_key(id));
        let Some((id, rect)) = painted.last() else {
            return Seen::Nothing;
        };
        let (name, width) = &self.textures[id];
        let mut name = name.split(' ');
        match name.next() {
            Some("page") => Seen::Slide {
                key: name.next().unwrap_or_default().to_owned(),
                sharp: *width as f32 + 1.0 >= rect.width() * PIXELS_PER_POINT,
            },
            _ => Seen::Layers,
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.ms += 16;
        let input = input(ViewportId::ROOT, self.size, self.ms, events);
        let (v, bar) = (&mut self.v, self.bar);
        let mut out = self.ctx.run_ui(input, |ui| {
            v.logic_at(ui.ctx(), Instant::now());
            v.show_under(ui, |v, ui| {
                if bar && v.view() != View::Show {
                    WindowLayout::new(ui, "host").bar(Edge::Top, Surface::Chrome, |ui| {
                        ui.allocate_space(vec2(1.0, 20.0));
                    });
                }
            });
        });
        self.peak = self.peak.max(self.v.canvas().cache().pictures().1);
        let played = self.v.canvas().played();
        let (layers, budget) = (played.held().2, played.budget());
        assert!(layers <= budget, "layers of {layers} bytes past {budget}");
        let mut audience = self.audience.borrow_mut().take();
        self.beside = audience.is_some();
        // What a frame lets go of goes after it is painted.
        let mut gone = Vec::new();
        for out in [Some(&mut out), audience.as_mut()].into_iter().flatten() {
            let textures = self.ctx.tex_manager();
            let textures = textures.read();
            for id in out.textures_delta.set.keys() {
                if let Some(meta) = textures.meta(*id) {
                    self.named.insert(meta.name.clone());
                    self.textures
                        .insert(*id, (meta.name.clone(), meta.resolution[0]));
                }
            }
            gone.extend(out.textures_delta.free.iter().copied());
            out.textures_delta.clear();
        }
        for command in &out.viewport_output[&ViewportId::ROOT].commands {
            if let ViewportCommand::SetMonitor(display) = command {
                self.sent.push((*display, self.seen_in(&out, self.size)));
            }
        }
        let own = self.seen_in(&out, self.size);
        let seen = match &audience {
            Some(audience) => self.seen_in(audience, LARGE),
            None => own.clone(),
        };
        if self.own.last() != Some(&own) {
            self.own.push(own);
        }
        if self.seen.last() != Some(&seen) {
            self.seen.push(seen);
        }
        for id in gone {
            self.textures.remove(&id);
        }
    }

    /// Frames until the show stands on a slide and nothing is drawn ahead or waits to be.
    fn settle(&mut self) {
        let end = Instant::now() + Duration::from_secs(120);
        let mut quiet = 0;
        while quiet < 3 {
            let ahead = self.v.canvas().cache().ahead_count();
            assert!(
                Instant::now() < end,
                "never still: {ahead:?} {:?}",
                self.seen
            );
            self.frame(Vec::new());
            let moves = matches!(self.v.show_position(), Some(Position::Transition { .. }))
                || self.v.show_waits() == Some(true);
            let still = !moves && self.v.canvas().cache().ahead_count() == (0, 0);
            quiet = if still { quiet + 1 } else { 0 };
            sleep(Duration::from_millis(2));
        }
    }

    /// Presses 「다음」; what the windows showed is kept from the frame before it.
    fn press_next(&mut self) {
        for seen in [&mut self.seen, &mut self.own] {
            let last = seen.pop();
            *seen = last.into_iter().collect();
        }
        self.press_on();
    }

    /// Presses 「다음」, after the presses before it.
    fn press_on(&mut self) {
        let next = [true, false].map(|pressed| Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        self.frame(next.to_vec());
    }

    /// The show started on the whole screen of `size`, or taken there from the presenter view by
    /// 「슬라이드 쇼 사용」 when `presenter_first`, and settled there.
    fn show_on(&mut self, size: Vec2, presenter_first: bool) {
        if presenter_first {
            self.v.set_view(View::Presenter);
            self.settle();
            let ctx = self.ctx.clone();
            let command = Command::Product(ViewerCommand::UseSlideShow);
            assert!(self.v.run(&ctx, command), "the command runs");
        } else {
            self.v.set_view(View::Show);
        }
        assert_eq!(self.v.view(), View::Show);
        // The window system takes a frame to give the window its display.
        self.frame(Vec::new());
        self.size = size;
        self.settle();
        assert_eq!(self.seen.last(), Some(&sharp(0)));
    }
}

/// Turns two pages of a settled show, each pressed once nothing is being drawn, and compares
/// what the screen showed with the slide before, `change` and the slide after.
fn turns_show(w: &mut Windows, change: &[Seen], arm: &str) {
    for slide in 0..2 {
        w.press_next();
        w.settle();
        let mut expected = vec![sharp(slide)];
        expected.extend_from_slice(change);
        expected.push(sharp(slide + 1));
        assert_eq!(w.seen, expected, "{arm}, the turn from slide {slide}");
    }
}

#[test]
fn a_cut_on_a_large_display_shows_one_slide_and_then_the_next() {
    for presenter_first in [false, true] {
        let mut w = Windows::open(&format!("turn-cut-{presenter_first}"), "");
        w.show_on(LARGE, presenter_first);
        turns_show(&mut w, &[], &format!("presenter first: {presenter_first}"));
    }
}

#[test]
fn a_fade_on_a_large_display_ends_on_its_slide() {
    let mut w = Windows::open("turn-fade", r#"transition={{ fade: true, spd: "fast" }}"#);
    w.show_on(LARGE, true);
    turns_show(&mut w, &[Seen::Layers], "a fade");
}

#[test]
fn a_cut_on_the_audiences_large_display_shows_one_slide_and_then_the_next() {
    let mut w = Windows::open("turn-audience", "");
    w.size = SMALL;
    w.v.set_view(View::Presenter);
    w.settle();
    assert_eq!(w.seen.last(), Some(&sharp(0)), "the audience's slide");
    turns_show(&mut w, &[], "the audience's display");
}

/// 「슬라이드 쇼 사용」 with two displays shows the slides on both: the app's window draws them where
/// the presenter view stood and the audience's keeps its own, a press on either turns both, and
/// 「발표자 보기 표시」 brings the presenter view back beside it.
#[test]
fn use_slide_show_shows_the_slides_on_both_displays_until_the_presenter_view_is_back() {
    let mut w = Windows::open("turn-use", "");
    w.size = SMALL;
    w.v.set_view(View::Presenter);
    w.settle();
    assert!(w.beside, "two windows with the presenter view");
    w.seen = vec![sharp(0)];
    w.sent.clear();
    let ctx = w.ctx.clone();
    let command = Command::Product(ViewerCommand::UseSlideShow);
    assert!(w.v.run(&ctx, command), "the command runs");
    w.settle();
    let both = |w: &Windows, slide: usize| {
        assert!(w.beside, "the audience's window stays, slide {slide}");
        assert_eq!(w.own.last(), Some(&sharp(slide)), "the app's window");
    };
    both(&w, 0);
    assert_eq!(w.seen, [sharp(0)], "the audience's display");
    // A key in the app's window, twice, then a click and a notch of the wheel in the audience's.
    // The audience's next slide is drawn ahead and kept, though the pictures of both displays do
    // not fit in the canvas's budget: the press changes it in its own frame.
    for slide in 1..=2 {
        w.press_next();
        let turned = [sharp(slide - 1), sharp(slide)];
        assert_eq!(w.seen, turned, "the frame of the press");
        w.settle();
        both(&w, slide);
        assert_eq!(w.seen, turned);
        assert_eq!(w.own, turned, "the app's window");
    }
    let at = pos2(LARGE.x / 2.0, LARGE.y / 2.0);
    let click = [true, false].map(|pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    for (events, slide) in [
        ([vec![Event::PointerMoved(at)], click.to_vec()].concat(), 3),
        (vec![notch()], 4),
    ] {
        *w.given.borrow_mut() = events;
        w.seen = vec![sharp(slide - 1)];
        w.settle();
        both(&w, slide);
        assert_eq!(w.seen, [sharp(slide - 1), sharp(slide)]);
    }
    let back = Command::Product(ViewerCommand::ShowPresenter);
    assert!(w.v.run(&ctx, back), "the command runs");
    w.settle();
    assert_eq!(w.v.view(), View::Presenter);
    assert!(w.beside, "two windows with the presenter view");
    assert_eq!(
        w.seen.last(),
        Some(&sharp(4)),
        "the audience keeps its slide"
    );
    assert_eq!(
        w.seen.len(),
        2,
        "nothing else came on the audience's display"
    );
    assert!(
        w.sent.is_empty(),
        "no window went to another display: {:?}",
        w.sent
    );
}

/// Three presses at once with the slide show on both displays: the slide the second one brought
/// is left before the audience's display has it, so the app's own window draws none of it, and
/// draws the last one after the audience's display has its own.
#[test]
fn a_slide_left_before_the_audience_has_it_is_not_drawn_for_the_apps_own_window() {
    let mut w = Windows::open("turn-use-thrice", "");
    w.size = SMALL;
    w.v.set_view(View::Presenter);
    w.settle();
    let ctx = w.ctx.clone();
    let command = Command::Product(ViewerCommand::UseSlideShow);
    assert!(w.v.run(&ctx, command), "the command runs");
    w.settle();
    // The pictures of the slide `n` at the size of each window.
    let audience = |w: &Windows, n: usize| w.named.contains(&format!("page p{n} 5120x2880"));
    let own = |w: &Windows, n: usize| w.named.contains(&format!("page p{n} 3456x1944"));
    assert!(
        own(&w, 0),
        "the first slide in the app's window: {:?}",
        w.named
    );
    w.press_next();
    for _ in 0..2 {
        assert!(
            !audience(&w, 2),
            "the presses come before the slide is drawn"
        );
        w.press_on();
    }
    let end = Instant::now() + Duration::from_secs(120);
    while !audience(&w, 3) {
        assert!(Instant::now() < end, "never drawn: {:?}", w.named);
        assert!(!own(&w, 3), "the audience's display goes first");
        sleep(Duration::from_millis(2));
        w.frame(Vec::new());
    }
    w.settle();
    assert_eq!(w.seen.last(), Some(&sharp(3)), "the audience's display");
    assert_eq!(w.own.last(), Some(&sharp(3)), "the app's window");
    assert!(
        own(&w, 3) && !own(&w, 2),
        "the slide left is not drawn: {:?}",
        w.named
    );
}

/// The wheel over the ruler on the audience's display turns the ruler and no slide, as in the app's
/// window: the slide stands in another place and size in each.
#[test]
fn the_wheel_over_the_ruler_turns_no_slide_on_either_display() {
    let mut w = Windows::open("turn-use-ruler", "");
    w.size = SMALL;
    w.v.set_view(View::Presenter);
    w.settle();
    let ctx = w.ctx.clone();
    for command in [ViewerCommand::UseSlideShow, ViewerCommand::Ruler] {
        assert!(w.v.run(&ctx, Command::Product(command)), "{command:?} runs");
        w.settle();
    }
    // The ruler lies level in the middle of the slide.
    let turn = |size: Vec2, down: f32| {
        vec![
            Event::PointerMoved(pos2(size.x / 2.0, size.y * down)),
            notch(),
        ]
    };
    *w.given.borrow_mut() = turn(LARGE, 0.5);
    w.settle();
    assert_eq!(w.v.showing(), Some(0), "over it on the audience's display");
    w.frame(turn(SMALL, 0.5));
    w.settle();
    assert_eq!(w.v.showing(), Some(0), "over it in the app's window");
    *w.given.borrow_mut() = turn(LARGE, 0.8);
    w.settle();
    assert_eq!(
        w.v.showing(),
        Some(1),
        "beside it on the audience's display"
    );
}

/// A fade on both displays begins once the audience's slides are drawn. The app's window keeps the
/// slide before it until its own are, and holds no time of the show for them.
#[test]
fn a_fade_on_both_displays_begins_with_the_audiences() {
    let mut w = Windows::open(
        "turn-use-fade",
        r#"transition={{ fade: true, spd: "slow" }}"#,
    );
    w.size = SMALL;
    w.v.set_view(View::Presenter);
    w.settle();
    let ctx = w.ctx.clone();
    let command = Command::Product(ViewerCommand::UseSlideShow);
    assert!(w.v.run(&ctx, command), "the command runs");
    w.settle();
    for slide in 0..2 {
        w.press_next();
        w.settle();
        let (before, after) = (sharp(slide), sharp(slide + 1));
        assert_eq!(w.seen, [before.clone(), Seen::Layers, after.clone()]);
        let own = &w.own;
        assert_eq!((own.first(), own.last()), (Some(&before), Some(&after)));
        assert!(
            own[1..own.len() - 1].iter().all(|s| *s == Seen::Layers),
            "the app's window: {own:?}"
        );
    }
}

#[test]
fn a_window_resized_during_a_show_keeps_the_slide_on_it() {
    let mut w = Windows::open("turn-resized", "");
    w.show_on(SMALL, false);
    w.seen.clear();
    for size in [LARGE, SMALL] {
        w.size = size;
        w.settle();
    }
    let shown = |seen: &Seen| matches!(seen, Seen::Slide { key, .. } if key == "p0");
    assert!(w.seen.iter().all(shown), "{:?}", w.seen);
    assert_eq!(w.seen.last(), Some(&sharp(0)));
    turns_show(&mut w, &[], "after the resize");
}

#[test]
fn the_audiences_slide_stays_while_the_presenter_view_is_hidden_and_the_displays_swap() {
    let mut w = Windows::open("turn-hidden", "");
    w.size = SMALL;
    w.v.set_view(View::Presenter);
    w.settle();
    w.seen = vec![sharp(0)];
    for (command, slide) in [
        (ViewerCommand::SwapDisplays, 0),
        (ViewerCommand::HidePresenter, 1),
    ] {
        let ctx = w.ctx.clone();
        assert!(w.v.run(&ctx, Command::Product(command)), "{command:?} runs");
        w.settle();
        assert_eq!(w.seen, [sharp(slide)], "{command:?}");
        w.press_next();
        w.settle();
        assert_eq!(
            w.seen,
            [sharp(slide), sharp(slide + 1)],
            "after {command:?}"
        );
        w.seen = vec![sharp(slide + 1)];
    }
    // Both windows draw the slide show now. A press on a slide not drawn yet waits in each.
    w.press_next();
    w.press_next();
    w.settle();
    assert_eq!(w.seen, [sharp(3), sharp(4)]);
}

#[test]
fn a_press_before_the_next_slide_is_drawn_keeps_the_one_shown_until_it_is() {
    let mut w = Windows::open("turn-early", "");
    w.show_on(SMALL, false);
    // The first press comes on a slide drawn ahead, the next ones on slides that are not.
    w.press_next();
    let mut waited = false;
    for slide in 1..4 {
        w.press_next();
        waited |= w.v.show_waits() == Some(true);
        while w.v.show_waits() == Some(true) {
            sleep(Duration::from_millis(2));
            w.frame(Vec::new());
        }
        assert_eq!(
            w.seen,
            [sharp(slide), sharp(slide + 1)],
            "the turn from slide {slide}"
        );
    }
    assert!(waited, "a slide not drawn yet is waited for");
}

/// A host that leaves its bar out of a show leaves it out of the first frame of one a key starts:
/// the slide is drawn once, at the size it stays.
#[test]
fn a_show_a_key_starts_under_a_hosts_bar_draws_its_slide_at_one_size() {
    let mut w = Windows::open("turn-bar", "");
    w.v.set_display_host(Arc::new(Displays(&["Notebook"])));
    w.bar = true;
    // As high as the slide itself, so the bar would make it smaller.
    w.size = vec2(1280.0, 720.0);
    w.settle();
    let before = w.named.clone();
    w.frame(vec![Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT,
    }]);
    assert_eq!(w.v.view(), View::Show, "the key starts the show");
    w.settle();
    let drawn = w.named.difference(&before);
    let sizes: Vec<_> = drawn.filter(|n| n.starts_with("page p0 ")).collect();
    assert_eq!(sizes, ["page p0 2560x1440"]);
}

/// Each picture begun is shown once it is drawn, though the show has gone on by then: none is
/// drawn for nothing.
#[test]
fn presses_that_come_faster_than_the_slides_are_drawn_still_turn_them() {
    let mut w = Windows::open("turn-fast", "");
    w.show_on(SMALL, false);
    // To a slide drawn ahead, then on over the ones after it, which are not.
    w.press_next();
    assert_eq!(w.seen, [sharp(0), sharp(1)]);
    w.seen.remove(0);
    let drawn = w.v.canvas().cache().work().rastered;
    for _ in 0..3 {
        w.press_on();
    }
    while w.v.show_waits() == Some(true) {
        sleep(Duration::from_millis(2));
        w.frame(Vec::new());
    }
    let drawn = w.v.canvas().cache().work().rastered - drawn;
    assert_eq!(w.seen[..2], [sharp(1), sharp(2)], "{:?}", w.seen);
    assert_eq!(w.seen.last(), Some(&sharp(4)), "{:?}", w.seen);
    let shown = w.seen.len() as u64 - 1;
    assert_eq!(drawn, shown, "slides drawn against {:?}", w.seen);
}

#[test]
fn a_show_holds_no_more_pictures_than_the_budget_whatever_the_displays_size() {
    for (name, change, last) in [
        ("cut", "", 4),
        // A press during a change ends the change.
        ("fade", r#"transition={{ fade: true, spd: "fast" }}"#, 3),
    ] {
        for size in [vec2(1920.0, 1080.0), LARGE] {
            let mut w = Windows::open(&format!("turn-peak-{name}-{}", size.y), change);
            w.show_on(size, true);
            w.peak = 0;
            for _ in 0..2 {
                w.press_next();
                w.settle();
            }
            // Presses that do not wait for a slide to be drawn.
            for _ in 0..2 {
                w.press_next();
            }
            w.settle();
            assert_eq!(w.seen.last(), Some(&sharp(last)), "{name} at {size:?}");
            assert!(
                w.peak <= PICTURE_BUDGET,
                "{name} at {size:?}: {} bytes",
                w.peak
            );
        }
    }
}

#[test]
fn a_recorded_slide_comes_on_once_it_is_drawn_and_its_strokes_draw_no_slide_again() {
    // Long after the slide comes on, so what is drawn ahead there is done.
    const START_MS: u32 = 300_000;
    let root = deck("turn-recorded", "");
    let slide = root.join("slides/p1.tsx");
    let source = fs::read_to_string(&slide).unwrap();
    fs::write(&slide, record(&root, &source, 2 * START_MS, START_MS)).unwrap();
    let mut w = Windows::over(viewer(&root));
    w.show_on(LARGE, false);
    w.press_next();
    w.settle();
    assert_eq!(
        w.seen,
        [sharp(0), Seen::Layers],
        "the turn to the recorded slide"
    );
    let shown = |w: &Windows| match w.v.show_position() {
        Some(Position::Step {
            slide: 1, shown, ..
        }) => *shown,
        at => panic!("not on the recorded slide: {at:?}"),
    };
    w.ms += u64::from(START_MS - 100 - shown(&w));
    w.frame(Vec::new());
    assert!(shown(&w) < START_MS, "{} ms", shown(&w));
    let slides = w.v.canvas().cache().work();
    let layers = w.v.canvas().played().work().layers;
    while shown(&w) < START_MS + POINT_MS * STROKE_POINTS {
        w.frame(Vec::new());
        assert_eq!(w.v.show_waits(), Some(false), "at {} ms", shown(&w));
    }
    let points = u64::from(STROKE_POINTS);
    assert_eq!(w.v.canvas().played().work().layers, layers + points);
    assert_eq!(w.v.canvas().cache().work(), slides);
    assert_eq!(w.seen, [sharp(0), Seen::Layers], "while the points play");
}
