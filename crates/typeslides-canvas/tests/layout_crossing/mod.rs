//! What a drag says of the layouts it takes an element into and out of: the size a free element
//! keeps in one and what becomes of the items there, the place items leave and how many stay, and
//! that ⌘ keeps it free over one.

use typecore_canvas::{Joining, Leaving, Rest};
use typecore_draw::Rect;

use super::*;

/// Where the middle of the ellipse placed free stands, and between the row's first two shapes.
const FREE: (f64, f64) = (22.0, 13.5);
const IN_ROW: (f64, f64) = (5.5, 2.5);

/// What the drag last said of the layout it goes into and of the one it leaves.
fn said(h: &Harness<'static, State>) -> (Option<Joining>, Option<Leaving>) {
    let words = &h.state().words;
    let joins = words.joins.borrow().last().cloned();
    let leaves = words.leaves.borrow().last().copied();
    (joins, leaves)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// Whether the items beside are said to get `others` cm longer together, with no room left and
/// none lacking.
fn gives(rest: Option<Rest>, others: f64) -> bool {
    rest.is_some_and(|r| near(r.others / CM, others) && r.left == 0.0 && r.past == 0.0)
}

#[test]
fn a_free_shape_over_a_row_is_said_to_keep_its_size_and_to_narrow_the_items() {
    let mut h = harness();
    drag(&mut h, FREE, IN_ROW, Modifiers::NONE);
    let (joins, leaves) = said(&h);
    let joins = joins.expect("it comes from outside the row");
    let (width, height) = joins.keeps.expect("one shape that stands free");
    assert!(near(width / CM, 4.0) && near(height / CM, 3.0), "{joins:?}");
    // 16 cm hold three shapes of 4 cm and two gaps of 1 cm: a fourth and its gap lack 3 cm.
    assert!(gives(joins.rest, -3.0), "{joins:?}");
    assert!(!joins.turned && !joins.by_placeholder);
    assert_eq!(leaves, None, "it stood in no layout");
}

#[test]
fn an_item_dragged_out_of_its_row_says_what_it_leaves_and_where() {
    let mut h = harness();
    let overlay = drag(&mut h, (13.0, 2.5), (18.5, 6.5), Modifiers::NONE);
    let (joins, leaves) = said(&h);
    assert_eq!(joins, None);
    let leaves = leaves.expect("it stands in the row");
    assert_eq!(leaves.left, 2);
    let Rect {
        x,
        y,
        width,
        height,
    } = leaves.from;
    for (is, stands) in [(x, 11.0), (y, 1.0), (width, 4.0), (height, 3.0)] {
        assert!(near(is / CM, stands), "{leaves:?}");
    }
    assert_eq!(overlay.origins.len(), 1, "its place is outlined");
}

#[test]
fn an_item_dragged_to_another_layout_says_both() {
    let mut h = harness();
    // Between the two shapes of the row inside the column.
    drag(&mut h, (13.0, 2.5), (25.25, 5.0), Modifiers::NONE);
    let (joins, leaves) = said(&h);
    let joins = joins.expect("it comes from another row");
    assert_eq!(joins.keeps, None, "its layout gave it its size");
    // 12 cm hold two shapes of 5 cm and a gap of 0.5 cm.
    assert!(gives(joins.rest, -3.0), "{joins:?}");
    assert_eq!(leaves.map(|l| l.left), Some(2));
    assert!(matches!(last(&h), Intent::Place { .. }));
}

#[test]
fn an_item_moved_inside_its_row_says_neither() {
    let mut h = harness();
    drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    assert_eq!(said(&h), (None, None));
}

/// ⌘ held during the drag keeps the shape free: no layout takes it, and the drag says so.
#[test]
fn command_held_over_a_row_says_the_shape_stays_free() {
    let mut h = harness();
    let (from, to) = (at(&h, FREE.0, FREE.1), at(&h, IN_ROW.0, IN_ROW.1));
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.event(Event::ModifiersChanged(Modifiers::COMMAND));
    h.event(Event::PointerMoved(to));
    h.run();
    let overlay = h.state().overlay.clone();
    assert_eq!((overlay.insertion, overlay.container), (None, None));
    let asked = h.state().words.asked.borrow().last().cloned();
    assert_eq!(asked, Some((Vec::new(), "over".to_string())));
}
