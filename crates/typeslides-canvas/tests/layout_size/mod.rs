//! The lengths of a layout and of its items changed on the canvas: an item and a layout by a
//! handle, the gaps by a band between two items and the padding by a handle inside the frame, a
//! layout moved whole, and the size of what is laid out given back by a double press. A drag
//! draws the box or the bands alone, the pictures where the build put them, and nothing is laid
//! out before the release.

use std::slice;

use egui::CursorIcon;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use typecore_canvas::{Edge, Handle, LayoutStanding, Measure, Rest, Side, Stop};
use typecore_layout::Axis;
use typecore_render::boxes::edit::ElementFrame;

use super::layout_select::{layout_key, mark, named, selected};
use super::*;

/// The slides of the layouts short of room, of those their shapes reach past, and of the row of
/// cards, the row written as a group and the row only the source sets.
const FULL: usize = 4;
const PAST: usize = 5;
const SIZED: usize = 6;

/// The canvas of the slide at `index`, its lengths dragged in centimetres.
pub(super) fn measured(index: usize) -> Harness<'static, State> {
    let mut h = named(index);
    h.state_mut().canvas.edit.measure = Some(Measure {
        per_px: 1.0 / CM,
        fine: 0.01,
        step: 0.5,
    });
    h.run();
    h
}

/// `px` page px in hundredths of a centimetre.
pub(super) fn cm(px: f64) -> f64 {
    (px / CM * 100.0).round() / 100.0
}

/// The frame `f` as `[x, y, width, height]` in hundredths of a centimetre.
fn frame_cm(f: ElementFrame) -> [f64; 4] {
    [f.x, f.y, f.width, f.height].map(cm)
}

/// What a resize asks for, in centimetres.
fn resized(intent: Intent) -> (NodeKey, [f64; 4]) {
    match intent {
        Intent::Resize { key, frame } => (key, frame_cm(frame)),
        other => panic!("{other:?}"),
    }
}

/// The last size a drag showed.
fn size(h: &Harness<'static, State>) -> NewSize {
    h.state().words.sizes.borrow().last().cloned().unwrap()
}

/// `rest` in hundredths of a centimetre: longer or shorter others, room left, and past the end.
fn rest_cm(rest: Option<Rest>) -> Option<[f64; 3]> {
    rest.map(|r| [r.others, r.left, r.past].map(cm))
}

/// Where the handle `side` drawn stands, in centimetres on the slide.
fn handle(h: &Harness<'static, State>, side: Side) -> (f64, f64) {
    let s = h.state();
    let drawn = s.overlay.handles.iter();
    let (_, r) = drawn
        .clone()
        .find(|(handle, _)| *handle == Handle::Resize(side))
        .unwrap();
    let (x, y) = s.transform.unwrap().to_page(r.center());
    (x / CM, y / CM)
}

/// Holds the pointer pressed at `from` over `to`, both in centimetres, and reads what is drawn.
pub(super) fn hold(h: &mut Harness<'static, State>, from: (f64, f64), to: (f64, f64)) -> Overlay {
    let (from, to) = (at(h, from.0, from.1), at(h, to.0, to.1));
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.state().overlay.clone()
}

pub(super) fn select(h: &mut Harness<'static, State>, key: &NodeKey) {
    h.state_mut().canvas.edit.selected = vec![key.clone()];
    h.run();
}

/// The handle takes the pointer on to a whole hundredth of a centimetre and with ⇧ to a whole
/// half; only the new box is drawn, and what becomes of the row is told with it.
#[test]
fn an_item_is_sized_by_its_handle_with_its_picture_where_it_was() {
    let mut h = measured(0);
    click(&mut h, (3.0, 2.5));
    let a = element(h.state(), "a");
    let from = handle(&h, Side::Right);
    let to = (6.234, from.1 + 1.0);
    let overlay = drag(&mut h, from, to, Modifiers::NONE);
    let (corners, stopped) = overlay.sized.expect("the new box");
    let t = h.state().transform.unwrap();
    let [left, _, right, _] = corners.map(|p| cm(t.to_page(p).0));
    assert_eq!((left, right, stopped), (1.0, 6.23, false));
    assert!(overlay.ghosts.is_empty() && overlay.outlines.is_empty() && overlay.handles.is_empty());
    assert_eq!(resized(last(&h)), (a.clone(), [1.0, 1.0, 5.23, 3.0]));
    let size = size(&h);
    assert_eq!((size.side, size.stop), (Side::Right, None));
    // Three items of a length of their own and two gaps leave the rest of the 16 cm free.
    assert_eq!(rest_cm(size.beside), Some([0.0, 0.77, 0.0]));
    assert_eq!(size.within, None);
    let tip = h.state().words.asked.borrow().last().cloned();
    assert_eq!(tip, Some((vec![a.clone()], "size 5.23 3.00".to_string())));
    drag(&mut h, from, to, Modifiers::SHIFT);
    assert_eq!(resized(last(&h)), (a.clone(), [1.0, 1.0, 5.0, 3.0]));
    // Its left side moves the left edge, though the row then stands it at its start again.
    let from = handle(&h, Side::Left);
    drag(&mut h, from, (2.5, from.1), Modifiers::NONE);
    assert_eq!(resized(last(&h)), (a.clone(), [2.5, 1.0, 2.5, 3.0]));
    // A corner changes both, and a handle put back where it was asks for nothing.
    let from = handle(&h, Side::BottomRight);
    drag(&mut h, from, (5.5, 5.0), Modifiers::NONE);
    assert_eq!(resized(last(&h)), (a, [1.0, 1.0, 4.5, 4.0]));
    let asked = h.state().intents.len();
    drag(&mut h, from, (5.004, 4.0), Modifiers::NONE);
    assert_eq!(h.state().intents.len(), asked);
}

/// Cards that share a row give room to the one made longer, which stops where its longest word
/// would no longer fit; a least and a most length written stop it as well.
#[test]
fn an_item_stops_at_its_longest_word_and_at_the_lengths_it_states() {
    let mut h = measured(SIZED);
    let t1 = element(h.state(), "t1");
    select(&mut h, &t1);
    let from = handle(&h, Side::Right);
    hold(&mut h, from, (10.25, from.1));
    let long = size(&h);
    assert_eq!(cm(long.frame.width), 9.0);
    // 18.5 cm shared by three; the other two take what 9 cm leave.
    let rest = rest_cm(long.beside).unwrap();
    assert!((rest[0] + 2.83).abs() < 0.011, "{rest:?}");
    assert_eq!(rest[1..], [0.0, 0.0]);
    let p = at(&h, 1.5, from.1);
    h.hover_at(p);
    h.run();
    let short = size(&h);
    let least = h.state().layout.least_width(&t1).unwrap();
    assert!((3.0..5.0).contains(&(least / CM)), "{}", least / CM);
    assert_eq!(short.stop, Some(Stop::Words(least)));
    assert_eq!(short.frame.width, least);
    assert!(h.state().overlay.sized.is_some_and(|(_, stopped)| stopped));
    h.drop_at(p);
    h.run();
    assert_eq!(resized(last(&h)).1[2], cm(least));
    // A shape without words is made as short as a person likes.
    let t3 = element(h.state(), "t3");
    select(&mut h, &t3);
    let from = handle(&h, Side::Left);
    let end = handle(&h, Side::Right).0;
    drag(&mut h, from, (end - 0.2, from.1), Modifiers::NONE);
    assert_eq!((size(&h).stop, cm(size(&h).frame.width)), (None, 0.2));

    let mut h = measured(PAST);
    let l3 = element(h.state(), "l3");
    select(&mut h, &l3);
    let from = handle(&h, Side::Right);
    drag(&mut h, from, (from.0 - 2.0, from.1), Modifiers::NONE);
    assert_eq!(size(&h).stop, Some(Stop::Least(4.0 * CM)));

    let mut h = measured(FULL);
    let r3 = element(h.state(), "r3");
    select(&mut h, &r3);
    let from = handle(&h, Side::Right);
    drag(&mut h, from, (from.0 + 2.0, from.1), Modifiers::NONE);
    assert_eq!(size(&h).stop, Some(Stop::Most(CM)));
}

/// A band changes every gap of its axis, and both axes of a row that keeps one gap; the bands
/// are drawn as long as the gaps would be, the items where they are.
#[test]
fn a_gap_is_dragged_by_the_band_between_two_items() {
    let mut h = measured(0);
    let row = layout_key(h.state(), "row");
    select(&mut h, &row);
    let overlay = drag(&mut h, (5.5, 4.5), (6.304, 2.0), Modifiers::NONE);
    let t = h.state().transform.unwrap();
    let marked = overlay.layouts.iter().find(|m| m.key == row).unwrap();
    let bands: Vec<_> = marked
        .gaps
        .iter()
        .map(|gap| {
            let across = [gap.band.left(), gap.band.right()];
            let [left, right] = across.map(|x| cm(t.to_page(egui::pos2(x, 0.0)).0));
            (left, right, gap.text.clone())
        })
        .collect();
    let text = "1.8".to_string();
    assert_eq!(bands, [(5.0, 6.8, text.clone()), (10.0, 11.8, text)]);
    assert!(overlay.ghosts.is_empty() && overlay.handles.is_empty());
    assert_eq!(
        last(&h),
        Intent::Gap {
            layout: row.clone(),
            axis: None,
            gap: 1.8 * CM,
        }
    );
    // In whole steps with ⇧, below nothing too.
    drag(&mut h, (5.5, 4.5), (5.8, 4.5), Modifiers::SHIFT);
    assert!(matches!(last(&h), Intent::Gap { gap, .. } if cm(gap) == 1.5));
    drag(&mut h, (5.5, 4.5), (3.9, 4.5), Modifiers::SHIFT);
    assert!(matches!(last(&h), Intent::Gap { gap, .. } if cm(gap) == -0.5));
    // Where the items would overlap the band is what both would cover.
    let overlay = drag(&mut h, (5.5, 4.5), (3.0, 4.5), Modifiers::NONE);
    let t = h.state().transform.unwrap();
    let marked = overlay.layouts.iter().find(|m| m.key == row).unwrap();
    let first = &marked.gaps[0];
    let across = [first.band.left(), first.band.right()];
    let across = across.map(|x| cm(t.to_page(egui::pos2(x, 0.0)).0));
    assert_eq!((across, first.overlaps), ([3.5, 5.0], true));
    assert_eq!(first.text, "-1.5 cm · overlap");
    assert!(matches!(last(&h), Intent::Gap { gap, .. } if cm(gap) == -1.5));
    // The items are 4 cm wide, and each begins after the one before it.
    drag(&mut h, (5.5, 4.5), (0.2, 4.5), Modifiers::NONE);
    assert!(matches!(last(&h), Intent::Gap { gap, .. } if cm(gap) == -3.99));
    let asked = h.state().intents.len();
    drag(&mut h, (5.5, 4.5), (5.502, 4.5), Modifiers::NONE);
    assert_eq!(h.state().intents.len(), asked, "the gap keeps its length");
    assert_eq!(selected(&h), [row]);
    // The columns of a grid are spaced apart from its rows, from nothing here.
    let grid = layout_key(h.state(), "grid");
    select(&mut h, &grid);
    drag(&mut h, (6.0, 8.5), (6.4, 8.5), Modifiers::NONE);
    match last(&h) {
        Intent::Gap { layout, axis, gap } => {
            assert_eq!((layout, axis, cm(gap)), (grid, Some(Axis::Row), 0.4));
        }
        other => panic!("{other:?}"),
    }
}

/// The padding of one side by its handle, of all four with ⌥.
#[test]
fn a_padding_is_dragged_by_the_handle_inside_its_edge() {
    let mut h = measured(SIZED);
    let cards = layout_key(h.state(), "cards");
    select(&mut h, &cards);
    let handle = |h: &Harness<'static, State>, edge: Edge| {
        let paddings = mark(h, "cards").unwrap().paddings;
        let at = paddings.iter().find(|p| p.edge == edge).unwrap().handle;
        let (x, y) = h.state().transform.unwrap().to_page(at.center());
        (x / CM, y / CM)
    };
    let from = handle(&h, Edge::Left);
    let overlay = drag(&mut h, from, (from.0 + 0.5, from.1), Modifiers::NONE);
    let marked = overlay.layouts.iter().find(|m| m.key == cards).unwrap();
    let wide: Vec<_> = marked.paddings.iter().filter_map(|p| p.area).collect();
    let [area] = wide.as_slice() else {
        panic!("{wide:?}");
    };
    let t = h.state().transform.unwrap();
    assert_eq!(cm(f64::from(area.width() / t.scale)), 0.75);
    match last(&h) {
        Intent::Padding {
            layout,
            edge,
            padding,
        } => assert_eq!(
            (layout, edge, cm(padding)),
            (cards.clone(), Some(Edge::Left), 0.75)
        ),
        other => panic!("{other:?}"),
    }
    // Inwards from the bottom is up.
    let from = handle(&h, Edge::Bottom);
    drag(&mut h, from, (from.0, from.1 - 0.25), Modifiers::ALT);
    assert_eq!(
        last(&h),
        Intent::Padding {
            layout: cards.clone(),
            edge: None,
            padding: 0.5 * CM,
        }
    );
    // Not past what the side across from it keeps, nor out of the frame.
    let from = handle(&h, Edge::Top);
    drag(&mut h, from, (from.0, 9.0), Modifiers::NONE);
    assert!(matches!(last(&h), Intent::Padding { padding, .. } if cm(padding) == 3.75));
    drag(&mut h, from, (from.0, 0.5), Modifiers::NONE);
    assert!(matches!(last(&h), Intent::Padding { padding, .. } if padding == 0.0));
    // A press alone with ⌥ held makes no four paddings one.
    let asked = h.state().intents.len();
    drag(&mut h, from, from, Modifiers::ALT);
    assert_eq!(h.state().intents.len(), asked);
}

/// The layout selected is moved whole from anywhere inside its frame, an item under the pointer
/// too; a press that goes nowhere selects that item.
#[test]
fn a_layout_is_moved_from_inside_its_frame_and_by_its_name_tag() {
    let mut h = measured(0);
    click(&mut h, (5.5, 4.5));
    let row = layout_key(h.state(), "row");
    assert_eq!(selected(&h), slice::from_ref(&row));
    let overlay = drag(&mut h, (3.0, 2.5), (5.0, 5.5), Modifiers::NONE);
    assert_eq!(overlay.ghosts.len(), 1, "the row's picture goes along");
    let marked = overlay.layouts.iter().find(|m| m.key == row).unwrap();
    assert_eq!(marked.standing, LayoutStanding::Selected);
    assert!(marked.carried && marked.gaps.is_empty() && marked.paddings.is_empty());
    let moved = |h: &Harness<'static, State>| match last(h) {
        Intent::Move { keys, dx, dy } => (keys, cm(dx), cm(dy)),
        other => panic!("{other:?}"),
    };
    assert_eq!(moved(&h), (vec![row.clone()], 2.0, 3.0));
    // By the tag, which selects it.
    click(&mut h, (13.0, 2.5));
    let tag = mark(&h, "row").and_then(|m| m.tag).unwrap().rect.center();
    let to = tag + egui::vec2(0.0, 80.0);
    drag_points(&mut h, tag, to, Modifiers::NONE);
    let (keys, dx, dy) = moved(&h);
    assert_eq!((keys, dx), (vec![row.clone()], 0.0));
    assert!(dy > 0.0);
    // An arrow moves it as it moves an element, and with ⇧ sizes it.
    key(&mut h, Key::ArrowRight);
    assert!(matches!(last(&h), Intent::Move { keys, dx, .. } if keys == [row.clone()] && dx > 0.0));
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    h.run();
    assert!(matches!(last(&h), Intent::Scale { keys, .. } if keys == [row]));
    // A press on an item that goes nowhere is the item's, and the next drag moves that.
    click(&mut h, (3.0, 2.5));
    let a = element(h.state(), "a");
    assert_eq!(selected(&h), slice::from_ref(&a));
    drag(&mut h, (3.0, 2.5), (10.5, 2.5), Modifiers::NONE);
    assert!(matches!(last(&h), Intent::Place { keys, .. } if keys == [a]));
}

/// A layout in another trades places in it, and a drop far from it leaves it the place it has.
#[test]
fn a_layout_in_another_is_moved_among_its_items_alone() {
    let mut h = measured(0);
    let inner = layout_key(h.state(), "inner");
    select(&mut h, &inner);
    let overlay = drag(&mut h, (22.5, 5.0), (22.5, 1.5), Modifiers::NONE);
    assert!(overlay.insertion.is_some());
    let column = plan(h.state(), "column");
    match last(&h) {
        Intent::Place {
            keys,
            to: Place::Among {
                container, index, ..
            },
        } => assert_eq!((keys, container, index), (vec![inner.clone()], column, 0)),
        other => panic!("{other:?}"),
    }
    let overlay = drag(&mut h, (22.5, 5.0), (5.0, 15.0), Modifiers::NONE);
    // The column it stays in is shown, with no other place in it.
    assert!(overlay.insertion.is_none() && overlay.container.is_some());
    assert!(
        matches!(
            last(&h),
            Intent::Place {
                to: Place::Among { index: 1, .. },
                ..
            }
        ),
        "{:?}",
        last(&h)
    );
}

/// A layout the slide draws no element for has handles of its own, and what becomes of its items
/// is told with its new size.
#[test]
fn a_layout_is_sized_by_its_own_handles() {
    let mut h = measured(0);
    click(&mut h, (5.5, 4.5));
    let row = layout_key(h.state(), "row");
    assert!(h.state().overlay.layout_handles);
    assert_eq!(h.state().overlay.handles.len(), 8);
    let from = handle(&h, Side::Right);
    drag(&mut h, from, (19.0, from.1), Modifiers::NONE);
    assert_eq!(resized(last(&h)), (row.clone(), [1.0, 1.0, 18.0, 4.0]));
    assert_eq!(rest_cm(size(&h).within), Some([0.0, 4.0, 0.0]));
    assert_eq!(size(&h).beside, None);
    let from = handle(&h, Side::TopLeft);
    drag(&mut h, from, (0.5, 0.75), Modifiers::NONE);
    assert_eq!(resized(last(&h)), (row, [0.5, 0.75, 16.5, 4.25]));
    // Cards that share their row get shorter with it.
    let mut h = measured(SIZED);
    let cards = layout_key(h.state(), "cards");
    select(&mut h, &cards);
    let from = handle(&h, Side::Right);
    drag(&mut h, from, (16.0, from.1), Modifiers::NONE);
    assert_eq!(rest_cm(size(&h).within), Some([-5.0, 0.0, 0.0]));
    // One written as a group is drawn as an element, with the band and the paddings of a layout.
    let group = element(h.state(), "group");
    select(&mut h, &group);
    let marked = mark(&h, "group").unwrap();
    assert_eq!((marked.gaps.len(), marked.paddings.len()), (1, 4));
    let from = handle(&h, Side::Right);
    drag(&mut h, from, (12.0, from.1), Modifiers::NONE);
    assert_eq!(resized(last(&h)).0, group);
    assert_eq!(rest_cm(size(&h).within), Some([0.0, 2.0, 0.0]));
}

/// A layout only the source sets is neither moved nor sized, nor are its gaps dragged.
#[test]
fn a_layout_set_in_the_source_takes_no_drag() {
    let mut h = measured(SIZED);
    let reversed = layout_key(h.state(), "reversed");
    select(&mut h, &reversed);
    let s = h.state();
    assert!(s.overlay.handles.is_empty());
    let marked = mark(&h, "reversed").unwrap();
    assert!(!marked.spaced && marked.paddings.is_empty());
    let asked = h.state().intents.len();
    // Across the gap between its two shapes, which stand from its end.
    drag(&mut h, (6.5, 15.0), (7.5, 15.0), Modifiers::NONE);
    let new = h.state().intents[asked..].to_vec();
    assert!(
        !new.iter()
            .any(|i| matches!(i, Intent::Gap { .. } | Intent::Move { .. })),
        "{new:?}"
    );
}

/// The second press on a handle asks for the size the layout and the contents make, along what
/// the handle changes.
#[test]
fn a_double_press_on_a_handle_gives_the_size_back_to_the_layout() {
    let mut h = measured(0);
    click(&mut h, (3.0, 2.5));
    let a = element(h.state(), "a");
    let twice = |h: &mut Harness<'static, State>, side: Side| {
        let (x, y) = handle(h, side);
        let p = at(h, x, y);
        h.hover_at(p);
        h.run();
        let asked = h.state().intents.len();
        for count in [1, 2] {
            assert_eq!(h.state().intents.len(), asked, "one press changes nothing");
            h.state_mut().canvas.press_counts([count]);
            h.drag_at(p);
            h.run();
            h.drop_at(p);
            h.run();
        }
    };
    for side in [Side::Right, Side::BottomRight] {
        twice(&mut h, side);
        let key = a.clone();
        assert_eq!(last(&h), Intent::Refit { key, side });
    }
    // One no layout places is left as it is.
    click(&mut h, (22.0, 13.5));
    let asked = h.state().intents.len();
    twice(&mut h, Side::Right);
    assert_eq!(h.state().intents.len(), asked);
}

/// The pointer tells which way what is under it goes, and keeps telling while it is dragged.
#[test]
fn the_pointer_tells_which_way_a_length_goes() {
    let mut h = measured(0);
    click(&mut h, (5.5, 4.5));
    let icon = |h: &mut Harness<'static, State>, (x, y): (f64, f64)| {
        let p = at(h, x, y);
        h.hover_at(p);
        h.step();
        h.output().platform_output.cursor_icon
    };
    let corner = handle(&h, Side::BottomRight);
    let below = handle(&h, Side::Bottom);
    for (at, shape) in [
        ((5.5, 4.0), CursorIcon::ResizeHorizontal),
        (corner, CursorIcon::ResizeNwSe),
        (below, CursorIcon::ResizeVertical),
        ((10.0, 15.0), CursorIcon::Default),
    ] {
        assert_eq!(icon(&mut h, at), shape, "{at:?}");
    }
    let p = at(&h, 5.5, 4.0);
    h.hover_at(p);
    h.run();
    h.drag_at(p);
    h.run();
    assert_eq!(icon(&mut h, (9.0, 9.0)), CursorIcon::ResizeHorizontal);
}

/// Assistive technology reads the gap and each padding as a slider in the unit, and changes them
/// by it.
#[test]
fn the_spacing_is_read_and_changed_as_sliders() {
    let mut h = measured(SIZED);
    let cards = layout_key(h.state(), "cards");
    select(&mut h, &cards);
    let value = |h: &Harness<'static, State>, name: &str| {
        let node = h.get_by_label(name);
        node.accesskit_node().numeric_value().unwrap()
    };
    assert!((value(&h, "Row · gap") - 0.5).abs() < 1e-6);
    assert!((value(&h, "Row · left padding") - 0.25).abs() < 1e-6);
    h.get_by_label("Row · gap").increment_accesskit();
    h.run();
    let gap = |h: &Harness<'static, State>| match last(h) {
        Intent::Gap { layout, axis, gap } => {
            assert_eq!((layout, axis), (cards.clone(), None));
            cm(gap)
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(gap(&h), 1.0);
    h.get_by_label("Row · gap").set_value_accesskit(0.734);
    h.run();
    assert_eq!(gap(&h), 0.73);
    h.get_by_label("Row · top padding").decrement_accesskit();
    h.run();
    let padding = Intent::Padding {
        layout: cards.clone(),
        edge: Some(Edge::Top),
        padding: 0.0,
    };
    assert_eq!(last(&h), padding);
}

/// A handle dragged while the layout of the build drawn is on its way waits for it.
#[test]
fn a_size_let_go_before_the_layout_arrives_is_asked_once_it_does() {
    let mut h = measured(0);
    click(&mut h, (3.0, 2.5));
    let from = handle(&h, Side::Right);
    let (from, to) = (at(&h, from.0, from.1), at(&h, 6.0, 2.5));
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.state_mut().drawn_build = Some(2);
    h.state_mut().layout = h.state().layout.clone().with_build(1);
    h.hover_at(to);
    h.run();
    let asked = h.state().intents.len();
    h.drop_at(to);
    h.run();
    assert_eq!(h.state().intents.len(), asked);
    h.state_mut().layout = h.state().layout.clone().with_build(2);
    h.run();
    assert_eq!(resized(last(&h)).1, [1.0, 1.0, 5.0, 3.0]);
}

/// An element placed free keeps the picture that stretches with its handle.
#[test]
fn an_element_no_layout_places_is_stretched_as_before() {
    let mut h = measured(0);
    click(&mut h, (22.0, 13.5));
    let from = handle(&h, Side::Right);
    let overlay = hold(&mut h, from, (26.0, from.1));
    assert_eq!((overlay.ghosts.len(), overlay.sized), (1, None));
    let s = h.state();
    let drawn = s.canvas.edit.drag.clone();
    assert!(drawn.is_some());
    assert!(s.words.sizes.borrow().is_empty());
}
