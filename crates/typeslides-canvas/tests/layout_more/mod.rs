//! The button at the end of a layout whose items are all calls of one component: it shows while
//! the pointer is at the end of the last item or on the way to it, and a press on it is told to
//! the owner with the layout and leaves the selection as it is.

use std::slice;

use egui_kittest::kittest::Queryable as _;
use typecore_canvas::MoreMark;

use super::layout_select::{layout_key, mark};
use super::layout_size::measured;
use super::*;

/// The canvas of the first slide, the items of `alike` told to be calls of one component.
fn alike(alike: &[&str]) -> Harness<'static, State> {
    let mut h = measured(0);
    let s = h.state_mut();
    let named = |key: &&str| (layout_key(s, key), "Card".to_owned());
    let components = alike.iter().map(named).collect();
    s.layout = s.layout.clone().with_components(components);
    h.run();
    h
}

fn more(h: &Harness<'static, State>, key: &str) -> Option<MoreMark> {
    mark(h, key).and_then(|mark| mark.more)
}

fn hover(h: &mut Harness<'static, State>, p: Pos2) {
    h.hover_at(p);
    h.run();
}

#[test]
fn the_end_of_a_row_of_like_items_shows_a_button_past_it() {
    let mut h = alike(&["row"]);
    // The last item stands from 11 to 15 cm.
    let end = at(&h, 14.9, 2.5);
    hover(&mut h, end);
    let button = more(&h, "row").expect("the row takes one more");
    assert!(button.over);
    assert_eq!(button.tip, "one more Card");
    let past = button.rect.left() - at(&h, 15.0, 2.5).x;
    assert!((7.5..8.5).contains(&past), "{past}");
    // It stays on the way to it and on it, where the pointer reads what it does.
    for p in [
        Pos2::new(button.rect.left() - 2.0, end.y),
        button.rect.center(),
    ] {
        hover(&mut h, p);
        assert_eq!(more(&h, "row").as_ref(), Some(&button), "{p:?}");
    }
    // Over the first item the row is marked and the button is not drawn.
    let first = at(&h, 3.0, 2.5);
    hover(&mut h, first);
    assert!(more(&h, "row").is_some_and(|button| !button.over));
}

#[test]
fn a_press_on_the_button_names_the_layout_and_selects_nothing() {
    let mut h = alike(&["row"]);
    let end = at(&h, 14.9, 2.5);
    hover(&mut h, end);
    let button = more(&h, "row").unwrap().rect.center();
    hover(&mut h, button);
    h.drag_at(button);
    h.run();
    assert!(h.state().more.is_empty(), "it is told when let go");
    h.drop_at(button);
    h.run();
    let row = layout_key(h.state(), "row");
    assert_eq!(h.state().more, slice::from_ref(&row));
    assert!(h.state().canvas.edit.selected.is_empty());
    assert!(h.state().intents.is_empty(), "{:?}", h.state().intents);

    // Let go beside it, nothing is asked.
    hover(&mut h, button);
    h.drag_at(button);
    h.run();
    let away = at(&h, 20.0, 5.0);
    hover(&mut h, away);
    h.drop_at(away);
    h.run();
    assert_eq!(h.state().more, slice::from_ref(&row));

    // Assistive technology presses it by its name.
    hover(&mut h, end);
    h.get_by_label("one more Card").click_accesskit();
    h.run();
    assert_eq!(h.state().more, [row.clone(), row]);
}

#[test]
fn a_layout_of_other_items_has_no_button() {
    let mut h = alike(&["grid"]);
    let end = at(&h, 14.9, 2.5);
    hover(&mut h, end);
    assert!(mark(&h, "row").is_some());
    assert_eq!(more(&h, "row"), None);
}
