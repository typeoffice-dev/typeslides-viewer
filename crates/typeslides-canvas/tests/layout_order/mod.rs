//! An item of a layout moved among the others: what stands on the slide while it is dragged
//! (its picture, the box it left, the layout's frame, the insertion line and the tip's words),
//! and the places a list's items take and leave to the rest.

use typecore_draw::Point;

use super::*;

/// The last words the tip said, with the elements carried.
fn said(h: &Harness<'static, State>) -> Option<(Vec<NodeKey>, String)> {
    h.state().words.asked.borrow().last().cloned()
}

/// Where the last drop or arrow key put its element: the place, and the JSX key it stands
/// before.
fn placed(h: &Harness<'static, State>) -> (usize, Option<String>) {
    match last(h) {
        Intent::Place {
            to: Place::Among { index, before, .. },
            ..
        } => (index, before.and_then(|p| p.key)),
        other => panic!("{other:?}"),
    }
}

/// The box the element written with `key` is drawn in, on the screen.
fn quad(h: &Harness<'static, State>, key: &str) -> [Pos2; 4] {
    let s = h.state();
    let r = s.layout.frame(&plan(s, key)).unwrap();
    let t = s.transform.unwrap();
    [
        Point::new(r.x, r.y),
        Point::new(r.right(), r.y),
        Point::new(r.right(), r.bottom()),
        Point::new(r.x, r.bottom()),
    ]
    .map(|p| t.to_screen(p.x, p.y))
}

fn near(a: [Pos2; 4], b: [Pos2; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (*a - b).length() < 0.5)
}

/// The box an item left stands dashed where the layout keeps it, and the tip says the place
/// the item takes, counted without it; over its own place there is no line to put it at.
#[test]
fn an_item_dragged_leaves_its_box_and_says_the_place_it_takes() {
    let mut h = harness();
    let overlay = drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    let a = element(h.state(), "a");
    assert_eq!(overlay.origins.len(), 1);
    assert!(near(overlay.origins[0], quad(&h, "a")), "{overlay:?}");
    assert_eq!(said(&h), Some((vec![a.clone()], "place 2".into())));
    // Held over its own box and up to the middle of the next one, it stays.
    for x in [3.5, 7.5] {
        let overlay = drag(&mut h, (3.0, 2.5), (x, 2.5), Modifiers::NONE);
        assert_eq!(said(&h), Some((vec![a.clone()], "stays".into())), "{x}");
        assert_eq!(overlay.insertion, None, "{x}");
        assert!(overlay.container.is_some(), "{x}");
        assert_eq!(overlay.ghosts.len(), 1, "{x}");
    }
    // A shape placed free leaves no box in a layout, and neither does what is resized.
    let overlay = drag(&mut h, (22.0, 13.5), (5.5, 2.5), Modifiers::NONE);
    assert!(overlay.origins.is_empty());
    assert_eq!(said(&h).map(|(_, text)| text), Some("place 2".into()));
    click(&mut h, (3.0, 2.5));
    let asked = h.state().words.asked.borrow().len();
    let handle = drag(&mut h, (5.0, 2.5), (6.0, 2.5), Modifiers::NONE);
    assert!(handle.origins.is_empty());
    assert!(matches!(last(&h), Intent::Resize { .. }), "{:?}", last(&h));
    assert_eq!(h.state().words.asked.borrow().len(), asked);
}

/// Out of its layout an item still shows the box it left, and the tip says where it stands.
#[test]
fn an_item_dragged_out_of_its_layout_shows_the_box_it_left() {
    let mut h = harness();
    let overlay = drag(&mut h, (13.0, 2.5), (13.0, 16.5), Modifiers::NONE);
    assert_eq!(overlay.origins.len(), 1);
    assert!(near(overlay.origins[0], quad(&h, "c")));
    assert_eq!((overlay.container, overlay.insertion), (None, None));
    assert!(matches!(last(&h), Intent::Free { .. }));
}

/// The frame drawn for a row with no size of its own is that of its items, where a person sees
/// it, not the slide's.
#[test]
fn a_layout_over_the_whole_slide_is_framed_by_its_items() {
    let mut h = harness_on(2, 2);
    // s1 and s2 are 4 by 3 cm, 1 cm apart, from the slide's top left.
    let overlay = drag(&mut h, (2.0, 1.5), (8.0, 1.5), Modifiers::NONE);
    let t = h.state().transform.unwrap();
    let items = t.rect_to_screen(typecore_draw::Rect::new(0.0, 0.0, 9.0 * CM, 3.0 * CM));
    let framed = overlay.container.unwrap();
    assert!(
        (framed.min - items.min).length() < 0.5 && (framed.max - items.max).length() < 0.5,
        "{framed:?} {items:?}"
    );
    assert_eq!(placed(&h), (1, None));
}

/// Nothing is written between two items of a list, so a drop beside it goes before or after
/// all of them; an item of the list stays among the others.
#[test]
fn a_drag_keeps_the_items_of_a_list_together() {
    let mut h = harness_on(3, 3);
    // first, i1, i2, i3 and last are 4 cm wide from 1, 6, 11, 16 and 21 cm.
    for (from, to, place) in [
        // The last shape over the list's middle: before the list or after it, by the nearer.
        (23.0, 11.0, (1, Some("i1"))),
        (23.0, 14.0, (4, None)),
        (23.0, 2.0, (0, Some("first"))),
        // The first shape between i2 and i3, nearer the end of the list.
        (3.0, 15.5, (3, Some("last"))),
        // An item over the shapes beside its list, and among the others.
        (8.0, 2.0, (1, Some("i2"))),
        (8.0, 15.5, (2, Some("i3"))),
        (8.0, 24.0, (3, Some("last"))),
        (18.0, 24.0, (3, Some("last"))),
    ] {
        drag(&mut h, (from, 2.5), (to, 2.5), Modifiers::NONE);
        let (index, before) = placed(&h);
        assert_eq!((index, before.as_deref()), place, "{from} to {to}");
    }
}

/// An arrow key takes a shape past the whole list in one step, and an item no further than the
/// ends of its list.
#[test]
fn an_arrow_key_steps_over_a_list_and_holds_its_items_in_it() {
    let mut h = harness_on(3, 3);
    let steps = [
        (3.0, Key::ArrowRight, Some((3, Some("last")))),
        (23.0, Key::ArrowLeft, Some((1, Some("i1")))),
        (8.0, Key::ArrowRight, Some((2, Some("i3")))),
        (8.0, Key::ArrowLeft, None),
        (18.0, Key::ArrowLeft, Some((2, Some("i2")))),
        (18.0, Key::ArrowRight, None),
    ];
    for (x, arrow, place) in steps {
        click(&mut h, (x, 2.5));
        let asked = h.state().intents.len();
        key(&mut h, arrow);
        match place {
            Some(place) => {
                let (index, before) = placed(&h);
                assert_eq!((index, before.as_deref()), place, "{x} {arrow:?}");
            }
            None => assert_eq!(h.state().intents.len(), asked, "{x} {arrow:?}"),
        }
    }
}

/// An arrow key gives a layout selected inside another its place among the items there, as it
/// gives an element; and it is told apart from a drop.
#[test]
fn an_arrow_key_steps_a_layout_inside_another() {
    let mut h = harness();
    drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    assert_eq!(placed(&h), (1, Some("c".into())));
    assert_eq!(h.state().stepped, 0, "a drop");
    // The row under the shape `top` in the column.
    click(&mut h, (25.25, 5.0));
    let inner = h.state().canvas.edit.selected.clone();
    let column = plan(h.state(), "column").path;
    let items = [0, 1, 2].map(|i| h.state().layout.item_at(&column, i).cloned());
    assert_eq!(
        items,
        [
            Some(element(h.state(), "top")),
            Some(inner[0].clone()),
            None
        ]
    );
    key(&mut h, Key::ArrowUp);
    assert_eq!(placed(&h), (0, Some("top".into())));
    assert!(matches!(last(&h), Intent::Place { keys, .. } if keys == inner));
    assert_eq!(h.state().stepped, 1);
    // Past the end of the column, and across it, nothing is asked.
    let asked = h.state().intents.len();
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::ArrowLeft);
    assert_eq!(h.state().intents.len(), asked);
    assert_eq!(h.state().stepped, 1);
}

/// Escape during a drag drops it: what was dragged stays selected where it was, and letting go
/// places nothing.
#[test]
fn escape_drops_a_drag_and_keeps_the_selection() {
    let mut h = harness();
    let (from, to) = (at(&h, 3.0, 2.5), at(&h, 10.5, 2.5));
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    assert!(h.state().overlay.insertion.is_some());
    key(&mut h, Key::Escape);
    assert!(h.state().canvas.edit.drag.is_none());
    assert_eq!(h.state().overlay.insertion, None);
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    let s = h.state();
    assert_eq!(s.canvas.edit.selected, [element(s, "a")]);
    let placed = |i: &Intent| matches!(i, Intent::Place { .. } | Intent::Move { .. });
    assert!(!s.intents.iter().any(placed), "{:?}", s.intents);
    // The next Escape goes out to the layout around it.
    key(&mut h, Key::Escape);
    let around = h.state().canvas.edit.selected.clone();
    assert_eq!(around.len(), 1);
    assert!(h.state().layout.layout(&around[0]).is_some());
}
