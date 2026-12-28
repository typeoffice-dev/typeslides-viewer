//! The widget driven headless through egui_kittest over the canvas's test deck: the state a
//! harness keeps, and the presses and points the tests share. Each test binary uses part of
//! it.
#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;

// egui's rectangle is named apart from the slide's `Rect`, which the helpers below answer.
use egui::Rect as ScreenRect;
use egui::{
    Area, Event, Id, Modal, Modifiers, Order, PointerButton, Pos2, Sense, Shape, Vec2, vec2,
};
use egui_kittest::Harness;
use typecore_canvas::PageTransform;
use typecore_canvas::{Answers, EditState};
use typecore_canvas::{Intent, Mode, Overlay};
use typecore_doc::Files;
use typecore_draw::{NodeKey, Rect};
use typecore_session::Session;
use typeslides_canvas::{Canvas, CanvasState, DeckFonts, DrawnSlide, SlideCache, SlideDrawer};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_render::RenderOptions;

use crate::common::app_fonts;
use typeslides_session::SlidesSession;

pub struct State {
    pub session: Session,
    pub fonts: DeckFonts,
    pub canvas: CanvasState,
    pub mode: Mode,
    pub index: usize,
    pub intents: Vec<Intent>,
    pub hovered: Option<NodeKey>,
    pub transform: Option<PageTransform>,
    pub overlay: Overlay,
    /// What the host paints in the canvas's place for marks, each frame.
    pub marks: Vec<Shape>,
    /// The name the canvas publishes to assistive technology, if any.
    pub label: Option<&'static str>,
    /// Whether the canvas asks for the input method while no widget holds the keyboard.
    pub keyboard_when_free: bool,
    /// Whether a modal window without a field stands over the canvas.
    pub asked: bool,
}

/// Edit mode with the elements `keys` selected.
pub fn selecting<'k>(keys: impl IntoIterator<Item = &'k NodeKey>) -> EditState {
    EditState {
        selected: keys.into_iter().cloned().collect(),
        ..EditState::default()
    }
}

/// The canvas's test deck opened from its files, writable when `writable`.
pub fn state(mode: Mode, index: usize, writable: bool) -> State {
    state_of("tests/deck", mode, index, writable)
}

/// The deck in the folder `folder` of this crate opened from its files, writable when
/// `writable`.
pub fn state_of(folder: &str, mode: Mode, index: usize, writable: bool) -> State {
    state_edited(folder, mode, index, writable, |_| {})
}

/// [`state_of`] with the deck's files changed by `edit` before they are opened.
pub fn state_edited(
    folder: &str,
    mode: Mode,
    index: usize,
    writable: bool,
    edit: impl FnOnce(&mut Files),
) -> State {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut files = typeslides_doc::read_folder(&root).unwrap();
    edit(&mut files);
    let app = app_fonts();
    let session = match writable {
        true => Session::from_files(files, ENTRY, Some(app)),
        false => Session::view_files(files, ENTRY, Some(app)),
    };
    let built = session.built().unwrap();
    let deck_model = DeckModel::of(built);
    let fonts = DeckFonts::new(&deck_model.deck, session.files(), session.fonts()).unwrap();
    State {
        session,
        fonts,
        canvas: CanvasState::default(),
        mode,
        index,
        intents: Vec::new(),
        hovered: None,
        transform: None,
        overlay: Overlay::default(),
        marks: Vec::new(),
        label: None,
        keyboard_when_free: true,
        asked: false,
    }
}

pub fn harness_of(state: State) -> Harness<'static, State> {
    harness_stepping(state, 0.25)
}

/// [`harness_of`] whose every step moves the clock by `step` seconds.
pub fn harness_stepping(state: State, step: f32) -> Harness<'static, State> {
    harness_covered(state, step, None)
}

/// [`harness_stepping`] with a pop-up layer over `cover` of the screen, as a menu or a dialog
/// over the canvas.
pub fn harness_covered(
    state: State,
    step: f32,
    cover: Option<ScreenRect>,
) -> Harness<'static, State> {
    harness_built(state, step, cover, 1.0)
}

/// [`harness_of`] on a display of `pixels_per_point` physical pixels a point.
pub fn harness_dense(state: State, pixels_per_point: f32) -> Harness<'static, State> {
    harness_built(state, 0.25, None, pixels_per_point)
}

fn harness_built(
    state: State,
    step: f32,
    cover: Option<ScreenRect>,
    pixels_per_point: f32,
) -> Harness<'static, State> {
    Harness::builder()
        .with_step_dt(step)
        .with_size(vec2(1280.0, 720.0))
        .with_pixels_per_point(pixels_per_point)
        .build_ui_state(
            move |ui, s: &mut State| {
                let deck = &DeckModel::of(s.session.built().unwrap()).deck;
                // A mode that edits words draws through the chain's memo, as an editing host does.
                let options = match s.mode.edits() {
                    true => s.fonts.edit_options(),
                    false => s.fonts.options(),
                };
                let mut canvas = Canvas::new(SlideDrawer::new(deck, &options), s.index)
                    .mode(s.mode)
                    .keyboard_when_free(s.keyboard_when_free);
                if let Some(label) = s.label {
                    canvas = canvas.label(label);
                }
                let out = canvas.show(ui, &mut s.canvas);
                assert!(out.error.is_none(), "{:?}", out.error);
                s.intents.extend(out.intents);
                s.hovered = out.hovered;
                s.transform = out.transform;
                s.overlay = out.overlay;
                if let Some(slot) = &out.marks
                    && !s.marks.is_empty()
                {
                    slot.paint(s.marks.clone());
                }
                if s.asked {
                    Modal::new(Id::unique("question")).show(ui.ctx(), |ui| ui.label("?"));
                }
                if let Some(cover) = cover {
                    Area::new(Id::unique("cover"))
                        .order(Order::Foreground)
                        .fixed_pos(cover.min)
                        .show(ui.ctx(), |ui| {
                            ui.allocate_exact_size(cover.size(), Sense::click());
                        });
                }
            },
            state,
        )
}

pub fn harness_at(mode: Mode, index: usize) -> Harness<'static, State> {
    harness_of(state(mode, index, false))
}

pub fn harness(mode: Mode) -> Harness<'static, State> {
    harness_at(mode, 0)
}

/// The elements of the slide shown drawn on the slide itself, with their boxes, smallest
/// first, from a drawing of their own.
pub fn elements(s: &State) -> Vec<(NodeKey, Rect)> {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let drawn = SlideCache::default()
        .drawn(deck, s.index, &s.fonts.options())
        .unwrap();
    let mut out: Vec<_> = drawn
        .boxes
        .iter()
        .filter(|b| b.key == b.top)
        .filter_map(|b| Some((b.key.clone(), b.rect?)))
        .collect();
    out.sort_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)));
    out
}

/// The smallest element of the slide, with its box.
pub fn smallest(s: &State) -> (NodeKey, Rect) {
    elements(s).remove(0)
}

/// The slide drawn for edit mode.
pub fn edit_drawing(s: &State) -> Arc<DrawnSlide> {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    SlideCache::default()
        .drawn(deck, s.index, &options)
        .unwrap()
}

/// The box the element `key`'s frame covers on the slide.
pub fn frame_of(s: &State, key: &NodeKey) -> Rect {
    let drawn = edit_drawing(s);
    Rect::covering(drawn.element(key).unwrap().corners()).unwrap()
}

/// A screen point inside the element `key`'s frame that lies on none of its drawn characters,
/// where a press takes the element as a shape: from the frame's bottom right inward, away from
/// where its words start.
pub fn off_words(s: &State, key: &NodeKey) -> Pos2 {
    let drawn = edit_drawing(s);
    let rect = frame_of(s, key);
    let t = s.transform.unwrap();
    for j in (1..10).rev() {
        for i in (1..10).rev() {
            let x = rect.x + rect.width * f64::from(i) / 10.0;
            let y = rect.y + rect.height * f64::from(j) / 10.0;
            if drawn
                .target(x, y, f64::from(t.scale))
                .is_some_and(|hit| &hit.key == key && !hit.glyph)
            {
                return t.to_screen(x, y);
            }
        }
    }
    panic!("no point of {key:?} off its words")
}

pub fn slide_size(s: &State) -> (f64, f64) {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    SlideCache::default()
        .drawn(deck, s.index, &s.fonts.options())
        .unwrap()
        .size()
}

/// A press and release at `at` with `modifiers` held.
pub fn click(h: &mut Harness<'static, State>, at: Pos2, modifiers: Modifiers) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event_modifiers(
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            },
            modifiers,
        );
        h.run();
    }
}

/// A drag of the primary button from `from` by `by`; the intents it hands back.
pub fn dragged(h: &mut Harness<'static, State>, from: Pos2, by: Vec2) -> Vec<Intent> {
    dragged_with(h, from, by, Modifiers::NONE)
}

/// [`dragged`], released with `modifiers` held.
pub fn dragged_with(
    h: &mut Harness<'static, State>,
    from: Pos2,
    by: Vec2,
    modifiers: Modifiers,
) -> Vec<Intent> {
    h.state_mut().intents.clear();
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(from + by);
    h.run();
    h.event_modifiers(
        Event::PointerButton {
            pos: from + by,
            button: PointerButton::Primary,
            pressed: false,
            modifiers,
        },
        modifiers,
    );
    h.run();
    h.state().intents.clone()
}

/// Delivers `events` to the widget as the events of one frame, as a loaded machine hands them
/// over (the harness's own `event` runs a frame for each); runs that one frame only.
pub fn frame(h: &mut Harness<'static, State>, events: impl IntoIterator<Item = Event>) {
    h.input_mut().events.extend(events);
    h.step();
}
