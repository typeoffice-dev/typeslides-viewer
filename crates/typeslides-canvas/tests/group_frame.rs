//! The frame of a group, as PowerPoint 16.114 shows and takes it: it stands off the group's box
//! by the same distance on the screen at every zoom, stays with its own handles while members of
//! the group are selected, and a press on it selects the group and drags it.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use egui_kittest::Harness;
use typecore_canvas::{
    Answers, FrameHold, GROUP_GAP, GroupFrame, Handle, Intent, Mode, Side, Zoom,
};
use typecore_draw::NodeKey;

use crate::harness::{
    State, click, dragged, edit_drawing, frame_of, harness_of, off_words, state_of,
};

/// The slide of the hit deck that holds groups inside groups.
const NESTED: usize = 3;

/// The nested slide in edit mode, and its first five elements: a shape, a group and in it a
/// shape, a group and that group's first shape.
fn nested() -> (Harness<'static, State>, [NodeKey; 5]) {
    let mut h = harness_of(state_of("tests/hits", Mode::Edit, NESTED, true));
    h.run();
    let drawn = edit_drawing(h.state());
    let own: Vec<NodeKey> = drawn
        .boxes()
        .iter()
        .filter(|b| drawn.element(&b.key).is_some_and(|e| e.own_part))
        .take(5)
        .map(|b| b.key.clone())
        .collect();
    (h, own.try_into().unwrap())
}

/// Selects `keys` and hands back the frame the canvas shows then.
fn shown(h: &mut Harness<'static, State>, keys: &[&NodeKey]) -> Option<GroupFrame> {
    h.state_mut().canvas.edit.selected = keys.iter().map(|k| (*k).clone()).collect();
    h.run();
    h.state().overlay.group.clone()
}

/// A place on the frame's top line away from its handles.
fn on_line(frame: &GroupFrame) -> Pos2 {
    frame.outline[0].lerp(frame.outline[1], 0.2)
}

#[test]
fn a_groups_frame_shows_while_members_of_it_alone_are_selected() {
    let (mut h, [alpha, outer, outer1, inner, inner1]) = nested();
    let alone = shown(&mut h, &[&outer]).unwrap();
    assert!(alone.selected && alone.handles.is_empty());
    assert_eq!(h.state().overlay.handles.len(), 9);
    assert_eq!(h.state().overlay.outlines, [alone.outline]);

    // The same frame beside one member, a member of the group inside, and two of them.
    let member = shown(&mut h, &[&outer1]).unwrap();
    assert_eq!((&member.key, member.outline), (&outer, alone.outline));
    assert!(!member.selected);
    assert_eq!(
        (member.handles.len(), h.state().overlay.handles.len()),
        (9, 9)
    );
    assert_eq!(shown(&mut h, &[&inner1]), Some(member.clone()));
    assert_eq!(shown(&mut h, &[&outer1, &inner1]), Some(member));

    assert_eq!(shown(&mut h, &[&alpha]), None);
    assert_eq!(shown(&mut h, &[&alpha, &outer]), None);
    assert_eq!(shown(&mut h, &[]), None);
    // The group inside selected by a list of the elements has a frame of its own.
    assert_eq!(shown(&mut h, &[&inner]).map(|f| f.key), Some(inner));
}

#[test]
fn a_groups_frame_stands_off_its_box_by_the_same_distance_at_every_zoom() {
    let (mut h, [_, outer, ..]) = nested();
    for zoom in [Zoom::Fit, Zoom::Scale(1.0), Zoom::Scale(2.0)] {
        h.state_mut().canvas.zoom = zoom;
        h.run();
        let frame = shown(&mut h, &[&outer]).unwrap();
        let t = h.state().transform.unwrap();
        let held = t.rect_to_screen(frame_of(h.state(), &outer));
        let gap = GROUP_GAP as f32;
        let (first, last) = (frame.outline[0], frame.outline[2]);
        assert!(
            (first - (held.min - vec2(gap, gap))).length() < 0.05,
            "{first:?} {held:?}"
        );
        assert!(
            (last - (held.max + vec2(gap, gap))).length() < 0.05,
            "{last:?} {held:?}"
        );
    }
}

#[test]
fn a_press_on_the_frame_takes_the_group_in_the_place_of_its_member() {
    let (mut h, [_, outer, outer1, ..]) = nested();
    let picked = Intent::Select(vec![outer.clone()]);

    let frame = shown(&mut h, &[&outer1]).unwrap();
    assert_eq!(frame.hold_at(on_line(&frame)), Some(FrameHold::Line));
    let moved = dragged(&mut h, on_line(&frame), vec2(20.0, 30.0));
    assert_eq!(moved.first(), Some(&picked));
    assert!(
        matches!(&moved[1..], [Intent::Move { keys, .. }] if *keys == [outer.clone()]),
        "{moved:?}"
    );

    let frame = shown(&mut h, &[&outer1]).unwrap();
    let corner = frame.outline[2];
    assert_eq!(
        frame.hold_at(corner),
        Some(FrameHold::Handle(Handle::Resize(Side::BottomRight)))
    );
    let resized = dragged(&mut h, corner, vec2(20.0, 30.0));
    assert_eq!(resized.first(), Some(&picked));
    assert!(
        matches!(&resized[1..], [Intent::Resize { key, .. }] if *key == outer),
        "{resized:?}"
    );

    // The group selected itself is dragged by its line too.
    let frame = shown(&mut h, &[&outer]).unwrap();
    let again = dragged(&mut h, on_line(&frame), vec2(20.0, 30.0));
    assert!(
        matches!(&again[..], [Intent::Move { keys, .. }] if *keys == [outer.clone()]),
        "{again:?}"
    );
}

#[test]
fn a_dragged_corner_of_a_group_goes_to_the_pointer_and_a_shaken_press_leaves_it() {
    let (mut h, [_, outer, ..]) = nested();
    let frame = shown(&mut h, &[&outer]).unwrap();
    let was = edit_drawing(h.state()).element(&outer).unwrap().frame;
    // The handle stands off the corner by the gap: the corner takes the gap as well.
    let told = dragged(&mut h, frame.outline[2], vec2(20.0, 30.0));
    let [
        Intent::Resize {
            key, frame: now, ..
        },
    ] = &told[..]
    else {
        panic!("{told:?}");
    };
    let scale = f64::from(h.state().transform.unwrap().scale);
    assert_eq!(*key, outer);
    let grown = [(now.width, was.width, 20.0), (now.height, was.height, 30.0)];
    for (now, was, by) in grown {
        let to = was + (GROUP_GAP + by) / scale;
        assert!((now - to).abs() < 0.05, "{now} {to}");
    }

    let told = dragged(&mut h, frame.outline[2], vec2(2.0, 2.0));
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn a_shift_press_outside_a_group_puts_the_group_in_the_place_of_its_members() {
    let (mut h, [alpha, outer, outer1, _, inner1]) = nested();
    shown(&mut h, &[&outer1]);
    let at = off_words(h.state(), &inner1);
    click(&mut h, at, Modifiers::SHIFT);
    assert_eq!(h.state().canvas.edit.selected, [outer1, inner1]);
    let at = off_words(h.state(), &alpha);
    click(&mut h, at, Modifiers::SHIFT);
    assert_eq!(h.state().canvas.edit.selected, [outer, alpha]);
}

/// A rectangle drawn from `from` by `by`, ⇧ held from the press to the release.
fn drawn_with_shift(h: &mut Harness<'static, State>, from: Pos2, by: Vec2) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::SHIFT,
    };
    h.hover_at(from);
    h.run();
    h.event_modifiers(button(from, true), Modifiers::SHIFT);
    h.run();
    h.hover_at(from + by);
    h.run();
    h.event_modifiers(button(from + by, false), Modifiers::SHIFT);
    h.run();
}

#[test]
fn a_rectangle_drawn_with_shift_puts_the_group_in_the_place_of_its_members() {
    let (mut h, [alpha, outer, outer1, ..]) = nested();
    let t = h.state().transform.unwrap();
    let held = t.rect_to_screen(frame_of(h.state(), &alpha));
    let around = |held: Rect| (held.min - vec2(6.0, 6.0), held.size() + vec2(12.0, 12.0));

    shown(&mut h, &[&outer1]);
    let (from, by) = around(held);
    drawn_with_shift(&mut h, from, by);
    assert_eq!(
        h.state().canvas.edit.selected,
        [outer.clone(), alpha.clone()]
    );

    // A rectangle around the whole group takes the group for its member as well.
    let t = h.state().transform.unwrap();
    let held = t.rect_to_screen(frame_of(h.state(), &outer));
    shown(&mut h, &[&alpha]);
    let (from, by) = around(held);
    drawn_with_shift(&mut h, from, by);
    assert_eq!(h.state().canvas.edit.selected, [alpha, outer]);
}
