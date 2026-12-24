//! An item of a grid drawn over more of its cells by its corner on the canvas: the cells it would
//! cover are marked to the edges of the tracks, one another item stands in keeps it as it is, and
//! ⇧ with an arrow key covers one more or one fewer.

use typecore_canvas::Handle;

use super::*;

/// The columns of the grid are 5 cm wide from 1 cm, its rows 3 cm high from 7 cm: `g1` stands in
/// the first cell, `g2` in the second column of the second row.
const CORNER: (f64, f64) = (6.0, 10.0);

/// `g1` selected, its corner over the cell `(column, row)`; the cells marked and those others hold
/// among them, each as its left, top, right and bottom in centimetres.
fn drawn_over(h: &mut Harness<'static, State>, (column, row): (f64, f64)) -> [Vec<[i64; 4]>; 2] {
    click(h, (3.5, 8.5));
    let to = (3.5 + column * 5.0, 8.5 + row * 3.0);
    let overlay = drag(h, CORNER, to, Modifiers::NONE);
    let t = h.state().transform.unwrap();
    let edges = |r: &Rect| {
        let ((l, top), (right, b)) = (t.to_page(r.min), t.to_page(r.max));
        [l, top, right, b].map(|v| (v / CM).round() as i64)
    };
    [&overlay.cells, &overlay.cells_met].map(|cells| cells.iter().map(edges).collect())
}

fn span(h: &Harness<'static, State>, key: &str, columns: usize, rows: usize) -> Intent {
    Intent::Span {
        key: element(h.state(), key),
        columns,
        rows,
    }
}

#[test]
fn a_corner_drawn_over_open_cells_covers_them() {
    let mut h = harness();
    let [cells, met] = drawn_over(&mut h, (2.0, 0.0));
    assert_eq!((cells, met), (vec![[1, 7, 16, 10]], vec![]));
    assert_eq!(last(&h), span(&h, "g1", 3, 1));
    let words = h.state().words.asked.borrow().last().cloned().unwrap();
    assert_eq!(words.1, "over 3 1");
}

#[test]
fn a_corner_drawn_over_another_item_leaves_the_item_as_it_is() {
    let mut h = harness();
    let asked = h.state().intents.len();
    let [cells, met] = drawn_over(&mut h, (1.0, 1.0));
    assert_eq!(cells, [[1, 7, 11, 13]]);
    assert_eq!(met, [[6, 10, 11, 13]]);
    let after = &h.state().intents[asked..];
    assert!(!after.iter().any(|i| matches!(i, Intent::Span { .. })));
}

#[test]
fn an_item_of_a_grid_alone_has_the_corner_that_covers_cells() {
    let mut h = harness();
    let corners = |h: &Harness<'static, State>| {
        let handles = h.state().overlay.handles.iter();
        handles
            .filter(|(handle, _)| *handle == Handle::Span)
            .count()
    };
    click(&mut h, (3.5, 8.5));
    assert_eq!(corners(&h), 1);
    click(&mut h, (3.0, 2.5));
    assert_eq!(corners(&h), 0, "an item of a row");
}

#[test]
fn shift_and_an_arrow_key_cover_one_cell_more_or_fewer() {
    let mut h = harness();
    click(&mut h, (3.5, 8.5));
    let press = |h: &mut Harness<'static, State>, key| {
        h.key_press_modifiers(Modifiers::SHIFT, key);
        h.run();
    };
    press(&mut h, Key::ArrowRight);
    assert_eq!(last(&h), span(&h, "g1", 2, 1));
    press(&mut h, Key::ArrowDown);
    assert_eq!(last(&h), span(&h, "g1", 1, 2));
    let asked = h.state().intents.len();
    // It covers no less than one cell.
    press(&mut h, Key::ArrowLeft);
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.state().intents.len(), asked);
}
