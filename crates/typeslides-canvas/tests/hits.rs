//! Edit mode's presses over a built deck laid out as PowerPoint 16.114 was read clicking among
//! shapes (typeslides-builder `testing/powerpoint-probes/screen-readings`, readings 4, 5 and
//! 7), at the reading's 83 screen points an inch: what one press selects among overlapping
//! shapes and near lines, a group's two levels, the handles of a turned shape and of a
//! connector, and that a drawing made for edit mode draws what view mode draws.

use std::path::Path;
use std::slice;

use crate::common;

use common::app_fonts;
use egui::{Modifiers, pos2};
use typecore_canvas::Answers;
use typecore_canvas::{Attach, Dragged, EditState, Intent, Overlay};
use typecore_canvas::{End, Handle, PageTransform, Side};
use typecore_draw::{NodeKey, Point};
use typecore_session::Session;
use typeslides_canvas::{DeckFonts, SlideCache};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

/// Screen points a slide px at the reading's zoom: 83 screen points an inch, 96 px an inch.
const SCALE: f64 = 83.0 / 96.0;

/// A slide px an inch.
const INCH: f64 = 96.0;

fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hits");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let s = Session::view_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    s
}

fn key(k: &str) -> NodeKey {
    NodeKey::new(k).unwrap()
}

/// The keys of the elements drawn on the slide itself, in drawing order: the order the hit
/// deck's slides write them in.
fn element_keys(drawn: &typeslides_canvas::DrawnSlide) -> Vec<NodeKey> {
    drawn
        .elements()
        .iter()
        .filter(|e| e.key == e.top && e.own_part)
        .map(|e| key(&e.key))
        .collect()
}

/// The transform the reading's zoom places a slide with, its top left at the screen's.
fn transform() -> PageTransform {
    PageTransform {
        origin: pos2(0.0, 0.0),
        scale: SCALE as f32,
    }
}

/// One press at the slide point `at` from a fresh state with `selected` selected, and what
/// it leaves selected and whose words it enters.
fn press_from(
    drawn: &dyn Answers,
    selected: &[NodeKey],
    at: (f64, f64),
) -> (Vec<NodeKey>, Option<NodeKey>, EditState) {
    let mut s = EditState {
        selected: selected.to_vec(),
        ..EditState::default()
    };
    let target = drawn.target(at.0, at.1, SCALE);
    s.press(drawn, target, at, None, Modifiers::NONE);
    s.release(drawn, at, SCALE, false);
    let words = s.editing.as_ref().map(|w| w.key.clone());
    (s.selected.clone(), words, s)
}

#[test]
fn one_press_among_overlapping_shapes_selects_what_powerpoint_selects() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, s.files(), s.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let drawn = SlideCache::default().drawn(deck, 0, &options).unwrap();
    let [filled, nofill, textonly] = element_keys(&drawn).try_into().unwrap();
    let pt = |screen: f64| screen / SCALE;
    let inch = |x: f64, y: f64| (x * INCH, y * INCH);
    let none: Vec<NodeKey> = Vec::new();
    // Reading 4's table, one row a press from no selection.
    let rows: Vec<(&str, (f64, f64), &[NodeKey])> = vec![
        (
            "inside Filled only",
            inch(3.0, 2.0),
            slice::from_ref(&filled),
        ),
        (
            "inside Filled, under NoFill's empty interior",
            inch(4.5, 3.0),
            slice::from_ref(&filled),
        ),
        (
            "NoFill's empty interior, nothing below",
            inch(7.0, 3.0),
            &none,
        ),
        (
            "TextOnly empty area, above Filled and NoFill",
            inch(5.9, 4.3),
            slice::from_ref(&textonly),
        ),
        (
            "TextOnly empty area, above NoFill's interior",
            inch(7.0, 5.0),
            slice::from_ref(&textonly),
        ),
        (
            "TextOnly empty area, nothing below",
            inch(9.0, 5.0),
            slice::from_ref(&textonly),
        ),
        (
            "on NoFill's right edge line",
            inch(8.0, 3.0),
            slice::from_ref(&nofill),
        ),
    ];
    for (row, at, expected) in rows {
        let (selected, words, _) = press_from(&*drawn, &[], at);
        assert_eq!(selected, expected, "{row}");
        assert_eq!(words, None, "{row}: as a shape");
    }
    // Near the lines, in screen points from the edge's centre line.
    let right = 8.0 * INCH;
    let left = 2.0 * INCH;
    for (offset, hit) in [
        (3.0, true),
        (6.0, true),
        (8.0, true),
        (10.0, false),
        (12.0, false),
        (16.0, false),
        (24.0, false),
        (-4.0, true),
        (-8.0, true),
        (-12.0, false),
        (-16.0, false),
    ] {
        let (selected, _, _) = press_from(&*drawn, &[], (right + pt(offset), 3.0 * INCH));
        let expected = if hit { vec![nofill.clone()] } else { vec![] };
        assert_eq!(selected, expected, "NoFill's 3 pt right edge {offset:+} pt");
    }
    for (offset, hit) in [
        (-3.0, true),
        (-6.0, true),
        (-8.0, false),
        (-10.0, false),
        (-12.0, false),
        (-16.0, false),
        (-24.0, false),
    ] {
        let (selected, _, _) = press_from(&*drawn, &[], (left + pt(offset), 2.0 * INCH));
        let expected = if hit { vec![filled.clone()] } else { vec![] };
        assert_eq!(selected, expected, "Filled's 1 pt left edge {offset:+} pt");
    }
}

#[test]
fn a_press_on_a_drawn_character_enters_the_words_with_the_caret_there() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, s.files(), s.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let drawn = SlideCache::default().drawn(deck, 0, &options).unwrap();
    let textonly = element_keys(&drawn)[2].clone();
    // The right half of 「e」, the second character: the caret goes after it, PowerPoint's
    // offset 3 counted from 1.
    let e = drawn
        .text()
        .char_boxes()
        .into_iter()
        .find(|c| c.key == textonly.as_str() && c.char.offset == 1)
        .unwrap();
    let at = (
        e.rect.x + e.rect.width * 0.75,
        e.rect.y + e.rect.height / 2.0,
    );
    let (selected, words, state) = press_from(&*drawn, &[], at);
    assert_eq!(selected, slice::from_ref(&textonly));
    assert_eq!(words, Some(textonly.clone()), "a glyph enters the words");
    let w = state.editing.unwrap();
    assert_eq!((w.cursor.pos.paragraph, w.cursor.pos.offset), (0, 2));
    assert!(w.selection().is_empty());
    // The caret drawn is the body's caret at that place, carried onto the screen.
    let t = transform();
    let kept = EditState {
        selected: vec![textonly.clone()],
        editing: Some(w.clone()),
        ..EditState::default()
    };
    let overlay = Overlay::of(&kept, &*drawn, &t, drawn.size(), None);
    let caret = drawn
        .body(&textonly, None)
        .unwrap()
        .caret(w.cursor.pos)
        .unwrap();
    assert_eq!(
        overlay.caret,
        Some([
            t.to_screen(caret.from.x, caret.from.y),
            t.to_screen(caret.to.x, caret.to.y)
        ])
    );
    assert!(overlay.handles.is_empty(), "no handles in words");
}

#[test]
fn the_first_press_on_a_group_member_selects_the_group_and_the_second_the_member() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, s.files(), s.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let drawn = SlideCache::default().drawn(deck, 1, &options).unwrap();
    let pair = element_keys(&drawn)[0].clone();
    let member1 = drawn
        .elements()
        .iter()
        .find(|e| e.top == pair.as_str() && e.key != e.top)
        .map(|e| key(&e.key))
        .unwrap();
    // Member1's centre: 1.75 in across, 2 in down.
    let at = (1.75 * INCH, 2.0 * INCH);
    let (first, _, _) = press_from(&*drawn, &[], at);
    assert_eq!(
        first,
        slice::from_ref(&pair),
        "the first press takes the group"
    );
    let (second, _, _) = press_from(&*drawn, &first, at);
    assert_eq!(second, [member1], "the second the member");
}

/// The slide with handles drawn for edit mode, with its element keys: the group, the turned
/// rounded rectangle, the connector and the shape it attaches to.
fn handles_slide(s: &Session) -> (std::sync::Arc<typeslides_canvas::DrawnSlide>, [NodeKey; 4]) {
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, s.files(), s.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let drawn = SlideCache::default().drawn(deck, 1, &options).unwrap();
    let keys = element_keys(&drawn).try_into().unwrap();
    (drawn, keys)
}

/// Presses the handle drawn at the slide point `from` of the one element selected, `key`, and
/// drags it to `to`: what the drag shows there and the edit it hands back.
fn drag_handle(
    drawn: &dyn Answers,
    key: &NodeKey,
    from: Point,
    to: (f64, f64),
    snap: bool,
) -> (Handle, Option<Dragged>, Option<Intent>) {
    let mut s = EditState {
        selected: vec![key.clone()],
        ..EditState::default()
    };
    let t = transform();
    let overlay = Overlay::of(&s, drawn, &t, (1280.0, 720.0), None);
    let handle = overlay
        .handle_at(t.to_screen(from.x, from.y))
        .expect("a handle drawn there");
    let at = (from.x, from.y);
    let target = drawn.target(at.0, at.1, SCALE);
    s.press(drawn, target, at, Some(handle), Modifiers::NONE);
    let dragged = s.dragged(drawn, to, SCALE, snap);
    let intent = s.release(drawn, to, SCALE, snap);
    (handle, dragged, intent)
}

#[test]
fn an_adjust_handle_dragged_past_its_range_holds_its_value_at_the_end() {
    let s = session();
    let (drawn, [_, round, _, _]) = handles_slide(&s);
    let e = drawn.element(&round).unwrap();
    let handle = e.adjust_handles()[0].at;
    // Far along the turned top edge past its end, as reading 5 dragged it to 9.5 in.
    let [tl, tr, ..] = e.corners();
    let past = (tl.x + (tr.x - tl.x) * 3.0, tl.y + (tr.y - tl.y) * 3.0);
    let (h, dragged, intent) = drag_handle(&*drawn, &round, handle, past, false);
    assert_eq!(h, Handle::Adjust(0));
    match intent {
        Some(Intent::Adjust { key, values }) => {
            assert_eq!(key, round);
            assert_eq!(values.get("adj"), Some(&50_000.0), "{values:?}");
        }
        other => panic!("{other:?}"),
    }
    // The handle is drawn where the held value puts it: half the shorter side along the top
    // edge, from its left end.
    let Some(Dragged::Adjust { at, .. }) = dragged else {
        panic!("{dragged:?}")
    };
    let along = e.frame.height / 2.0 / e.frame.width;
    let held = (tl.x + (tr.x - tl.x) * along, tl.y + (tr.y - tl.y) * along);
    assert!(
        (at.x - held.0).abs() < 1e-6 && (at.y - held.1).abs() < 1e-6,
        "{at:?} {held:?}"
    );
}

#[test]
fn the_rotation_handle_turns_by_the_angle_swept_about_the_centre() {
    let s = session();
    let (drawn, [_, round, _, _]) = handles_slide(&s);
    let e = drawn.element(&round).unwrap();
    let (_, tip) = e.rotation_handle(typecore_canvas::ROTATION_REACH / SCALE);
    let c = e.centre();
    // A quarter turn clockwise about the centre: (x, y) from the centre goes to (-y, x).
    let (dx, dy) = (tip.x - c.x, tip.y - c.y);
    let to = (c.x - dy, c.y + dx);
    let (h, dragged, intent) = drag_handle(&*drawn, &round, tip, to, false);
    assert_eq!(h, Handle::Rotate);
    match intent {
        Some(Intent::Rotate { rotation, .. }) => {
            assert!((rotation - 120.0).abs() < 1e-6, "{rotation}")
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(dragged, Some(Dragged::Maps(m)) if m.len() == 1));
    // A little short of the quarter, ⇧ keeps whole steps of 15 degrees.
    let short = (c.x - dy * 0.9 + dx * 0.1, c.y + dx * 0.9 + dy * 0.1);
    let (_, _, snapped) = drag_handle(&*drawn, &round, tip, short, true);
    assert!(
        matches!(snapped, Some(Intent::Rotate { rotation, .. }) if rotation % 15.0 == 0.0),
        "{snapped:?}"
    );
}

#[test]
fn a_side_of_a_turned_box_resizes_it_in_its_own_axes_and_the_opposite_side_stays() {
    let s = session();
    let (drawn, [_, round, _, _]) = handles_slide(&s);
    let e = drawn.element(&round).unwrap().clone();
    let [tl, tr, br, bl] = e.corners();
    let right = Point::new((tr.x + br.x) / 2.0, (tr.y + br.y) / 2.0);
    // 40 px outward along the turned width.
    let w = libm::hypot(tr.x - tl.x, tr.y - tl.y);
    let (ux, uy) = ((tr.x - tl.x) / w, (tr.y - tl.y) / w);
    let to = (right.x + ux * 40.0, right.y + uy * 40.0);
    let (h, _, intent) = drag_handle(&*drawn, &round, right, to, false);
    assert_eq!(h, Handle::Resize(Side::Right));
    let Some(Intent::Resize { key, frame }) = intent else {
        panic!("{intent:?}")
    };
    assert_eq!(key, round);
    assert!(
        (frame.width - (e.frame.width + 40.0)).abs() < 1e-6,
        "{frame:?}"
    );
    assert!((frame.height - e.frame.height).abs() < 1e-6);
    assert_eq!(frame.rotation, e.frame.rotation);
    let mut resized = e.clone();
    resized.frame = frame;
    let [ntl, _, _, nbl] = resized.corners();
    for (a, b) in [(tl, ntl), (bl, nbl)] {
        assert!(
            (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6,
            "the left side stays: {a:?} {b:?}"
        );
    }
}

#[test]
fn a_connector_end_attaches_to_the_connection_site_near_it_or_stays_where_it_is_left() {
    let s = session();
    let (drawn, [_, _, link, dock]) = handles_slide(&s);
    // A press on the 1 pt connector selects it.
    let (selected, _, _) = press_from(&*drawn, &[], (2.0 * INCH, 5.0 * INCH));
    assert_eq!(selected, slice::from_ref(&link));
    let end = Point::new(4.0 * INCH, 5.0 * INCH);
    // The dock's left site is the middle of its left side, at 5 in across and 5 in down.
    let near = (5.0 * INCH + 3.0, 5.0 * INCH + 2.0);
    let (h, dragged, intent) = drag_handle(&*drawn, &link, end, near, false);
    assert_eq!(h, Handle::End(End::End));
    assert_eq!(
        intent,
        Some(Intent::Connect {
            key: link.clone(),
            end: End::End,
            to: Attach::Site {
                key: dock.clone(),
                index: 1
            }
        })
    );
    let Some(Dragged::End {
        fixed, to, sites, ..
    }) = dragged
    else {
        panic!("{dragged:?}")
    };
    assert_eq!((fixed.x, fixed.y), (INCH, 5.0 * INCH), "the start stays");
    assert_eq!((to.x, to.y), (5.0 * INCH, 5.0 * INCH), "on the site");
    assert_eq!(sites.len(), 4, "the rectangle's four sites");
    let free = (8.0 * INCH, 6.5 * INCH);
    let (_, _, intent) = drag_handle(&*drawn, &link, end, free, false);
    assert_eq!(
        intent,
        Some(Intent::Connect {
            key: link,
            end: End::End,
            to: Attach::Point {
                x: free.0,
                y: free.1
            }
        })
    );
}

#[test]
fn every_element_edit_mode_records_has_a_box_and_its_drawing_is_view_modes() {
    for deck_folder in ["tests/hits", "tests/deck"] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(deck_folder);
        let files = typeslides_doc::read_folder(&root).unwrap();
        let s = Session::view_files(files, ENTRY, Some(app_fonts()));
        let deck = &DeckModel::of(s.built().unwrap()).deck;
        let fonts = DeckFonts::new(deck, s.files(), s.fonts()).unwrap();
        for index in 0..deck.slides.len() {
            let view = SlideCache::default()
                .drawn(deck, index, &fonts.options())
                .unwrap();
            let edit = SlideCache::default()
                .drawn(
                    deck,
                    index,
                    &RenderOptions {
                        edit_geometry: true,
                        ..fonts.options()
                    },
                )
                .unwrap();
            assert_eq!(
                edit.rendered.list, view.rendered.list,
                "{deck_folder} slide {index}"
            );
            assert!(!edit.elements().is_empty(), "{deck_folder} slide {index}");
            for e in edit.elements().iter().filter(|e| e.own_part) {
                assert!(
                    edit.boxes.iter().any(|b| b.key.as_str() == e.key),
                    "{deck_folder} slide {index}: {} has no box",
                    e.key
                );
            }
        }
    }
}

#[test]
fn a_drawing_for_edit_mode_serves_view_mode_and_not_the_other_way() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, s.files(), s.fonts()).unwrap();
    let edit = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let mut cache = SlideCache::default();
    cache.drawn(deck, 0, &fonts.options()).unwrap();
    assert!(
        cache.drawn(deck, 0, &edit).unwrap().edit,
        "drawn again for edit mode"
    );
    cache.drawn(deck, 0, &fonts.options()).unwrap();
    cache.drawn(deck, 0, &edit).unwrap();
    assert_eq!(cache.work().drawn, 2, "view, then edit; the rest reused");
}
