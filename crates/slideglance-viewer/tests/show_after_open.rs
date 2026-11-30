//! A slide show started as soon as a presentation is shown draws each slide it comes to, and
//! the window is asked for every frame that does: frames run only when something asked for
//! one, as the app runs them.

#![cfg(not(target_arch = "wasm32"))]
// The test reads the textures a frame painted off its shapes, which screens never draw.
#![expect(
    clippy::disallowed_types,
    reason = "the frame's shapes are read, not drawn"
)]

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use cpu_time::ThreadTime;
use egui::epaint::Shape;
use egui::{Context, RawInput, Rect, TextureId, ViewportId, pos2, vec2};
use slideglance_doc::ENTRY;
use slideglance_doc::read_folder;
use slideglance_font::{AppFonts, ArrivingSource};
use slideglance_playback::Position;
use slideglance_session::SlidesSession;
use slideglance_viewer::AppCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{View, Viewer};
use support::{deck_in, scratch, viewer_in};
use typecore_doc::Files;
use typecore_session::Session;

/// How long a frame nobody asked for is waited for before the window counts as stalled: past
/// the longest a slide of these tests takes a drawing thread on a loaded machine.
const STALL: Duration = Duration::from_secs(60);

/// Runs the window as the app does: a frame when one was asked for, now or after the delay
/// the last frame named. Says what each frame painted, as the textures its meshes draw.
struct Window {
    ctx: Context,
    next: Option<Instant>,
    /// The longest a frame ran since [`Window::new`], not counting the wait for it.
    longest: Duration,
    /// The most processor time a frame took on the thread that ran it since [`Window::new`]: the
    /// work the frame did itself, which another process taking the processor does not add to.
    longest_work: Duration,
    /// The longest side of a texture the screen takes, `None` for egui's default.
    texture_side: Option<usize>,
}

impl Window {
    fn new() -> Self {
        Window {
            ctx: Context::default(),
            next: Some(Instant::now()),
            longest: Duration::ZERO,
            longest_work: Duration::ZERO,
            texture_side: None,
        }
    }

    /// One frame, whenever it is due; `None` when nothing asked for one within [`STALL`].
    fn frame(&mut self, v: &mut Viewer) -> Option<Vec<TextureId>> {
        self.frame_within(v, STALL)
    }

    /// One frame, whenever it is due; `None` when nothing asked for one within `wait`.
    fn frame_within(&mut self, v: &mut Viewer, wait: Duration) -> Option<Vec<TextureId>> {
        let end = Instant::now() + wait;
        loop {
            let asked = self.ctx.has_requested_repaint_for(&ViewportId::ROOT);
            if asked || self.next.is_some_and(|at| Instant::now() >= at) {
                break;
            }
            if Instant::now() >= end {
                return None;
            }
            sleep(Duration::from_millis(2));
        }
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
            max_texture_side: self.texture_side,
            ..RawInput::default()
        };
        let started = Instant::now();
        let worked = ThreadTime::now();
        let mut output = self.ctx.run_ui(input, |ui| {
            v.logic(ui.ctx());
            v.show(ui);
        });
        self.longest = self.longest.max(started.elapsed());
        self.longest_work = self.longest_work.max(worked.elapsed());
        output.textures_delta.clear();
        let delay = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(Duration::MAX, |o| o.repaint_delay);
        self.next = Instant::now().checked_add(delay);
        Some(
            output
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    Shape::Mesh(m) if m.texture_id != TextureId::default() => Some(m.texture_id),
                    _ => None,
                })
                .collect(),
        )
    }

    /// Frames until `done` holds after one; panics naming `what` when the window stalls.
    fn until(
        &mut self,
        v: &mut Viewer,
        what: &str,
        mut done: impl FnMut(&Viewer, &[TextureId]) -> bool,
    ) {
        loop {
            let Some(painted) = self.frame(v) else {
                panic!("{what}: no frame was asked for in {STALL:?}");
            };
            if done(v, &painted) {
                return;
            }
        }
    }
}

#[test]
fn a_show_started_as_soon_as_a_folder_opens_draws_its_slides() {
    let dir = scratch("show-after-open");
    let deck = deck_in(&dir, "quarterly");
    let mut v = viewer_in(&dir);
    let mut w = Window::new();
    v.open_path(&deck);
    w.until(&mut v, "opening", |v, _| !v.opening_pending());
    v.set_view(View::Show);
    assert_eq!(v.showing(), Some(0));
    let mut first = Vec::new();
    w.until(&mut v, "slide 1", |_, painted| {
        first = painted.to_vec();
        !painted.is_empty()
    });
    // The press is input, which runs a frame.
    v.advance(true);
    w.ctx.request_repaint();
    w.until(&mut v, "slide 2", |v, painted| {
        v.showing() == Some(1) && !painted.is_empty() && painted != first
    });
}

/// The canvas's test deck set in Calibri (Carlito in the app set), which a set holding only
/// its first last-resort face draws only once Carlito has arrived.
fn calibri_deck() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let mut files = read_folder(&root).unwrap();
    files.retain(|path, _| !path.starts_with("fonts/"));
    let theme = String::from_utf8(files["theme.ts"].clone()).unwrap();
    let theme = theme.replace("Slideglance Test Mtx Sample", "Calibri");
    files.insert("theme.ts".to_string(), theme.into_bytes());
    files
}

fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set")
}

#[test]
fn a_show_started_before_its_faces_arrive_draws_its_slides_once_they_do() {
    let dir = font_dir();
    let source = ArrivingSource::new();
    let first = "LiberationSans-Regular.ttf";
    source.insert(first, Arc::new(std::fs::read(dir.join(first)).unwrap()));
    let fonts = Arc::new(AppFonts::new(source.clone()).unwrap());
    let mut v = Viewer::new(Session::view_files(
        calibri_deck(),
        ENTRY,
        Some(Arc::clone(&fonts)),
    ));
    let mut w = Window::new();
    w.until(&mut v, "the first frame", |_, _| true);
    v.set_view(View::Show);
    assert_eq!(v.showing(), Some(0));
    for _ in 0..3 {
        if w.frame(&mut v).is_none() {
            break;
        }
    }
    // The faces each slide asks for arrive while the show runs, as the web viewer fetches
    // them; the app asks the window for a frame when they do.
    let arrive = |v: &mut Viewer, w: &mut Window| {
        let pending = fonts.pending();
        for file in &pending {
            source.insert(
                file.clone(),
                Arc::new(std::fs::read(dir.join(file)).unwrap()),
            );
        }
        if !pending.is_empty() {
            v.faces_arrived();
            w.ctx.request_repaint();
        }
    };
    let first = loop {
        arrive(&mut v, &mut w);
        let painted = w.frame(&mut v).expect("slide 1: no frame was asked for");
        if !painted.is_empty() && fonts.pending().is_empty() {
            break painted;
        }
    };
    // The press is input, which runs a frame.
    v.advance(true);
    w.ctx.request_repaint();
    loop {
        arrive(&mut v, &mut w);
        let Some(painted) = w.frame(&mut v) else {
            panic!("slide 2: no frame was asked for in {STALL:?}");
        };
        if v.showing() == Some(1) && !painted.is_empty() && painted != first {
            break;
        }
    }
}

/// The canvas's test deck with `count` slides of large shapes that glow and soften at their
/// edges after its own: slides whose picture takes a long time to draw at a full screen's
/// size, as photographs framed by glowing panels do.
fn glowing_deck(dir: &Path, count: usize) -> PathBuf {
    glowing_deck_with(dir, count, "")
}

/// [`glowing_deck`], each glowing slide's element carrying `attributes` after its key.
fn glowing_deck_with(dir: &Path, count: usize, attributes: &str) -> PathBuf {
    let deck = deck_in(dir, "glowing");
    let mut slides = String::new();
    for i in 0..count {
        let mut shapes = String::new();
        for j in 0..6 {
            let (x, y) = (1 + (j % 3) * 11, 3 + (j / 3) * 8);
            shapes.push_str(&format!(
                "      <Shape key=\"panel-{j}\" frame={{{{ x: \"{x}cm\", y: \"{y}cm\", width: \"10cm\", height: \"7cm\" }}}} geometry=\"roundRect\" fill=\"#4472C4\" line=\"none\" spPr={{{{ effectLst: {{ glow: {{ rad: \"18pt\", srgbClr: {{ val: \"FFC000\", alpha: {{ val: \"60%\" }} }} }}, softEdge: {{ rad: \"10pt\" }} }} }}}} />\n"
            ));
        }
        slides.push_str(&format!(
            "    <Slide layout=\"title-content\" key=\"glow-{i}\"{attributes}>\n{shapes}    </Slide>\n"
        ));
    }
    let source = format!(
        "import {{ Presentation, Shape, Slide }} from \"@slideglance/components\";\nimport {{ CorporateMaster }} from \"./masters/corporate\";\nimport Words from \"./slides/words\";\n\nexport default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n    <Words />\n{slides}  </Presentation>\n);\n"
    );
    std::fs::write(deck.join("deck.tsx"), source).unwrap();
    deck
}

/// A frame's longest time the window may block on a show of slides that take long to draw:
/// the drawing threads draw them, so no frame waits for a picture.
const FRAME_BOUND: Duration = Duration::from_millis(400);

#[test]
fn a_show_of_slides_slow_to_draw_never_holds_up_a_frame() {
    let dir = scratch("show-glowing");
    let deck = glowing_deck(&dir, 2);
    let mut v = viewer_in(&dir);
    let mut w = Window::new();
    // A Retina screen, where a whole slide is four times the pixels.
    w.ctx.set_pixels_per_point(2.0);
    v.open_path(&deck);
    w.until(&mut v, "opening", |v, _| !v.opening_pending());
    assert_eq!(
        v.presentation().map(|d| d.slides.len()),
        Some(3),
        "{:?}",
        v.open_refusal()
    );
    v.set_view(View::Show);
    for slide in 0..3 {
        // Each slide is shown drawn; standing on it draws the next ahead.
        w.until(&mut v, &format!("slide {}", slide + 1), |v, painted| {
            v.showing() == Some(slide) && !painted.is_empty()
        });
        let stood = Instant::now() + Duration::from_millis(500);
        while let Some(left) = stood.checked_duration_since(Instant::now()) {
            if w.frame_within(&mut v, left).is_none() {
                break;
            }
        }
        v.advance(true);
        w.ctx.request_repaint();
    }
    let (longest, work) = (w.longest, w.longest_work);
    eprintln!("longest frame {longest:?}, most work in a frame {work:?}");
    assert!(
        work < FRAME_BOUND,
        "a frame of the show worked for {work:?}"
    );
}

/// The glowing slides, each coming in by a fade (`docs/design/playback.md` 「화면 전환」).
const FADE_IN: &str = " transition={{ fade: true, spd: \"slow\" }}";

#[test]
fn a_transition_between_slides_slow_to_draw_never_holds_up_a_frame() {
    let dir = scratch("show-glowing-fade");
    let deck = glowing_deck_with(&dir, 2, FADE_IN);
    let mut v = viewer_in(&dir);
    let mut w = Window::new();
    // A Retina screen whose textures take a whole slide at its size, as a GPU's do: each slide
    // a change shows is a layer of 2560 by 1440 pixels.
    w.ctx.set_pixels_per_point(2.0);
    w.texture_side = Some(16384);
    v.open_path(&deck);
    w.until(&mut v, "opening", |v, _| !v.opening_pending());
    assert_eq!(
        v.presentation().map(|d| d.slides.len()),
        Some(3),
        "{:?}",
        v.open_refusal()
    );
    v.set_view(View::Show);
    let mut changes = 0;
    for slide in 0..3 {
        // Each slide comes in by its fade, then is shown at rest.
        let mut faded = false;
        w.until(&mut v, &format!("slide {}", slide + 1), |v, painted| {
            faded |= matches!(v.show_position(), Some(Position::Transition { .. }));
            matches!(v.show_position(), Some(Position::Step { slide: s, .. }) if *s == slide)
                && !painted.is_empty()
        });
        if slide > 0 {
            assert!(faded, "slide {} came in without its fade", slide + 1);
            changes += 1;
        }
        let stood = Instant::now() + Duration::from_millis(500);
        while let Some(left) = stood.checked_duration_since(Instant::now()) {
            if w.frame_within(&mut v, left).is_none() {
                break;
            }
        }
        v.advance(true);
        w.ctx.request_repaint();
    }
    assert_eq!(changes, 2);
    let (longest, work) = (w.longest, w.longest_work);
    eprintln!("longest frame of the show with fades {longest:?}, most work in a frame {work:?}");
    assert!(
        work < FRAME_BOUND,
        "a frame of the show worked for {work:?}"
    );
}

/// One frame of `v` whose window reports `fullscreen`; whether it asked for the next at once.
fn frame_reporting(ctx: &Context, v: &mut Viewer, fullscreen: Option<bool>) -> bool {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    if let Some(info) = input.viewports.get_mut(&ViewportId::ROOT) {
        info.fullscreen = fullscreen;
    }
    let mut output = ctx.run_ui(input, |ui| {
        v.logic(ui.ctx());
        v.show(ui);
    });
    output.textures_delta.clear();
    output
        .viewport_output
        .get(&ViewportId::ROOT)
        .is_some_and(|o| o.repaint_delay == Duration::ZERO)
}

#[test]
fn a_window_done_taking_the_whole_screen_is_drawn_again() {
    let dir = scratch("show-fullscreen");
    let deck = deck_in(&dir, "quarterly");
    let mut v = viewer_in(&dir);
    let mut w = Window::new();
    v.open_path(&deck);
    w.until(&mut v, "opening", |v, _| !v.opening_pending());
    v.set_view(View::Show);
    // The show stands still on its first slide, the window not yet reported whole.
    let ctx = w.ctx.clone();
    let end = Instant::now() + STALL;
    while frame_reporting(&ctx, &mut v, Some(false)) {
        assert!(Instant::now() < end, "the show never stood still");
        sleep(Duration::from_millis(5));
    }
    assert!(
        frame_reporting(&ctx, &mut v, Some(true)),
        "the frame the window reports the whole screen in asks for another"
    );
}

#[test]
fn the_next_change_is_drawn_ahead_while_the_change_before_it_plays() {
    let dir = scratch("show-ahead-in-change");
    let deck = glowing_deck_with(&dir, 2, FADE_IN);
    let mut v = viewer_in(&dir);
    let mut w = Window::new();
    v.open_path(&deck);
    w.until(&mut v, "opening", |v, _| !v.opening_pending());
    v.set_view(View::Show);
    w.until(&mut v, "slide 1", |v, painted| {
        matches!(v.show_position(), Some(Position::Step { slide: 0, .. })) && !painted.is_empty()
    });
    v.advance(true);
    w.ctx.request_repaint();
    // The fade into slide 2 plays: the place showing it, and the fade into slide 3 drawn
    // ahead beside it.
    let mut ahead = false;
    w.until(&mut v, "the fade into slide 2", |v, _| {
        let playing = matches!(
            v.show_position(),
            Some(Position::Transition { slide: 1, .. })
        ) && v.show_waits() == Some(false);
        ahead |= playing && v.canvas().played().held().0 >= 2;
        !matches!(v.show_position(), Some(Position::Transition { .. }))
    });
    assert!(
        ahead,
        "the next change was not drawn ahead while the fade played"
    );
}
