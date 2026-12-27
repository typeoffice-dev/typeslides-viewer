//! Several elements selected, as PowerPoint 16.114 shows and changes them: each has its handles,
//! a drag of one's side or corner multiplies the size of all by the same factors, each about its
//! own opposite side, and a drag of its rotation handle turns all by the same angle.

use egui::{Modifiers, Pos2, Vec2, vec2};
use egui_kittest::Harness;
use typecore_canvas::{Answers, End, Handle, Intent, Mode, Side};
use typecore_draw::NodeKey;
use typeslides_render::boxes::edit::ElementFrame;

use crate::harness::{State, dragged, dragged_with, edit_drawing, harness_of, state_of};

/// The slide of the hit deck with a shape turned 30 degrees, a connector and a plain shape.
const HANDLES: usize = 1;
/// The slide of the hit deck whose shapes state locks.
const LOCKS: usize = 2;

/// The slide `index` of the hit deck in edit mode with its elements `picked` selected, counted
/// among those the page draws itself in the order they are drawn.
fn picked<const N: usize>(
    index: usize,
    picked: [usize; N],
) -> (Harness<'static, State>, [NodeKey; N]) {
    let mut h = harness_of(state_of("tests/hits", Mode::Edit, index, true));
    h.run();
    let drawn = edit_drawing(h.state());
    let own: Vec<NodeKey> = drawn
        .boxes()
        .iter()
        .filter(|b| drawn.element(&b.key).is_some_and(|e| e.own_part))
        .map(|b| b.key.clone())
        .collect();
    let keys = picked.map(|i| own[i].clone());
    h.state_mut().canvas.edit.selected = keys.to_vec();
    h.run();
    (h, keys)
}

/// Where the handle `handle` of `key` is drawn.
fn at(h: &Harness<'static, State>, key: &NodeKey, handle: Handle) -> Pos2 {
    let several = &h.state().overlay.several;
    let found = several.iter().find(|(k, x, _)| k == key && *x == handle);
    found.unwrap().2.center()
}

/// The frame of `key` as the slide states it.
fn stated(h: &Harness<'static, State>, key: &NodeKey) -> ElementFrame {
    edit_drawing(h.state()).element(key).unwrap().frame
}

/// The top left corner of `f` as it is turned, in the space it is stated in.
fn corner(f: ElementFrame) -> (f64, f64) {
    let (sin, cos) = f.rotation.to_radians().sin_cos();
    let (x, y) = (-f.width / 2.0, -f.height / 2.0);
    (
        f.x + f.width / 2.0 + x * cos - y * sin,
        f.y + f.height / 2.0 + x * sin + y * cos,
    )
}

/// `by` slide inches as the canvas shows them.
fn inches(h: &Harness<'static, State>, x: f32, y: f32) -> Vec2 {
    vec2(x, y) * 96.0 * h.state().transform.unwrap().scale
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

#[test]
fn each_of_several_elements_shows_its_handles_and_none_its_adjust_handles() {
    let (h, [round, link, dock]) = picked(HANDLES, [3, 4, 5]);
    let overlay = &h.state().overlay;
    assert!(overlay.handles.is_empty() && overlay.group.is_none());
    let of = |key: &NodeKey| -> Vec<Handle> {
        let own = overlay.several.iter().filter(|(k, ..)| k == key);
        own.map(|(_, handle, _)| *handle).collect()
    };
    let mut box_handles: Vec<Handle> = Side::ALL.map(Handle::Resize).to_vec();
    box_handles.push(Handle::Rotate);
    assert_eq!(of(&round), box_handles);
    assert_eq!(of(&dock), box_handles);
    assert_eq!(of(&link), [Handle::End(End::Start), Handle::End(End::End)]);
}

#[test]
fn a_corner_dragged_sizes_every_selected_element_by_the_same_factors() {
    let (mut h, [round, dock]) = picked(HANDLES, [3, 5]);
    let before = [stated(&h, &round), stated(&h, &dock)];
    let from = at(&h, &dock, Handle::Resize(Side::BottomRight));
    let by = inches(&h, 1.0, 0.25);
    // Two inches by one, dragged by one and a quarter: half as wide again, a quarter higher.
    let told = dragged(&mut h, from, by);
    let [Intent::ResizeAll { frames }] = &told[..] else {
        panic!("{told:?}");
    };
    let keys: Vec<&NodeKey> = frames.iter().map(|(k, _)| k).collect();
    assert_eq!(keys, [&round, &dock]);
    for ((_, now), was) in frames.iter().zip(before) {
        assert!(near(now.width, was.width * 1.5), "{now:?} {was:?}");
        assert!(near(now.height, was.height * 1.25), "{now:?} {was:?}");
        assert_eq!(now.rotation, was.rotation);
        let (a, b) = (corner(*now), corner(was));
        assert!(near(a.0, b.0) && near(a.1, b.1), "{a:?} {b:?}");
    }
}

#[test]
fn a_side_dragged_changes_the_one_measure_of_every_selected_element() {
    let (mut h, [round, dock]) = picked(HANDLES, [3, 5]);
    let before = stated(&h, &round);
    let from = at(&h, &dock, Handle::Resize(Side::Right));
    let by = inches(&h, 1.0, 0.0);
    let told = dragged(&mut h, from, by);
    let [Intent::ResizeAll { frames }] = &told[..] else {
        panic!("{told:?}");
    };
    assert!(near(frames[0].1.width, before.width * 1.5), "{frames:?}");
    assert!(near(frames[0].1.height, before.height), "{frames:?}");
}

#[test]
fn a_rotation_handle_dragged_turns_every_selected_element_free_to_turn() {
    let (mut h, [round, dock]) = picked(HANDLES, [3, 5]);
    let from = at(&h, &dock, Handle::Rotate);
    let told = dragged(&mut h, from, vec2(40.0, 0.0));
    let [Intent::Turn { keys, by }] = &told[..] else {
        panic!("{told:?}");
    };
    assert_eq!(*keys, [round, dock]);
    assert!(*by > 0.0 && *by < 90.0, "{by}");

    // Beside a shape locked against rotation the free one turns alone.
    let (mut h, [fixed, aspect]) = picked(LOCKS, [0, 1]);
    let turning = h.state().overlay.several.iter();
    let turning: Vec<&NodeKey> = turning
        .filter(|(_, handle, _)| *handle == Handle::Rotate)
        .map(|(key, ..)| key)
        .collect();
    assert_eq!(turning, [&aspect]);
    let from = at(&h, &aspect, Handle::Rotate);
    let told = dragged(&mut h, from, vec2(40.0, 0.0));
    assert!(
        matches!(&told[..], [Intent::Rotate { key, .. }] if *key == aspect),
        "{told:?} {fixed:?}"
    );
}

/// The frames a drag of the bottom right corner of `key` by `by` inches gives with `modifiers`
/// held, whether it changes one element or several.
fn sized(
    h: &mut Harness<'static, State>,
    key: &NodeKey,
    by: (f32, f32),
    modifiers: Modifiers,
) -> Vec<(NodeKey, ElementFrame)> {
    let corner = Handle::Resize(Side::BottomRight);
    let own = h.state().overlay.handles.iter().find(|(x, _)| *x == corner);
    let from = own.map_or_else(|| at(h, key, corner), |(_, r)| r.center());
    let by = inches(h, by.0, by.1);
    let told = dragged_with(h, from, by, modifiers);
    match &told[..] {
        [Intent::Resize { key, frame }] => vec![(key.clone(), *frame)],
        [Intent::ResizeAll { frames }] => frames.clone(),
        _ => panic!("{told:?}"),
    }
}

#[test]
fn shift_keeps_the_proportions_and_control_the_centre_of_all_that_a_corner_sizes() {
    let (mut h, [round, dock]) = picked(HANDLES, [3, 5]);
    let before = [stated(&h, &round), stated(&h, &dock)];
    // Two inches by one: half as wide again is the larger change, and both sides take it.
    let kept = sized(&mut h, &dock, (1.0, 0.25), Modifiers::SHIFT);
    for ((_, now), was) in kept.iter().zip(before) {
        assert!(near(now.width, was.width * 1.5), "{now:?} {was:?}");
        assert!(near(now.height, was.height * 1.5), "{now:?} {was:?}");
    }
    // Twice the pull, about each one's own centre.
    let centred = sized(&mut h, &dock, (1.0, 0.25), Modifiers::CTRL);
    for ((_, now), was) in centred.iter().zip(before) {
        assert!(near(now.width, was.width * 2.0), "{now:?} {was:?}");
        assert!(near(now.height, was.height * 1.5), "{now:?} {was:?}");
        assert!(near(now.x + now.width / 2.0, was.x + was.width / 2.0));
        assert!(near(now.y + now.height / 2.0, was.y + was.height / 2.0));
    }
}

#[test]
fn a_shape_that_keeps_its_proportions_keeps_them_beside_one_that_does_not() {
    let (mut h, [fixed, aspect]) = picked(LOCKS, [0, 1]);
    let before = [stated(&h, &fixed), stated(&h, &aspect)];
    // Whichever of the two is dragged, the free one takes the pointer's own factors.
    for key in [&fixed, &aspect] {
        let frames = sized(&mut h, key, (1.0, 0.25), Modifiers::NONE);
        let [(_, free), (_, kept)] = &frames[..] else {
            panic!("{frames:?}");
        };
        assert!(near(free.width, before[0].width * 1.5), "{free:?}");
        assert!(near(free.height, before[0].height * 1.25), "{free:?}");
        assert!(near(kept.width, before[1].width * 1.5), "{kept:?}");
        assert!(near(kept.height, before[1].height * 1.5), "{kept:?}");
    }
}

#[test]
fn shift_keeps_the_proportions_of_one_element_alone() {
    let (mut h, [dock]) = picked(HANDLES, [5]);
    let was = stated(&h, &dock);
    let frames = sized(&mut h, &dock, (0.5, 0.5), Modifiers::SHIFT);
    assert!(near(frames[0].1.width, was.width * 1.5), "{frames:?}");
    assert!(near(frames[0].1.height, was.height * 1.5), "{frames:?}");
}
