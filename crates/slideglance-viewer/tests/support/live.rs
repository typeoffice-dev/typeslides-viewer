//! A followed presentation folder as the live-editing tests drive it: a window over a copy of
//! the canvas's test deck, an edit made to its files from outside, and what that one edit cost
//! the session and the canvas.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use slideglance_font::AppFonts;
use slideglance_session::SlidesSession;
use slideglance_viewer::AppCore;
use slideglance_viewer::{View, Viewer};
use typecore_canvas::CacheWork;
use typecore_session::DRAIN_INTERVAL;
use typecore_session::Session;

use super::{common, deck_in, scratch};

/// What one edit cost: slides drawn and pictures rasterised by the canvas, deck builds and
/// module transforms by the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub drawn: u64,
    pub rastered: u64,
    pub builds: u64,
    pub transforms: u64,
}

/// A window over a followed folder, its frames driven by the test.
pub struct Live {
    pub ctx: Context,
    pub viewer: Viewer,
    pub root: PathBuf,
    now: Instant,
}

/// One frame of `v`'s window at the clock `now`.
pub fn frame_at(ctx: &Context, v: &mut Viewer, now: Instant) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(0.0),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic_at(ui.ctx(), now);
        v.show(ui);
    });
    // No screen takes the pictures uploaded.
    output.textures_delta.clear();
}

/// Frames at `now` until the canvas's drawing threads drew every picture the frames ask for.
pub fn drawn_at(ctx: &Context, v: &mut Viewer, now: Instant) {
    let end = Instant::now() + Duration::from_secs(120);
    let idle = |v: &Viewer| v.canvas().cache().ahead_count() == (0, 0);
    frame_at(ctx, v, now);
    while !idle(v) || {
        frame_at(ctx, v, now);
        !idle(v)
    } {
        assert!(Instant::now() < end, "the slides were never drawn");
        sleep(Duration::from_millis(5));
        frame_at(ctx, v, now);
    }
}

/// One frame of `v`'s window at `now` carrying `events`.
pub fn frame_with(ctx: &Context, v: &mut Viewer, now: Instant, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(0.0),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic_at(ui.ctx(), now);
        v.show(ui);
    });
    output.textures_delta.clear();
}

/// Waits until the session's watch holds a change, at most ten seconds.
pub fn until_reported(v: &Viewer) {
    let start = Instant::now();
    while v.session().unwrap().watch_pending() == Some(0) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the watch reported nothing"
        );
        sleep(Duration::from_millis(10));
    }
}

/// The work the canvas's cache has done so far.
pub fn cache_work(v: &Viewer) -> CacheWork {
    v.canvas().cache().work()
}

impl Live {
    /// A window in `view` over a copy of the canvas's test deck, everything it asks for drawn.
    pub fn open(name: &str, view: View) -> Live {
        let dir = scratch(name);
        Live::over(deck_in(&dir, "deck"), view)
    }

    /// A window in `view` over the folder `root`.
    pub fn over(root: PathBuf, view: View) -> Live {
        Live::build(root, view, common::app_fonts(), |_| {})
    }

    /// A window in `view` over the folder `root` read with `fonts`, set up by `configure` before
    /// its first frame.
    pub fn build(
        root: PathBuf,
        view: View,
        fonts: Arc<AppFonts>,
        configure: impl FnOnce(&mut Viewer),
    ) -> Live {
        let session = Session::view(&root, Some(Arc::clone(&fonts))).unwrap();
        let mut viewer = Viewer::new(session);
        viewer.set_app_fonts(Some(fonts));
        configure(&mut viewer);
        viewer.set_view(view);
        let mut live = Live {
            ctx: Context::default(),
            viewer,
            root,
            now: Instant::now(),
        };
        // What the watch still reports of the copy being written is drained first, an interval
        // apart, so the edit made later is the first since the last drain.
        for _ in 0..10 {
            sleep(Duration::from_millis(25));
            live.now += DRAIN_INTERVAL;
            frame_at(&live.ctx, &mut live.viewer, live.now);
        }
        live.draw();
        live
    }

    /// Frames until everything the window asks for is drawn.
    pub fn draw(&mut self) {
        drawn_at(&self.ctx, &mut self.viewer, self.now);
    }

    /// The number of slides of the build shown.
    pub fn slides(&self) -> usize {
        self.viewer.presentation().map_or(0, |d| d.slides.len())
    }

    /// The keys of the slides of the build shown, in order.
    pub fn keys(&self) -> Vec<String> {
        self.viewer.presentation().map_or_else(Vec::new, |d| {
            d.slides.iter().map(|s| s.key.clone()).collect()
        })
    }

    /// Presses and releases the primary button at `at`, each in a frame of its own.
    pub fn click(&mut self, at: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame_with(
            &self.ctx,
            &mut self.viewer,
            self.now,
            vec![Event::PointerMoved(at)],
        );
        frame_with(&self.ctx, &mut self.viewer, self.now, vec![button(true)]);
        frame_with(&self.ctx, &mut self.viewer, self.now, vec![button(false)]);
        self.draw();
    }

    /// Makes `edit` to the folder from outside, lets the watch report it, drains it in the
    /// frame an interval later, draws what that frame asks for and returns what it all cost.
    pub fn edit(&mut self, edit: impl FnOnce(&Path)) -> Cost {
        let before = self.cost();
        edit(&self.root);
        until_reported(&self.viewer);
        // A write can reach the watch in more than one report: each is drained in the frame an
        // interval after the one before.
        for _ in 0..20 {
            self.now += DRAIN_INTERVAL;
            frame_at(&self.ctx, &mut self.viewer, self.now);
            if self.viewer.session().unwrap().watch_pending() == Some(0) {
                break;
            }
            sleep(Duration::from_millis(20));
        }
        assert_eq!(
            self.viewer.session().unwrap().watch_pending(),
            Some(0),
            "the frames drained the change"
        );
        self.draw();
        let after = self.cost();
        Cost {
            drawn: after.drawn - before.drawn,
            rastered: after.rastered - before.rastered,
            builds: after.builds - before.builds,
            transforms: after.transforms - before.transforms,
        }
    }

    /// What the window has cost so far.
    pub fn cost(&self) -> Cost {
        let work = cache_work(&self.viewer);
        let session = self.viewer.session().unwrap().work();
        Cost {
            drawn: work.drawn,
            rastered: work.rastered,
            builds: session.builds,
            transforms: session.transforms,
        }
    }
}

/// Replaces the first `from` in the file `name` of the folder `root` by `to`.
pub fn replace_in(root: &Path, name: &str, from: &str, to: &str) {
    let file = root.join(name);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(from), "{name} holds {from}");
    std::fs::write(&file, text.replacen(from, to, 1)).unwrap();
}

/// The face the canvas's test deck is set in.
pub const DECK_FACE: &str = "Slideglance Test Mtx Sample";

/// The canvas's test deck copied into `dir` as the folder `name`, set in Calibri, with the
/// `words` slide's one line (its aside) in [`DECK_FACE`] alone and the face's file taken out of the deck's
/// `fonts/` folder into `dir`: the deck's other slides need no such face. Returns the folder and
/// the face's file.
pub fn font_deck(dir: &Path, name: &str) -> (PathBuf, PathBuf) {
    let deck = deck_in(dir, name);
    let theme = deck.join("theme.ts");
    let text = std::fs::read_to_string(&theme).unwrap();
    std::fs::write(&theme, text.replace(DECK_FACE, "Calibri")).unwrap();
    let words = deck.join("slides/words.tsx");
    let text = std::fs::read_to_string(&words).unwrap();
    assert!(text.contains("<P>One line</P>"));
    let text = text
        .replace(
            "import { Notes, P, Slide, TextBox, Title }",
            "import { Notes, P, R, Slide, TextBox, Title }",
        )
        .replace(
            "<P>One line</P>",
            &format!("<P><R font={{{{ latin: \"{DECK_FACE}\" }}}}>One line</R></P>"),
        );
    std::fs::write(&words, text).unwrap();
    let file = dir.join("SlideglanceTest-MtxSample.ttf");
    std::fs::rename(deck.join("fonts/SlideglanceTest-MtxSample.ttf"), &file).unwrap();
    (deck, file)
}

/// A picture slide written into the folder `deck` after its last slide: one PNG of `size` pixels
/// a side, shaded by `seed` so that another seed is another picture.
pub fn add_picture(deck: &Path, seed: u8, size: u32) {
    std::fs::create_dir_all(deck.join("img")).unwrap();
    write_picture(deck, seed, size);
    std::fs::write(
        deck.join("slides/pic.tsx"),
        "import { Picture, Slide } from \"@slideglance/components\";\n\nexport default function Pic() {\n  return (\n    <Slide layout=\"title-content\" key=\"pic\">\n      <Picture key=\"p\" src=\"img/p.png\" geometry=\"rect\" descr=\"p\"\n               frame={{ x: \"4cm\", y: \"5cm\", width: \"8cm\", height: \"8cm\" }} />\n    </Slide>\n  );\n}\n",
    )
    .unwrap();
    replace_in(
        deck,
        "deck.tsx",
        "import Aside from \"./slides/aside\";\n",
        "import Aside from \"./slides/aside\";\nimport Pic from \"./slides/pic\";\n",
    );
    replace_in(
        deck,
        "deck.tsx",
        "    <Aside />\n",
        "    <Aside />\n    <Pic />\n",
    );
}

/// Writes the picture of [`add_picture`] again, shaded by `seed`.
pub fn write_picture(deck: &Path, seed: u8, size: u32) {
    image::RgbaImage::from_fn(size, size, |x, y| {
        image::Rgba([seed, (x * 255 / size) as u8, (y * 255 / size) as u8, 0xff])
    })
    .save(deck.join("img/p.png"))
    .unwrap();
}
