//! The widget driven headless through egui_kittest: view mode reports the element under the
//! pointer and hands back nothing; edit mode selects (presses, ⇧ presses, a rectangle, Tab,
//! ⌘A), moves elements by a drag drawn as the moved pieces of the slide's picture, enters
//! and leaves an element's words, and takes an element off the slide; an accessibility press
//! gives the edit area the keyboard and selects nothing; both zoom by ⌘+, ⌘−
//! and ⌘0. No slide is drawn again during a drag or a selection, and a zoom step rasterises
//! the kept drawing once more without drawing it.

use std::slice;

use crate::harness;
use typeslides_doc::DeckModel;

use egui::Rect as ScreenRect;
use egui::{Key, Modifiers, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use harness::{
    State, click, elements, frame, frame_of, harness, harness_at, harness_of, off_words,
    slide_size, smallest,
};
use typecore_canvas::Answers;
use typecore_canvas::{EditState, Editing, Guide, Intent, Mode, Overlay};
use typecore_canvas::{PageTransform, Zoom};
use typecore_draw::Rect;
use typeslides_canvas::{Canvas, SlideCache, SlideDrawer};

fn centre(t: &PageTransform, r: Rect) -> Pos2 {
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
    let from = off_words(h.state(), &key);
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
        let shown = egui::Rect::from_points(&g.corners);
        assert!(
            (shown.min - at.min).length() < 1e-2 && (shown.max - at.max).length() < 1e-2,
            "{shown:?} {at:?}"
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

/// The first press on the page reads how near a drawing guide is by the scale the page is drawn at:
/// away from the guide it begins a rectangle, on it the guide's drag.
#[test]
fn the_first_press_away_from_a_guide_leaves_it_where_it_is() {
    for (away, moves) in [(40.0, false), (2.0, true)] {
        let mut state = harness::state(Mode::Edit, 0, false);
        state.canvas.edit.guides = vec![Guide {
            horizontal: false,
            at: 6.0,
        }];
        let mut h = harness_of(state);
        h.run();
        let t = h.state().transform.unwrap();
        let size = slide_size(h.state());
        let from = t.to_screen(6.0, size.1 - 6.0) + vec2(away, 0.0);
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        h.drop_at(from + vec2(30.0, -3.0));
        h.run();
        let moved = |i: &Intent| matches!(i, Intent::MoveGuide { index: 0, .. });
        let intents = &h.state().intents;
        assert_eq!(intents.iter().any(moved), moves, "{away}: {intents:?}");
    }
}

/// Two clicks made while one frame was drawn are its events together: each selects what it
/// landed on, and nothing moves.
#[test]
fn two_clicks_of_one_frame_select_one_element_after_the_other_and_move_none() {
    let mut h = harness(Mode::Edit);
    h.run();
    let found = elements(h.state());
    let (a, b) = (&found[0].0, &found[1].0);
    let (on_a, on_b) = (off_words(h.state(), a), off_words(h.state(), b));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let click = |at| {
        [
            egui::Event::PointerMoved(at),
            button(at, true),
            button(at, false),
        ]
    };
    frame(&mut h, click(on_a).into_iter().chain(click(on_b)));
    h.run();
    let intents = &h.state().intents;
    assert_eq!(
        *intents,
        [
            Intent::Select(vec![a.clone()]),
            Intent::Select(vec![b.clone()]),
        ]
    );
    assert_eq!(h.state().canvas.edit.selected, slice::from_ref(b));
}

#[test]
fn a_shift_press_adds_an_element_and_a_drag_moves_both_pictures() {
    let mut h = harness(Mode::Edit);
    h.run();
    let found = elements(h.state());
    let (a, b) = (&found[0], &found[1]);
    let held = h.state().canvas.cache().work();
    let (on_a, on_b) = (off_words(h.state(), &a.0), off_words(h.state(), &b.0));
    click(&mut h, on_a, Modifiers::NONE);
    click(&mut h, on_b, Modifiers::SHIFT);
    assert_eq!(
        h.state().canvas.edit.selected,
        [a.0.clone(), b.0.clone()],
        "{:?}",
        h.state().intents
    );
    assert_eq!(h.state().overlay.outlines.len(), 2);
    assert!(h.state().overlay.handles.is_empty(), "two selected");
    let from = on_a;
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
    let (key, drawn) = smallest(h.state());
    let rect = frame_of(h.state(), &key);
    let t = h.state().transform.unwrap();
    let from = t.to_screen(rect.x - 4.0, rect.y - 4.0);
    let to = t.to_screen(rect.right() + 4.0, rect.bottom() + 4.0);
    // The corner pressed must lie on nothing for the press to start a rectangle.
    let start = h.state().canvas.cache().work();
    // Around the words the text box draws but not its whole frame: PowerPoint's rectangle
    // takes whole shapes, so nothing.
    assert!(
        drawn.right() + 1.0 < rect.right(),
        "the words end short of the frame"
    );
    let words = t.to_screen(drawn.right() + 1.0, drawn.bottom() + 1.0);
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.drop_at(words);
    h.run();
    assert!(
        h.state().canvas.edit.selected.is_empty(),
        "the frame is not inside"
    );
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
fn an_accessibility_press_on_the_edit_area_gives_it_the_keyboard_and_selects_nothing() {
    let mut s = harness::state(Mode::Edit, 0, false);
    s.label = Some("Slide 1, edit area");
    let mut h = harness::harness_of(s);
    h.run();
    // VoiceOver's press names no point: the slide takes the keyboard, as a press on nothing
    // does, and nothing is selected or entered.
    h.get_by_label("Slide 1, edit area").click_accesskit();
    h.run();
    assert_eq!(h.state().intents, []);
    assert!(h.state().canvas.edit.selected.is_empty());
    assert!(h.state().canvas.edit.editing.is_none());
    h.key_press(Key::Tab);
    h.run();
    assert_eq!(
        h.state().canvas.edit.selected.len(),
        1,
        "the keys reach the slide: Tab took one"
    );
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

    // The note's words: selected by a press off them, entered by Enter, left by Escape.
    let note = found
        .iter()
        .find(|(k, _)| {
            let deck = &DeckModel::of(h.state().session.built().unwrap()).deck;
            let drawn = SlideCache::default()
                .drawn(deck, 0, &h.state().fonts.options())
                .unwrap();
            drawn.holds_text(k)
        })
        .cloned()
        .unwrap();
    let on_note = off_words(h.state(), &note.0);
    click(&mut h, on_note, Modifiers::NONE);
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(
        h.state().canvas.edit.editing.as_ref().map(|w| &w.key),
        Some(&note.0)
    );
    assert!(h.state().overlay.editing.is_some());
    assert!(h.state().overlay.handles.is_empty(), "no handles in words");
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.state().canvas.edit.editing, None);
    assert_eq!(h.state().canvas.edit.selected, slice::from_ref(&note.0));
    let intents = &h.state().intents;
    assert!(intents.contains(&Intent::Text(Some(Editing {
        key: note.0.clone(),
        cell: None
    }))));
    assert_eq!(intents.last(), Some(&Intent::Text(None)));
}

/// How a mode starts and whether it is on.
type ModeCase = (fn(&mut EditState), fn(&EditState) -> bool);

/// A draw armed, a place asked for and crop mode start by a press outside the canvas, which
/// leaves the keyboard elsewhere: the canvas takes it, so Escape ends each.
#[test]
fn a_mode_started_outside_the_canvas_hears_escape() {
    let modes: [ModeCase; 3] = [
        (EditState::start_draw, |e| e.armed),
        (EditState::start_pick, EditState::picks),
        (EditState::start_crop, EditState::crops),
    ];
    for (n, (start, on)) in modes.into_iter().enumerate() {
        let mut h = harness(Mode::Edit);
        h.run();
        let (key, _) = smallest(h.state());
        let edit = &mut h.state_mut().canvas.edit;
        edit.selected = vec![key];
        start(edit);
        assert!(h.ctx.memory(|m| m.focused().is_none()));
        h.run();
        assert!(on(&h.state().canvas.edit), "mode {n}");
        h.key_press(Key::Escape);
        h.run();
        assert!(!on(&h.state().canvas.edit), "mode {n} stands after Escape");
    }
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

#[test]
fn a_drag_moves_by_the_distance_from_where_the_press_landed_though_the_pointer_moved_in_its_frame()
{
    let mut h = harness(Mode::Edit);
    h.run();
    let (key, _) = smallest(h.state());
    let t = h.state().transform.unwrap();
    let from = off_words(h.state(), &key);
    let to = from + vec2(40.0, 20.0);
    h.hover_at(from);
    h.run();
    frame(
        &mut h,
        [
            egui::Event::PointerButton {
                pos: from,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            egui::Event::PointerMoved(to),
        ],
    );
    h.drop_at(to);
    h.run();
    let scale = f64::from(t.scale);
    match h.state().intents.last() {
        Some(Intent::Move { keys, dx, dy }) => {
            assert_eq!(keys, slice::from_ref(&key));
            assert!((dx - 40.0 / scale).abs() < 1e-3, "{dx}");
            assert!((dy - 20.0 / scale).abs() < 1e-3, "{dy}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_arrow_moves_one_screen_point_and_option_turns_the_element_a_step() {
    let mut h = harness(Mode::Edit);
    h.run();
    let (key, _) = smallest(h.state());
    let t = h.state().transform.unwrap();
    let at = off_words(h.state(), &key);
    click(&mut h, at, Modifiers::NONE);
    h.key_press(Key::ArrowRight);
    h.run();
    let scale = f64::from(t.scale);
    match h.state().intents.last() {
        Some(Intent::Move { keys, dx, dy }) => {
            assert_eq!(keys, slice::from_ref(&key));
            assert!((dx * scale - 1.0).abs() < 1e-9, "{dx} at {scale}");
            assert_eq!(*dy, 0.0);
        }
        other => panic!("{other:?}"),
    }
    h.key_press_modifiers(Modifiers::ALT, Key::ArrowRight);
    h.run();
    assert!(
        matches!(h.state().intents.last(), Some(Intent::Turn { keys, by }) if keys == slice::from_ref(&key) && *by == 15.0),
        "{:?}",
        h.state().intents.last()
    );
    h.key_press_modifiers(Modifiers::ALT, Key::ArrowLeft);
    h.run();
    assert!(
        matches!(h.state().intents.last(), Some(Intent::Turn { by, .. }) if *by == -15.0),
        "{:?}",
        h.state().intents.last()
    );
}

#[test]
fn shift_and_an_arrow_size_the_element_a_tenth_about_its_centre() {
    let mut h = harness(Mode::Edit);
    h.run();
    let (key, _) = smallest(h.state());
    let at = off_words(h.state(), &key);
    click(&mut h, at, Modifiers::NONE);
    let step = typecore_canvas::SCALE_STEP;
    for (arrow, x, y) in [
        (Key::ArrowRight, step, 1.0),
        (Key::ArrowLeft, 1.0 / step, 1.0),
        (Key::ArrowUp, 1.0, step),
        (Key::ArrowDown, 1.0, 1.0 / step),
    ] {
        h.key_press_modifiers(Modifiers::SHIFT, arrow);
        h.run();
        assert_eq!(
            h.state().intents.last(),
            Some(&Intent::Scale {
                keys: vec![key.clone()],
                x,
                y
            }),
            "{arrow:?}"
        );
    }
    // With ⌘ as well the chord is another command's: no step of size.
    let before = h.state().intents.len();
    h.key_press_modifiers(Modifiers::SHIFT.plus(Modifiers::COMMAND), Key::ArrowUp);
    h.run();
    assert!(
        !h.state().intents[before..]
            .iter()
            .any(|i| matches!(i, Intent::Scale { .. })),
        "{:?}",
        &h.state().intents[before..]
    );
}

#[test]
fn a_drag_with_option_or_control_held_copies_and_with_neither_moves() {
    for (modifiers, copies) in [
        (Modifiers::ALT, true),
        (Modifiers::CTRL, true),
        (Modifiers::NONE, false),
    ] {
        let mut h = harness(Mode::Edit);
        h.run();
        let (key, _) = smallest(h.state());
        let from = off_words(h.state(), &key);
        let to = from + vec2(40.0, 20.0);
        click(&mut h, from, Modifiers::NONE);
        h.hover_at(from);
        h.run();
        // The modifiers are held through the press, the move and the release.
        for event in [
            egui::Event::PointerButton {
                pos: from,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            },
            egui::Event::PointerMoved(to),
            egui::Event::PointerButton {
                pos: to,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers,
            },
        ] {
            h.event_modifiers(event, modifiers);
            h.run();
        }
        h.run();
        match h.state().intents.last() {
            Some(Intent::Copy { keys, .. }) if copies => assert_eq!(keys, slice::from_ref(&key)),
            Some(Intent::Move { keys, .. }) if !copies => {
                assert_eq!(keys, slice::from_ref(&key));
            }
            other => panic!("{modifiers:?}: {other:?}"),
        }
    }
}

/// A slide edit mode cannot draw is still placed, by the size the cache or the deck knows for
/// it, so its host stands the failure card there: a slide the deck does not have is placed at
/// the centre with no size.
#[test]
fn a_slide_that_cannot_be_drawn_is_placed_where_it_would_stand() {
    let state = harness::state(Mode::Edit, 99, false);
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui, s: &mut (State, Option<ScreenRect>, bool)| {
                let deck = &DeckModel::of(s.0.session.built().unwrap()).deck;
                let options = s.0.fonts.edit_options();
                let out = Canvas::new(SlideDrawer::new(deck, &options), s.0.index)
                    .mode(Mode::Edit)
                    .show(ui, &mut s.0.canvas);
                s.1 = out.page;
                s.2 = out.error.is_some();
            },
            (state, None, false),
        );
    h.run();
    assert!(h.state().2, "the slide is not drawn");
    let page = h.state().1.expect("the slide is placed");
    assert_eq!(page.center(), pos2(640.0, 360.0), "{page:?}");
}
