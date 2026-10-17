use egui::{Event, Key, Modifiers};
use slideglance_draw::{NodeKey, Rect};
use slideglance_render::boxes::ElementBox;

use super::*;

fn key(k: &str) -> NodeKey {
    NodeKey::new(k).unwrap()
}

/// The element `t` at (0, 0, 100, 40) and the element `p` at (200, 0, 50, 50).
fn boxes() -> Vec<ElementBox> {
    vec![
        ElementBox {
            key: key("t"),
            top: key("t"),
            rect: Some(Rect::new(0.0, 0.0, 100.0, 40.0)),
        },
        ElementBox {
            key: key("p"),
            top: key("p"),
            rect: Some(Rect::new(200.0, 0.0, 50.0, 50.0)),
        },
    ]
}

fn pressed(k: Key) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_press_selects_the_element_under_it_and_a_press_on_nothing_clears_it() {
    let boxes = boxes();
    let mut s = EditState::default();
    assert_eq!(
        s.press(&boxes, (220.0, 20.0), None),
        Some(Intent::Select(Some(key("p"))))
    );
    assert_eq!(s.selected, Some(key("p")));
    assert_eq!(
        s.release((220.0, 20.0)),
        None,
        "a press that went nowhere moves nothing"
    );
    assert_eq!(s.press(&boxes, (220.0, 20.0), None), None);
    assert_eq!(
        s.press(&boxes, (500.0, 500.0), None),
        Some(Intent::Select(None))
    );
    assert_eq!(s.selected, None);
    assert_eq!(s.drag, None);
}

#[test]
fn a_drag_moves_the_element_by_how_far_the_pointer_went() {
    let boxes = boxes();
    let mut s = EditState::default();
    s.press(&boxes, (210.0, 10.0), None);
    assert_eq!(
        s.dragged_box(&boxes, (215.0, 30.0)),
        Some((key("p"), Rect::new(205.0, 20.0, 50.0, 50.0)))
    );
    assert_eq!(
        s.release((215.0, 30.0)),
        Some(Intent::Move {
            key: key("p"),
            dx: 5.0,
            dy: 20.0
        })
    );
}

#[test]
fn a_handle_resizes_and_stops_at_the_opposite_side() {
    let boxes = boxes();
    let mut s = EditState {
        selected: Some(key("p")),
        drag: None,
    };
    s.press(&boxes, (250.0, 50.0), Some(Handle::BottomRight));
    assert_eq!(
        s.release((260.0, 40.0)),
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
fn arrows_nudge_the_selected_element_and_escape_clears_it() {
    let mut s = EditState::default();
    assert_eq!(s.event(&pressed(Key::ArrowDown)), None, "nothing selected");
    s.selected = Some(key("t"));
    assert_eq!(
        s.event(&pressed(Key::ArrowDown)),
        Some(Intent::Move {
            key: key("t"),
            dx: 0.0,
            dy: 1.0
        })
    );
    assert_eq!(s.event(&pressed(Key::Escape)), Some(Intent::Select(None)));
    assert_eq!(s.selected, None);
}
