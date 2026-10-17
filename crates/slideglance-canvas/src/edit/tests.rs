use egui::{Event, Key, Modifiers};
use slideglance_draw::{NodeKey, Rect};
use slideglance_render::boxes::ElementBox;

use super::*;

fn key(k: &str) -> NodeKey {
    NodeKey::new(k).unwrap()
}

fn element(k: &str, top: &str, r: Rect) -> ElementBox {
    ElementBox {
        key: key(k),
        top: key(top),
        rect: Some(r),
    }
}

/// The element `t` at (0, 0, 100, 40), the element `p` at (200, 0, 50, 50), the group `g` at
/// (0, 100, 100, 100) with its child `g.1` at (10, 110, 20, 20), and `e`, which draws nothing.
fn boxes() -> Vec<ElementBox> {
    vec![
        element("t", "t", Rect::new(0.0, 0.0, 100.0, 40.0)),
        element("p", "p", Rect::new(200.0, 0.0, 50.0, 50.0)),
        element("g", "g", Rect::new(0.0, 100.0, 100.0, 100.0)),
        element("g.1", "g", Rect::new(10.0, 110.0, 20.0, 20.0)),
        ElementBox {
            key: key("e"),
            top: key("e"),
            rect: None,
        },
    ]
}

fn pressed(k: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn no_text(_: &NodeKey) -> bool {
    false
}

fn keys(ks: &[&str]) -> Vec<NodeKey> {
    ks.iter().map(|k| key(k)).collect()
}

#[test]
fn a_press_selects_the_element_under_it_and_a_press_on_nothing_clears_it() {
    let boxes = boxes();
    let mut s = EditState::default();
    assert_eq!(
        s.press(&boxes, (220.0, 20.0), None, Modifiers::NONE),
        [Intent::Select(keys(&["p"]))]
    );
    assert_eq!(s.selected, keys(&["p"]));
    assert_eq!(
        s.release(&boxes, (220.0, 20.0)),
        None,
        "a press that went nowhere moves nothing"
    );
    assert_eq!(s.press(&boxes, (220.0, 20.0), None, Modifiers::NONE), []);
    assert_eq!(
        s.press(&boxes, (500.0, 500.0), None, Modifiers::NONE),
        [Intent::Select(Vec::new())]
    );
    assert!(s.selected.is_empty());
    assert_eq!(
        s.release(&boxes, (500.0, 500.0)),
        None,
        "an empty rectangle"
    );
    assert_eq!(s.drag, None);
}

#[test]
fn a_drag_moves_the_element_by_how_far_the_pointer_went() {
    let boxes = boxes();
    let mut s = EditState::default();
    s.press(&boxes, (210.0, 10.0), None, Modifiers::NONE);
    assert_eq!(
        s.dragged(&boxes, (215.0, 30.0)),
        Some(Dragged::Boxes(vec![(
            key("p"),
            Rect::new(200.0, 0.0, 50.0, 50.0),
            Rect::new(205.0, 20.0, 50.0, 50.0)
        )]))
    );
    assert_eq!(
        s.release(&boxes, (215.0, 30.0)),
        Some(Intent::Move {
            keys: keys(&["p"]),
            dx: 5.0,
            dy: 20.0
        })
    );
}

#[test]
fn shift_and_command_presses_add_and_take_out_and_a_drag_moves_them_all() {
    let boxes = boxes();
    let mut s = EditState::default();
    s.press(&boxes, (10.0, 10.0), None, Modifiers::NONE);
    s.release(&boxes, (10.0, 10.0));
    assert_eq!(
        s.press(&boxes, (220.0, 20.0), None, Modifiers::SHIFT),
        [Intent::Select(keys(&["t", "p"]))]
    );
    s.release(&boxes, (220.0, 20.0));
    assert_eq!(
        s.press(&boxes, (20.0, 120.0), None, Modifiers::COMMAND),
        [Intent::Select(keys(&["t", "p", "g.1"]))]
    );
    s.release(&boxes, (20.0, 120.0));
    assert_eq!(
        s.press(&boxes, (10.0, 10.0), None, Modifiers::SHIFT),
        [Intent::Select(keys(&["p", "g.1"]))],
        "a second press takes it out"
    );
    assert_eq!(s.release(&boxes, (30.0, 30.0)), None, "and drags nothing");
    // A plain press on a selected element keeps the selection and moves every element in it.
    assert_eq!(s.press(&boxes, (220.0, 20.0), None, Modifiers::NONE), []);
    assert_eq!(
        s.release(&boxes, (223.0, 24.0)),
        Some(Intent::Move {
            keys: keys(&["p", "g.1"]),
            dx: 3.0,
            dy: 4.0
        })
    );
    // A plain press on an element not selected selects it alone.
    assert_eq!(
        s.press(&boxes, (10.0, 10.0), None, Modifiers::NONE),
        [Intent::Select(keys(&["t"]))]
    );
}

#[test]
fn a_rectangle_selects_the_slide_elements_wholly_inside_it() {
    let boxes = boxes();
    let mut s = EditState::default();
    s.press(&boxes, (-10.0, -10.0), None, Modifiers::NONE);
    assert_eq!(
        s.dragged(&boxes, (120.0, 45.0)),
        Some(Dragged::Marquee(Rect::new(-10.0, -10.0, 130.0, 55.0)))
    );
    // `p` is cut by the rectangle; `g.1` lies inside it but is a group's child.
    assert_eq!(
        s.release(&boxes, (220.0, 210.0)),
        Some(Intent::Select(keys(&["t", "g"])))
    );
    // Drawn from the other corner with ⇧, it adds to what was selected.
    s.press(&boxes, (260.0, 60.0), None, Modifiers::SHIFT);
    assert_eq!(
        s.release(&boxes, (190.0, -5.0)),
        Some(Intent::Select(keys(&["t", "g", "p"])))
    );
    // A rectangle around nothing new changes nothing.
    s.press(&boxes, (300.0, 300.0), None, Modifiers::SHIFT);
    assert_eq!(s.release(&boxes, (400.0, 400.0)), None);
}

#[test]
fn a_handle_resizes_and_stops_at_the_opposite_side() {
    let boxes = boxes();
    let mut s = EditState {
        selected: keys(&["p"]),
        ..EditState::default()
    };
    s.press(
        &boxes,
        (250.0, 50.0),
        Some(Handle::BottomRight),
        Modifiers::NONE,
    );
    assert_eq!(
        s.release(&boxes, (260.0, 40.0)),
        Some(Intent::Resize {
            key: key("p"),
            rect: Rect::new(200.0, 0.0, 60.0, 40.0)
        })
    );
    let r = Rect::new(0.0, 0.0, 10.0, 10.0);
    assert_eq!(
        Handle::Left.drag(r, 30.0, 0.0),
        Rect::new(10.0, 0.0, 0.0, 10.0)
    );
    for h in Handle::ALL {
        assert_eq!(h.drag(r, 0.0, 0.0), r, "{h:?}");
    }
}

#[test]
fn tab_walks_the_slide_elements_in_drawing_order_and_wraps() {
    let boxes = boxes();
    let tab = pressed(Key::Tab, Modifiers::NONE);
    let back = pressed(Key::Tab, Modifiers::SHIFT);
    let mut s = EditState::default();
    assert_eq!(
        s.event(&tab, &boxes, no_text),
        Some(Intent::Select(keys(&["t"])))
    );
    assert_eq!(
        s.event(&tab, &boxes, no_text),
        Some(Intent::Select(keys(&["p"])))
    );
    assert_eq!(
        s.event(&tab, &boxes, no_text),
        Some(Intent::Select(keys(&["g"]))),
        "a group's child is skipped and an element drawing nothing is not taken"
    );
    assert_eq!(
        s.event(&tab, &boxes, no_text),
        Some(Intent::Select(keys(&["t"]))),
        "past the last, the first"
    );
    assert_eq!(
        s.event(&back, &boxes, no_text),
        Some(Intent::Select(keys(&["g"])))
    );
    // From a child, Tab goes on from the element it is drawn in.
    s.selected = keys(&["g.1"]);
    assert_eq!(
        s.event(&tab, &boxes, no_text),
        Some(Intent::Select(keys(&["t"])))
    );
    let mut empty = EditState::default();
    assert_eq!(
        empty.event(&back, &boxes, no_text),
        Some(Intent::Select(keys(&["g"]))),
        "⇧Tab with nothing selected takes the last"
    );
}

#[test]
fn command_a_selects_every_slide_element() {
    let boxes = boxes();
    let all = pressed(Key::A, Modifiers::COMMAND);
    let mut s = EditState::default();
    assert_eq!(
        s.event(&all, &boxes, no_text),
        Some(Intent::Select(keys(&["t", "p", "g"])))
    );
    assert_eq!(s.event(&all, &boxes, no_text), None, "already selected");
    assert_eq!(
        s.event(&pressed(Key::A, Modifiers::NONE), &boxes, no_text),
        None
    );
}

#[test]
fn enter_goes_into_the_words_of_the_one_element_selected_and_escape_comes_out() {
    let boxes = boxes();
    let has_text = |k: &NodeKey| k.as_str() == "t";
    let enter = pressed(Key::Enter, Modifiers::NONE);
    let escape = pressed(Key::Escape, Modifiers::NONE);
    let mut s = EditState {
        selected: keys(&["p"]),
        ..EditState::default()
    };
    assert_eq!(s.event(&enter, &boxes, has_text), None, "p draws no words");
    s.selected = keys(&["t", "p"]);
    assert_eq!(s.event(&enter, &boxes, has_text), None, "two selected");
    s.selected = keys(&["t"]);
    assert_eq!(
        s.event(&enter, &boxes, has_text),
        Some(Intent::Text(Some(key("t"))))
    );
    // Inside the words the keys are the words': no nudge, no Tab, no ⌘A.
    for k in [Key::ArrowDown, Key::Tab, Key::A] {
        assert_eq!(
            s.event(&pressed(k, Modifiers::COMMAND), &boxes, has_text),
            None
        );
    }
    // A press inside the element stays in its words.
    assert_eq!(s.press(&boxes, (50.0, 20.0), None, Modifiers::NONE), []);
    assert_eq!(s.editing, Some(key("t")));
    assert_eq!(s.event(&escape, &boxes, has_text), Some(Intent::Text(None)));
    assert_eq!(s.selected, keys(&["t"]), "the element stays selected");
    assert_eq!(
        s.event(&escape, &boxes, has_text),
        Some(Intent::Select(Vec::new()))
    );
    // A press on another element leaves the words and selects it.
    s.selected = keys(&["t"]);
    s.event(&enter, &boxes, has_text);
    assert_eq!(
        s.press(&boxes, (220.0, 20.0), None, Modifiers::NONE),
        [Intent::Text(None), Intent::Select(keys(&["p"]))]
    );
    assert_eq!(s.editing, None);
}

#[test]
fn arrows_nudge_the_selected_elements_and_escape_clears_them() {
    let boxes = boxes();
    let mut s = EditState::default();
    let down = pressed(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(s.event(&down, &boxes, no_text), None, "nothing selected");
    s.selected = keys(&["t", "p"]);
    assert_eq!(
        s.event(&down, &boxes, no_text),
        Some(Intent::Move {
            keys: keys(&["t", "p"]),
            dx: 0.0,
            dy: 1.0
        })
    );
    assert_eq!(
        s.event(&pressed(Key::Escape, Modifiers::NONE), &boxes, no_text),
        Some(Intent::Select(Vec::new()))
    );
    assert!(s.selected.is_empty());
}

#[test]
fn an_element_off_the_slide_is_selected_and_moved_like_any_other() {
    let mut boxes = boxes();
    boxes.push(element("away", "away", Rect::new(-300.0, 20.0, 80.0, 30.0)));
    let mut s = EditState::default();
    assert_eq!(
        s.press(&boxes, (-260.0, 30.0), None, Modifiers::NONE),
        [Intent::Select(keys(&["away"]))]
    );
    assert_eq!(
        s.release(&boxes, (-250.0, 30.0)),
        Some(Intent::Move {
            keys: keys(&["away"]),
            dx: 10.0,
            dy: 0.0
        })
    );
}
