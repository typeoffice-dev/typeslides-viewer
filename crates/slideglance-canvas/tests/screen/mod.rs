//! The canvas in edit mode over the composing test deck (`tests/composing`), drawn headless at
//! one device pixel a screen point with edit mode's overlay left unpainted, so the screen holds
//! the slide's picture and what the canvas lays over it: the tests that compare what composing
//! shows with what its commit's build shows. Each test binary uses part of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Event, Id, ImeEvent, Vec2, vec2};
use egui_kittest::Harness;
use image::RgbaImage;
use slideglance_canvas::{Canvas, CanvasState, DeckFonts, SlideDrawer, slide_layout};
use slideglance_doc::{DeckModel, ENTRY, read_folder};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_session::SlidesSession;
use typecore_canvas::{EditState, Mode, SlideLayout, Words, Zoom};
use typecore_doc::Files;
use typecore_registry::part::PartChanges;
use typecore_session::Session;

/// The files of the composing test deck.
pub fn deck_files() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/composing");
    read_folder(&root).unwrap()
}

/// The app font set's folder.
pub fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    )
}

/// The app font set.
pub fn app() -> Arc<AppFonts> {
    Arc::new(AppFonts::new(DirectorySource::new(font_dir())).unwrap())
}

/// The composing test deck over the app font set, writable.
pub fn session() -> Session {
    Session::from_files(deck_files(), ENTRY, Some(app()))
}

/// What the screen's harness keeps: the session, the faces its build is drawn in, the
/// canvas's state and the slide's layout from the same build.
pub struct Screen {
    pub session: Session,
    pub fonts: DeckFonts,
    pub canvas: CanvasState,
    pub layout: Option<SlideLayout>,
    pub index: usize,
    /// The canvas's widget, given the keyboard each frame as a host gives it to the words
    /// edited, so an input method's composition stands rather than being ended.
    pub canvas_id: Option<Id>,
}

impl Screen {
    /// Takes the session's build again, as a host does when it comes back: the faces and the
    /// layout read from it, everything the canvas kept dropped, and the edit it drew ended.
    pub fn rebuilt(&mut self) {
        let built = self.session.built().unwrap();
        let deck = &DeckModel::of(built).deck;
        self.fonts = DeckFonts::new(deck, self.session.files(), self.session.fonts()).unwrap();
        self.layout = slide_layout(built, self.index);
        self.canvas.invalidate(&PartChanges::everything());
        self.canvas.edit = EditState::default();
    }
}

/// The slide `index` of `session` in edit mode at `zoom`, scrolled `pan` screen points, on a
/// screen of 1280 by 720 points at one pixel a point.
pub fn screen(session: Session, index: usize, zoom: Zoom, pan: Vec2) -> Harness<'static, Screen> {
    let built = session.built().unwrap();
    let deck = &DeckModel::of(built).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    let layout = slide_layout(built, index);
    let mut canvas = CanvasState::default();
    canvas.zoom = zoom;
    canvas.pan = pan;
    canvas.overlay_style.painted = false;
    let state = Screen {
        session,
        fonts,
        canvas,
        layout,
        index,
        canvas_id: None,
    };
    Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut Screen| {
                let deck = &DeckModel::of(s.session.built().unwrap()).deck;
                let options = s.fonts.edit_options();
                let mut canvas =
                    Canvas::new(SlideDrawer::new(deck, &options), s.index).mode(Mode::Edit);
                if let Some(layout) = &s.layout {
                    canvas = canvas.layout(layout);
                }
                if let Some(id) = s.canvas_id {
                    ui.memory_mut(|m| m.request_focus(id));
                }
                let out = canvas.show(ui, &mut s.canvas);
                assert!(out.error.is_none(), "{:?}", out.error);
                s.canvas_id = Some(out.response.id);
            },
            state,
        )
}

/// Enters `words` (their caret and selection, no composition) with the canvas holding the
/// keyboard, as a press on them does.
pub fn enter(h: &mut Harness<'static, Screen>, words: Words) {
    h.run();
    h.state_mut().canvas.edit.editing = Some(words);
    h.run();
}

/// What an input method sends while composing `text`: its preedit, drawn by the canvas over the
/// words entered.
pub fn preedit(h: &mut Harness<'static, Screen>, text: &str) {
    h.event(Event::Ime(ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: None,
    }));
    h.run();
}

/// How far a box rastered apart may stand from the same pixels of the whole picture, in levels
/// a channel. The raster engine holds device coordinates as `f32` from its target's corner, so
/// the box, drawn through a transform moved by whole pixels, rounds a coordinate on a finer
/// step wherever the move takes it below a power of two (or moves the engine's 4 px tiles
/// against it); an edge pixel's coverage can then round to the next level. Never more than
/// one.
pub const RASTER_LEVELS: u8 = 1;

/// How far the screens of a composition and of its commit may stand apart, in levels a channel:
/// [`RASTER_LEVELS`] in the pictures, widened by one where the screen draws a picture's
/// texture through sRGB and back, which turns a level apart in a dark channel into two (one
/// pixel of the growing layout item, 97 against 95 in its red, measured).
pub const SCREEN_LEVELS: u8 = RASTER_LEVELS + 1;

/// The pixels of `a` and `b` that differ by more than `by` in a channel.
pub fn differing(a: &RgbaImage, b: &RgbaImage, by: u8) -> usize {
    assert_eq!(a.dimensions(), b.dimensions());
    a.pixels()
        .zip(b.pixels())
        .filter(|(p, q)| (0..4).any(|c| p[c].abs_diff(q[c]) > by))
        .count()
}
