//! The heads of the columns and the rows of a grid selected on the canvas: how long each is, the
//! border between two of them dragged and made even, the button that adds one there, and a head
//! whose offers are asked for. A drag moves the two heads and one line, the items where the build
//! put them, and nothing is laid out before the release.

use std::slice;

use egui::CursorIcon;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use typecore_canvas::{HeadMark, TrackChange, TrackMarks, TrackPressed};
use typecore_layout::Axis;

use super::layout_select::{layout_key, mark, selected};
use super::layout_size::{cm, hold, measured, select};
use super::*;

/// The slide of a grid of three equal shares over two rows its items make, 7 cm wide columns
/// from 3 cm with 1.5 cm between them, and of one whose columns have bounds.
const TRACKS: usize = 7;

/// The canvas of the grid `key` of the slide at `index`, selected.
fn on_grid(index: usize, key: &str) -> Harness<'static, State> {
    let mut h = measured(index);
    let grid = layout_key(h.state(), key);
    select(&mut h, &grid);
    h
}

fn tracks(h: &Harness<'static, State>, key: &str) -> TrackMarks {
    mark(h, key).unwrap().tracks
}

/// The words of the heads along `axis`.
fn texts(marks: &TrackMarks, axis: Axis) -> Vec<String> {
    let along = |head: &&HeadMark| head.axis == axis;
    let heads = marks.heads.iter().filter(along);
    heads.map(|head| head.text.clone()).collect()
}

/// Where the border after the `border`th column is taken, in centimetres on the slide.
fn border(h: &Harness<'static, State>, key: &str, border: usize) -> (f64, f64) {
    let marks = tracks(h, key);
    let mut across = marks.borders.iter().filter(|b| b.axis == Axis::Row);
    let grab = across.nth(border).unwrap().grab;
    let (x, y) = h.state().transform.unwrap().to_page(grab.center());
    (x / CM, y / CM)
}

/// The border and the length, in centimetres, a drag asks for.
fn moved(h: &Harness<'static, State>, key: &str) -> (Axis, usize, f64) {
    match last(h) {
        Intent::Tracks {
            layout,
            axis,
            change: TrackChange::Border { border, first },
        } => {
            assert_eq!(layout, layout_key(h.state(), key));
            (axis, border, cm(first))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_grid_selected_is_headed_by_how_long_its_tracks_are_written() {
    let h = on_grid(TRACKS, "shares");
    let marks = tracks(&h, "shares");
    assert_eq!(texts(&marks, Axis::Row), ["part 1", "part 1", "part 1"]);
    assert_eq!(texts(&marks, Axis::Column), ["content", "content"]);
    let t = h.state().transform.unwrap();
    let spans = |axis| {
        let heads = marks.heads.iter().filter(move |head| head.axis == axis);
        heads.map(move |head| {
            let ((left, top), (right, bottom)) =
                (t.to_page(head.rect.min), t.to_page(head.rect.max));
            match axis {
                Axis::Row => (cm(left), cm(right)),
                Axis::Column => (cm(top), cm(bottom)),
            }
        })
    };
    let across: Vec<_> = spans(Axis::Row).collect();
    assert_eq!(across, [(3.0, 10.0), (11.5, 18.5), (20.0, 27.0)]);
    let down: Vec<_> = spans(Axis::Column).collect();
    assert_eq!(down, [(4.0, 7.0), (8.5, 11.5)]);

    // The lengths of the first slide's grid, and no heads for a row.
    let h = on_grid(0, "grid");
    let marks = tracks(&h, "grid");
    assert_eq!(texts(&marks, Axis::Row), ["5 cm", "5 cm", "5 cm"]);
    assert_eq!(texts(&marks, Axis::Column), ["3 cm", "3 cm"]);
    assert_eq!(tracks(&on_grid(0, "row"), "row"), TrackMarks::default());
}

/// Two shares divide the parts they have together, and stop at a simple ratio near one.
#[test]
fn a_border_between_two_shares_moves_the_two_heads_alone() {
    let mut h = on_grid(TRACKS, "shares");
    let from = border(&h, "shares", 0);
    let overlay = drag(&mut h, from, (from.0 + 2.8, from.1), Modifiers::NONE);
    let grid = layout_key(h.state(), "shares");
    let marked = overlay.layouts.iter().find(|m| m.key == grid).unwrap();
    assert_eq!(
        texts(&marked.tracks, Axis::Row),
        ["part 1.4", "part 0.6", "part 1"]
    );
    let lit: Vec<bool> = marked.tracks.heads.iter().map(|head| head.lit).collect();
    assert_eq!(lit, [true, true, false, false, false]);
    let [top, bottom] = marked.tracks.moved.expect("the line between the cells");
    let t = h.state().transform.unwrap();
    // The middle of the gap past a column of 9.8 cm.
    assert_eq!((cm(t.to_page(top).0), top.x), (13.55, bottom.x));
    assert!(marked.gaps.is_empty());
    assert_eq!(moved(&h, "shares"), (Axis::Row, 0, 9.8));

    // 0.1 cm short of three to two.
    let near = drag(&mut h, from, (from.0 + 1.3, from.1), Modifiers::NONE);
    let marked = near.layouts.iter().find(|m| m.key == grid).unwrap();
    assert_eq!(texts(&marked.tracks, Axis::Row)[0], "part 1.2 · 3 : 2");
    assert_eq!(moved(&h, "shares"), (Axis::Row, 0, 8.4));
}

/// A length stops at a hundredth of a centimetre, with ⇧ at a half, and either track keeps a
/// millimetre.
#[test]
fn a_border_between_two_lengths_stops_where_a_length_is_written() {
    let mut h = on_grid(0, "grid");
    let from = border(&h, "grid", 1);
    drag(&mut h, from, (from.0 + 1.234, from.1), Modifiers::NONE);
    assert_eq!(moved(&h, "grid"), (Axis::Row, 1, 6.23));
    drag(&mut h, from, (from.0 + 1.234, from.1), Modifiers::SHIFT);
    assert_eq!(moved(&h, "grid"), (Axis::Row, 1, 6.0));
    drag(&mut h, from, (from.0 + 9.0, from.1), Modifiers::NONE);
    assert_eq!(moved(&h, "grid"), (Axis::Row, 1, 9.9));
    let asked = h.state().intents.len();
    drag(&mut h, from, from, Modifiers::NONE);
    assert_eq!(h.state().intents.len(), asked, "a press moves nothing");
}

#[test]
fn a_double_press_on_a_border_makes_the_two_beside_it_even() {
    let mut h = on_grid(TRACKS, "shares");
    let twice = |h: &mut Harness<'static, State>, (x, y): (f64, f64)| {
        let p = at(h, x, y);
        h.hover_at(p);
        h.run();
        for count in [1, 2] {
            h.state_mut().canvas.press_counts([count]);
            h.drag_at(p);
            h.run();
            h.drop_at(p);
            h.run();
        }
    };
    let asked = h.state().intents.len();
    let on = border(&h, "shares", 0);
    twice(&mut h, on);
    assert_eq!(h.state().intents.len(), asked, "they are even already");

    // The rows its items make are as long as what they hold; made even they are stated.
    let marks = tracks(&h, "shares");
    let down = marks.borders.iter().find(|b| b.axis == Axis::Column);
    let (x, y) = {
        let t = h.state().transform.unwrap();
        t.to_page(down.unwrap().grab.center())
    };
    twice(&mut h, (x / CM, y / CM));
    assert_eq!(moved(&h, "shares"), (Axis::Column, 0, 3.0));
}

/// The button stands at the border the pointer rests on, says what it adds, and adds it where it
/// is let go.
#[test]
fn a_button_beside_a_border_adds_a_track_like_the_one_before_it() {
    let mut h = on_grid(TRACKS, "shares");
    let over = |h: &Harness<'static, State>| {
        let marks = tracks(h, "shares");
        marks.borders.iter().filter(|b| b.over).count()
    };
    assert_eq!(over(&h), 0);
    let on = border(&h, "shares", 1);
    let p = at(&h, on.0, on.1);
    h.hover_at(p);
    h.run();
    assert_eq!(over(&h), 1);
    let marks = tracks(&h, "shares");
    let resting = marks.borders.iter().find(|b| b.over).unwrap();
    let (rect, _) = resting.add.clone().unwrap();
    h.hover_at(rect.center());
    h.run();
    assert_eq!(over(&h), 1, "on the way to the button");
    let (_, lines) = h.state().overlay.mark_note.clone().unwrap();
    assert_eq!(lines, ["add Row part 1"]);

    let asked = h.state().intents.len();
    h.drag_at(rect.center());
    h.run();
    h.hover_at(p);
    h.run();
    h.drop_at(p);
    h.run();
    assert_eq!(h.state().intents.len(), asked, "let go beside it");
    h.hover_at(rect.center());
    h.run();
    h.drag_at(rect.center());
    h.run();
    h.drop_at(rect.center());
    h.run();
    let added = Intent::Tracks {
        layout: layout_key(h.state(), "shares"),
        axis: Axis::Row,
        change: TrackChange::Add { at: 2, like: 1 },
    };
    assert_eq!(last(&h), added);
}

#[test]
fn a_list_only_the_source_sets_is_headed_and_left_as_it_is() {
    let mut h = on_grid(TRACKS, "bounded");
    let marks = tracks(&h, "bounded");
    assert_eq!(texts(&marks, Axis::Row), ["5 cm", "5 cm"]);
    let across = marks.borders.iter().find(|b| b.axis == Axis::Row).unwrap();
    assert_eq!((across.moves, &across.add), (false, &None));
    let asked = h.state().intents.len();
    let from = border(&h, "bounded", 0);
    drag(&mut h, from, (from.0 + 2.0, from.1), Modifiers::NONE);
    assert_eq!(h.state().intents.len(), asked);
}

/// A secondary press on a head tells which it is and leaves the grid selected; the head stands
/// out while the owner shows what can be done with it.
#[test]
fn a_secondary_press_on_a_head_tells_which_it_is() {
    let mut h = on_grid(TRACKS, "shares");
    let head = tracks(&h, "shares").heads[1].clone();
    let p = head.rect.center();
    h.hover_at(p);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: p,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    let grid = layout_key(h.state(), "shares");
    let told = TrackPressed {
        layout: grid.clone(),
        axis: Axis::Row,
        track: 1,
        at: head.rect,
    };
    assert_eq!(h.state().heads, slice::from_ref(&told));
    assert_eq!(selected(&h), [grid]);
    h.state_mut().canvas.track_open = Some(told);
    h.run();
    let lit: Vec<bool> = tracks(&h, "shares").heads.iter().map(|h| h.lit).collect();
    assert_eq!(lit, [false, true, false, false, false]);
    // A press on it keeps the grid too.
    h.drag_at(p);
    h.run();
    h.drop_at(p);
    h.run();
    assert_eq!(selected(&h).len(), 1);
}

#[test]
fn the_heads_are_read_and_changed_by_assistive_technology() {
    let mut h = on_grid(0, "grid");
    h.get_by_label("Row 1 · 5 cm").click_accesskit();
    h.run();
    let told = h.state().heads.last().cloned().unwrap();
    assert_eq!((told.axis, told.track), (Axis::Row, 0));
    let between = "Column after 1";
    let value = h.get_by_label(between).accesskit_node().numeric_value();
    assert!((value.unwrap() - 3.0).abs() < 1e-6);
    h.get_by_label(between).set_value_accesskit(3.504);
    h.run();
    assert_eq!(moved(&h, "grid"), (Axis::Column, 0, 3.5));
    h.get_by_label("add Column 3 cm").click_accesskit();
    h.run();
    let added = Intent::Tracks {
        layout: layout_key(h.state(), "grid"),
        axis: Axis::Column,
        change: TrackChange::Add { at: 1, like: 0 },
    };
    assert_eq!(last(&h), added);
}

#[test]
fn the_pointer_tells_which_way_a_border_goes() {
    let mut h = on_grid(0, "grid");
    let on = border(&h, "grid", 0);
    let overlay = hold(&mut h, on, (on.0 + 1.0, on.1));
    assert_eq!(overlay.mark_note, None);
    h.step();
    let icon = h.output().platform_output.cursor_icon;
    assert_eq!(icon, CursorIcon::ResizeHorizontal);
}
