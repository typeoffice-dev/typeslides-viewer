//! The widget driven headless through egui_kittest: view mode reports the element under the
//! pointer and hands back nothing; edit mode selects and moves an element by a drag, drawing
//! the same picture and hit testing the same boxes, with no slide drawn again during the drag.

use std::path::Path;
use std::sync::Arc;

use egui::{Pos2, vec2};
use egui_kittest::Harness;
use slideglance_canvas::{
    Canvas, CanvasState, DeckFonts, Intent, Mode, SlideCache, SlideTransform,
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
    intents: Vec<Intent>,
    hovered: Option<NodeKey>,
    transform: Option<SlideTransform>,
}

fn state(mode: Mode) -> State {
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
        intents: Vec::new(),
        hovered: None,
        transform: None,
    }
}

fn harness(mode: Mode) -> Harness<'static, State> {
    Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, s: &mut State| {
                let deck = &s.session.built().unwrap().deck;
                let options = s.fonts.options();
                let out = Canvas::new(deck, 0, &options)
                    .mode(s.mode)
                    .show(ui, &mut s.canvas);
                assert!(out.error.is_none(), "{:?}", out.error);
                s.intents.extend(out.intents);
                s.hovered = out.hovered;
                s.transform = out.transform;
            },
            state(mode),
        )
}

/// The smallest element of the slide, with its box, from a drawing of its own.
fn smallest(s: &State) -> (NodeKey, Rect) {
    let deck = &s.session.built().unwrap().deck;
    let drawn = SlideCache::default()
        .drawn(deck, 0, &s.fonts.options())
        .unwrap();
    drawn
        .boxes
        .iter()
        .filter_map(|b| Some((b.key.clone(), b.rect?)))
        .min_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)))
        .unwrap()
}

fn centre(t: &SlideTransform, r: Rect) -> Pos2 {
    t.to_screen(r.x + r.width / 2.0, r.y + r.height / 2.0)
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
}

#[test]
fn a_drag_in_edit_mode_selects_and_moves_without_drawing_the_slide_again() {
    let mut h = harness(Mode::Edit);
    h.run();
    let (key, rect) = smallest(h.state());
    let t = h.state().transform.unwrap();
    let held = h.state().canvas.cache().work();
    let from = centre(&t, rect);
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    for step in 1..=4 {
        h.hover_at(from + vec2(10.0 * step as f32, 5.0 * step as f32));
        h.run();
        let now = h.state().canvas.cache().work();
        assert_eq!(
            now, held,
            "step {step}: the drag draws and rasterises nothing"
        );
    }
    let to = from + vec2(40.0, 20.0);
    h.drop_at(to);
    h.run();
    let intents = &h.state().intents;
    assert_eq!(intents.len(), 2, "{intents:?}");
    assert_eq!(intents[0], Intent::Select(Some(key.clone())));
    match &intents[1] {
        Intent::Move { key: moved, dx, dy } => {
            assert_eq!(moved, &key);
            let scale = f64::from(t.scale);
            assert!((dx - 40.0 / scale).abs() < 1e-3, "{dx}");
            assert!((dy - 20.0 / scale).abs() < 1e-3, "{dy}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(h.state().canvas.edit.selected, Some(key));
}
