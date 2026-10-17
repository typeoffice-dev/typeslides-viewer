//! The widget driven headless through egui_kittest: view mode reports the element under the
//! pointer and hands back nothing; edit mode selects (presses, ⇧ presses, a rectangle, Tab,
//! ⌘A), moves elements by a drag drawn as the moved pieces of the slide's picture, enters
//! and leaves an element's words, and takes an element off the slide; both zoom by ⌘+, ⌘−
//! and ⌘0. No slide is drawn again during a drag or a selection, and a zoom step rasterises
//! the kept drawing once more without drawing it.

use std::path::Path;
use std::slice;
use std::sync::Arc;

use egui::{Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use slideglance_canvas::{
    Canvas, CanvasState, DeckFonts, Intent, Mode, Overlay, SlideCache, SlideTransform, Zoom,
};
use slideglance_doc::ENTRY;
use slideglance_draw::{NodeKey, Rect};
use slideglance_font::{AppFonts, MemorySource};
use slideglance_session::Session;

struct State {
    session: Session,
    fonts: DeckFonts,
    canvas: CanvasState,
    mode: Mode,
    index: usize,
    intents: Vec<Intent>,
    hovered: Option<NodeKey>,
    transform: Option<SlideTransform>,
    overlay: Overlay,
}

fn state(mode: Mode, index: usize) -> State {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let app = Arc::new(AppFonts::new(MemorySource::new()).unwrap());
    let session = Session::view_files(files, ENTRY, Some(app));
    let built = session.built().unwrap();
    let fonts = DeckFonts::new(&built.deck, session.files(), session.fonts()).unwrap();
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
    }
}

fn harness_at(mode: Mode, index: usize) -> Harness<'static, State> {
    Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, s: &mut State| {
                let deck = &s.session.built().unwrap().deck;
                let options = s.fonts.options();
                let out = Canvas::new(deck, s.index, &options)
                    .mode(s.mode)
                    .show(ui, &mut s.canvas);
                assert!(out.error.is_none(), "{:?}", out.error);
                s.intents.extend(out.intents);
                s.hovered = out.hovered;
                s.transform = out.transform;
                s.overlay = out.overlay;
            },
            state(mode, index),
        )
}

fn harness(mode: Mode) -> Harness<'static, State> {
    harness_at(mode, 0)
}

/// The elements of the slide shown drawn on the slide itself, with their boxes, smallest
/// first, from a drawing of their own.
fn elements(s: &State) -> Vec<(NodeKey, Rect)> {
    let deck = &s.session.built().unwrap().deck;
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
fn smallest(s: &State) -> (NodeKey, Rect) {
    elements(s).remove(0)
}

fn centre(t: &SlideTransform, r: Rect) -> Pos2 {
    t.to_screen(r.x + r.width / 2.0, r.y + r.height / 2.0)
}

fn slide_size(s: &State) -> (f64, f64) {
    let deck = &s.session.built().unwrap().deck;
    SlideCache::default()
        .drawn(deck, s.index, &s.fonts.options())
        .unwrap()
        .size()
}

/// A press and release at `at` with `modifiers` held.
fn click(h: &mut Harness<'static, State>, at: Pos2, modifiers: Modifiers) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event_modifiers(
            egui::Event::PointerButton {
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

#[test]
fn view_mode_reports_the_element_under_the_pointer_and_asks_for_nothing() {
    let mut h = harness(Mode::View);
    h.run();
    let (key, rect) = smallest(h.state());
    let t = h.state().transform.unwrap();
    let at = centre(&t, rect);
    h.hover_at(at);
    h.run();
    assert_eq!(h.state().hovered.as_ref(), Some(&key));
    h.drag_at(at);
    h.run();
    h.drop_at(at + vec2(30.0, 0.0));
    h.run();
    assert!(h.state().intents.is_empty(), "{:?}", h.state().intents);
    assert_eq!(h.state().overlay, Overlay::default());
}

#[test]
fn a_drag_in_edit_mode_moves_the_elements_picture_without_drawing_the_slide_again() {
    let mut h = harness(Mode::Edit);
    h.run();
    let (key, rect) = smallest(h.state());
    let size = slide_size(h.state());
    let t = h.state().transform.unwrap();
    let held = h.state().canvas.cache().work();
    let from = centre(&t, rect);
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    for step in 1..=4 {
        let shift = vec2(10.0 * step as f32, 5.0 * step as f32);
        h.hover_at(from + shift);
        h.run();
        let now = h.state().canvas.cache().work();
        assert_eq!(
            now, held,
            "step {step}: the drag draws and rasterises nothing"
        );
        // The element's pixels of the kept picture, drawn where the drag would leave it.
        let ghosts = &h.state().overlay.ghosts;
        assert_eq!(ghosts.len(), 1, "step {step}");
        let g = ghosts[0];
        let expected_uv = [
            rect.x / size.0,
            rect.y / size.1,
            rect.right() / size.0,
            rect.bottom() / size.1,
        ];
        let uv = [g.uv.min.x, g.uv.min.y, g.uv.max.x, g.uv.max.y];
        for (a, b) in uv.iter().zip(expected_uv) {
            assert!((f64::from(*a) - b).abs() < 1e-4, "{uv:?} {expected_uv:?}");
        }
        let at = t.rect_to_screen(rect).translate(shift);
        assert!(
            (g.rect.min - at.min).length() < 1e-2 && (g.rect.max - at.max).length() < 1e-2,
            "{:?} {at:?}",
            g.rect
        );
    }
    let to = from + vec2(40.0, 20.0);
    h.drop_at(to);
    h.run();
    assert!(h.state().overlay.ghosts.is_empty(), "the drag is over");
    let intents = &h.state().intents;
    assert_eq!(intents.len(), 2, "{intents:?}");
    assert_eq!(intents[0], Intent::Select(vec![key.clone()]));
    match &intents[1] {
        Intent::Move { keys, dx, dy } => {
            assert_eq!(keys, slice::from_ref(&key));
            let scale = f64::from(t.scale);
            assert!((dx - 40.0 / scale).abs() < 1e-3, "{dx}");
            assert!((dy - 20.0 / scale).abs() < 1e-3, "{dy}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(h.state().canvas.edit.selected, [key]);
}

#[test]
fn a_shift_press_adds_an_element_and_a_drag_moves_both_pictures() {
    let mut h = harness(Mode::Edit);
    h.run();
    let found = elements(h.state());
    let (a, b) = (&found[0], &found[1]);
    let t = h.state().transform.unwrap();
    let held = h.state().canvas.cache().work();
    click(&mut h, centre(&t, a.1), Modifiers::NONE);
    click(&mut h, centre(&t, b.1), Modifiers::SHIFT);
    assert_eq!(
        h.state().canvas.edit.selected,
        [a.0.clone(), b.0.clone()],
        "{:?}",
        h.state().intents
    );
    assert_eq!(h.state().overlay.outlines.len(), 2);
    assert!(h.state().overlay.handles.is_empty(), "two selected");
    let from = centre(&t, a.1);
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(from + vec2(12.0, 0.0));
    h.run();
    assert_eq!(h.state().overlay.ghosts.len(), 2);
    h.drop_at(from + vec2(12.0, 0.0));
    h.run();
    assert_eq!(h.state().canvas.cache().work(), held);
    match h.state().intents.last() {
        Some(Intent::Move { keys, .. }) => assert_eq!(keys, &[a.0.clone(), b.0.clone()]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rectangle_drawn_around_an_element_selects_it() {
    let mut h = harness(Mode::Edit);
    h.run();
    let (key, rect) = smallest(h.state());
    let t = h.state().transform.unwrap();
    let from = t.to_screen(rect.x - 4.0, rect.y - 4.0);
    let to = t.to_screen(rect.right() + 4.0, rect.bottom() + 4.0);
    // The corner pressed must lie on nothing for the press to start a rectangle.
    let start = h.state().canvas.cache().work();
    h.hover_at(from);
    h.run();
    assert_eq!(h.state().hovered, None, "the corner lies on nothing");
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    assert!(h.state().overlay.marquee.is_some());
    h.drop_at(to);
    h.run();
    assert_eq!(h.state().canvas.edit.selected, [key]);
    assert_eq!(h.state().canvas.cache().work(), start);
}

#[test]
fn keys_select_by_tab_and_command_a_and_enter_and_leave_words() {
    let mut h = harness(Mode::Edit);
    h.run();
    let found = elements(h.state());
    let t = h.state().transform.unwrap();
    // A press on nothing gives the canvas the keyboard.
    let size = slide_size(h.state());
    click(
        &mut h,
        t.to_screen(size.0 - 2.0, size.1 - 2.0),
        Modifiers::NONE,
    );
    h.key_press(Key::Tab);
    h.run();
    assert_eq!(h.state().canvas.edit.selected.len(), 1, "Tab took one");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    assert_eq!(h.state().canvas.edit.selected.len(), found.len(), "⌘A");
    h.key_press(Key::Escape);
    h.run();
    assert!(h.state().canvas.edit.selected.is_empty());

    // The note's words: selected by a press, entered by Enter, left by Escape.
    let note = found
        .iter()
        .find(|(k, _)| {
            let deck = &h.state().session.built().unwrap().deck;
            let drawn = SlideCache::default()
                .drawn(deck, 0, &h.state().fonts.options())
                .unwrap();
            drawn.holds_text(k)
        })
        .cloned()
        .unwrap();
    click(&mut h, centre(&t, note.1), Modifiers::NONE);
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().canvas.edit.editing.as_ref(), Some(&note.0));
    assert!(h.state().overlay.editing.is_some());
    assert!(h.state().overlay.handles.is_empty(), "no handles in words");
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.state().canvas.edit.editing, None);
    assert_eq!(h.state().canvas.edit.selected, slice::from_ref(&note.0));
    let intents = &h.state().intents;
    assert!(intents.contains(&Intent::Text(Some(note.0.clone()))));
    assert_eq!(intents.last(), Some(&Intent::Text(None)));
}

#[test]
fn an_element_off_the_slide_is_outlined_selected_and_dragged_by_its_frame() {
    let mut h = harness_at(Mode::Edit, 2);
    h.state_mut().canvas.zoom = Zoom::Scale(0.5);
    h.run();
    let t = h.state().transform.unwrap();
    let away = elements(h.state())
        .into_iter()
        .find(|(_, r)| r.right() < 0.0)
        .expect("an element left of the slide");
    assert_eq!(h.state().overlay.off_slide, [t.rect_to_screen(away.1)]);
    let at = centre(&t, away.1);
    assert!(at.x > 0.0, "inside the canvas at half size");
    click(&mut h, at, Modifiers::NONE);
    assert_eq!(h.state().canvas.edit.selected, slice::from_ref(&away.0));
    h.drag_at(at);
    h.run();
    h.hover_at(at + vec2(10.0, 0.0));
    h.run();
    assert_eq!(h.state().overlay.outlines.len(), 1);
    assert!(
        h.state().overlay.ghosts.is_empty(),
        "the picture holds no pixel of it"
    );
    h.drop_at(at + vec2(10.0, 0.0));
    h.run();
    assert!(matches!(
        h.state().intents.last(),
        Some(Intent::Move { keys, .. }) if keys == slice::from_ref(&away.0)
    ));
}

#[test]
fn command_plus_minus_and_zero_step_the_zoom_and_rasterise_the_kept_drawing() {
    let mut h = harness(Mode::View);
    h.run();
    let fitted = h.state().transform.unwrap().scale;
    let start = h.state().canvas.cache().work();
    h.key_press_modifiers(Modifiers::COMMAND, Key::Plus);
    h.run();
    let first = Zoom::step(fitted, true);
    assert_eq!(h.state().canvas.zoom, first);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Equals);
    h.run();
    let Zoom::Scale(s) = first else {
        panic!("{first:?}")
    };
    assert_eq!(h.state().canvas.zoom, Zoom::step(s, true));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Minus);
    h.run();
    assert_eq!(h.state().canvas.zoom, first);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num0);
    h.run();
    assert_eq!(h.state().canvas.zoom, Zoom::Fit);
    assert_eq!(
        h.ctx.zoom_factor(),
        1.0,
        "the canvas takes the keys; the GUI is not zoomed"
    );
    let work = h.state().canvas.cache().work();
    assert_eq!(work.drawn, start.drawn, "the drawing is kept");
    assert_eq!(work.rastered - start.rastered, 2, "one picture a new scale");
}
