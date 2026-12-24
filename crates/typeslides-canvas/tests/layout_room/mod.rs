//! What a layout has no room for, marked on the canvas: a label under each item laid out shorter
//! than it is written, or the area its items cover past its end; and a press on a mark, which
//! is told to the owner and leaves the selection as it is.

use egui::epaint::text::MissingGlyphPolicy;
use egui_kittest::kittest::Queryable as _;
use typecore_canvas::{Lack, LayoutStanding, RoomMark};
use typecore_layout::Axis;

use super::layout_select::{layout_key, named};
use super::*;

/// The slides of layouts with no room left and of layouts their items reach past.
const FULL: usize = 4;
const PAST: usize = 5;

/// The marks of the layout at `path` of the slide's layout tree.
fn room(h: &Harness<'static, State>, path: &[usize]) -> Vec<RoomMark> {
    let s = h.state();
    let key = s.layout.at_path(path).unwrap();
    let mark = s.overlay.layouts.iter().find(|m| m.key == *key);
    mark.map(|m| m.room.clone()).unwrap_or_default()
}

/// What each mark of the layout at `path` is about, and what it says.
fn said(h: &Harness<'static, State>, path: &[usize]) -> Vec<(Lack, String)> {
    let marks = room(h, path).into_iter();
    marks.map(|m| (m.lack, m.label.text)).collect()
}

fn hover_at(h: &mut Harness<'static, State>, p: Pos2) {
    h.hover_at(p);
    h.run();
}

/// A press at `from` let go at `to`.
fn press(h: &mut Harness<'static, State>, from: Pos2, to: Pos2) {
    hover_at(h, from);
    h.drag_at(from);
    h.run();
    hover_at(h, to);
    h.drop_at(to);
    h.run();
}

#[test]
fn an_item_smaller_than_it_is_written_is_marked_under_its_end() {
    let mut h = named(FULL);
    // The first shape of the row, 5 cm written and 4 cm laid out, from 1 to 5 cm across.
    click(&mut h, (2.0, 2.0));
    let shape = element(h.state(), "r1");
    let marked = [(Lack::Shrunk(shape.clone()), "smaller".to_string())];
    assert_eq!(said(&h, &[0]), marked);
    let mark = room(&h, &[0]).remove(0);
    let corner = at(&h, 5.0, 4.0);
    assert!((mark.label.rect.right() - corner.x).abs() < 0.5);
    let under = mark.label.rect.top() - corner.y;
    assert!((3.5..4.5).contains(&under), "{under}");
    assert_eq!(mark.past, None);
    // Another shape of the row, and the row itself, mark the same shape.
    click(&mut h, (7.0, 2.0));
    assert_eq!(said(&h, &[0]), marked);
    key(&mut h, Key::Escape);
    assert_eq!(said(&h, &[0]), marked);
    let standing = h.state().overlay.layouts[0].standing;
    assert_eq!(standing, LayoutStanding::Selected);
    // Two in the column, and none in the row that shares its room.
    click(&mut h, (16.0, 2.0));
    let shapes = ["c1", "c2"].map(|k| Lack::Shrunk(element(h.state(), k)));
    assert_eq!(said(&h, &[1]), shapes.map(|k| (k, "smaller".to_string())));
    click(&mut h, (2.0, 10.0));
    assert!(room(&h, &[2]).is_empty());
}

#[test]
fn items_past_their_layout_are_marked_once_for_each_way_they_reach() {
    let mut h = named(PAST);
    let close = |a: egui::Rect, b: egui::Rect| {
        let far = (a.min - b.min).length().max((a.max - b.max).length());
        assert!(far < 0.5, "{a:?} {b:?}");
    };
    // 4, 6 and 4 cm with two gaps are 16 cm in 12: the last shape, which is short of its 6 cm
    // too, has no label of its own.
    click(&mut h, (2.0, 2.0));
    assert_eq!(
        said(&h, &[0]),
        [(Lack::Overflow(Axis::Row), "past 4 cm".to_string())]
    );
    let mark = room(&h, &[0]).remove(0);
    let cm = |h: &Harness<'static, State>, [x, y, width, height]: [f64; 4]| {
        egui::Rect::from_min_max(at(h, x, y), at(h, x + width, y + height))
    };
    let past = mark.past.unwrap();
    close(past, cm(&h, [13.0, 1.0, 4.0, 3.0]));
    assert!((mark.label.rect.right() - past.right()).abs() < 0.5);
    assert!((mark.label.rect.top() - past.bottom()).abs() < 0.5);
    click(&mut h, (2.0, 9.0));
    assert_eq!(
        said(&h, &[1]),
        [
            (Lack::Overflow(Axis::Row), "past 1 cm".to_string()),
            (Lack::Overflow(Axis::Column), "past 1 cm".to_string()),
        ]
    );
    let areas = room(&h, &[1]).into_iter().map(|m| m.past.unwrap());
    let areas: Vec<egui::Rect> = areas.collect();
    close(areas[0], cm(&h, [5.0, 8.0, 1.0, 3.0]));
    close(areas[1], cm(&h, [1.0, 11.0, 4.0, 1.0]));
}

/// The label stands outside the layout: the pointer on its way there keeps the layout marked,
/// and resting on it says what the item is short of.
#[test]
fn the_pointer_on_a_label_reads_how_short_the_item_is() {
    let mut h = named(FULL);
    // The fonts egui carries have no arrow.
    h.ctx.set_missing_glyph_policy(MissingGlyphPolicy::Tofu);
    let on = at(&h, 2.0, 2.0);
    hover_at(&mut h, on);
    let label = room(&h, &[0]).remove(0).label.rect;
    assert_eq!(h.state().overlay.room_note, None);
    // Just under the shape, and so under the row, on the way to the label.
    hover_at(&mut h, label.center_top() - vec2(0.0, 2.0));
    assert_eq!(room(&h, &[0]).len(), 1);
    hover_at(&mut h, label.center());
    let (note, lines) = h.state().overlay.room_note.clone().unwrap();
    assert_eq!(lines, ["smaller · 5 cm → 4 cm"]);
    assert!(note.top() > label.bottom());
    let away = at(&h, 30.0, 17.0);
    hover_at(&mut h, away);
    assert!(h.state().overlay.layouts.is_empty());
}

#[test]
fn a_press_on_a_mark_is_told_and_changes_no_selection() {
    let mut h = named(PAST);
    click(&mut h, (2.0, 2.0));
    let selected = h.state().canvas.edit.selected.clone();
    let asked = h.state().intents.len();
    let label = room(&h, &[0]).remove(0).label.rect;
    // Let go beside the mark, it is no press on it.
    let beside = at(&h, 30.0, 17.0);
    press(&mut h, label.center(), beside);
    assert!(h.state().rooms.is_empty());
    press(&mut h, label.center(), label.center());
    let told = h.state().rooms.clone();
    let [told] = told.as_slice() else {
        panic!("{told:?}");
    };
    assert_eq!(told.layout, layout_key(h.state(), "long"));
    assert_eq!(told.lack, Lack::Overflow(Axis::Row));
    assert_eq!(told.at, label);
    assert_eq!(h.state().canvas.edit.selected, selected);
    assert_eq!(h.state().intents.len(), asked);
    // To assistive technology the mark is a button.
    h.get_by_label("past 4 cm").click_accesskit();
    h.run();
    assert_eq!(h.state().rooms.len(), 2);
    assert_eq!(h.state().canvas.edit.selected, selected);
    // The menu press selects the layout, as on its name tag.
    let p = label.center();
    hover_at(&mut h, p);
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: p,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    assert_eq!(
        last(&h),
        Intent::Select(vec![layout_key(h.state(), "long")])
    );
}

/// While an item is dragged its layout is not marked: the drop lays it out anew.
#[test]
fn a_drag_takes_the_marks_away() {
    let mut h = named(FULL);
    click(&mut h, (2.0, 2.0));
    assert_eq!(room(&h, &[0]).len(), 1);
    let held = drag(&mut h, (2.0, 2.0), (3.0, 2.5), Modifiers::NONE);
    assert!(!held.layouts.is_empty());
    assert!(held.layouts.iter().all(|m| m.room.is_empty()));
}
