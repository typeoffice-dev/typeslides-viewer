//! Crop mode over a built deck, as PowerPoint 16.114 was measured cropping a picture: what a
//! drag of each handle and of the picture asks for, how the mode ends, that the edits are asked
//! for one at a time, and that the canvas draws a crop before it is built as the build of it
//! draws it, with the parts cut off in grey while the mode is on.

use crate::screen;

use std::sync::Arc;

use egui::{Key, Modifiers, pos2, vec2};
use egui_kittest::Harness;
use screen::{SCREEN_LEVELS, Screen, app, deck_files, differing, screen};
use typecore_canvas::{
    Answers, Cropped, Drag, EditState, Handle, Intent, Overlay, PageTransform, Settled, Side, Zoom,
};
use typecore_doc::Files;
use typecore_draw::NodeKey;
use typecore_image::corrections::encode_png;
use typecore_render::boxes::edit::{ElementFrame, ElementGeometry};
use typecore_render::boxes::shape_edit::CropRect;
use typecore_session::Session;
use typeslides_canvas::{DeckFonts, DrawnSlide, SlideCache};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

const FILE: &str = "slides/bodies.tsx";

/// The picture's frame: 384 by 192 slide px at (192, 96).
const FRAME: &str = r#"x: "2in", y: "1in", width: "4in", height: "2in""#;
/// Its crop. The whole picture is 640 by 256 slide px at (128, 44.8).
const CROP: &str = r#"left: "10%", top: "20%", right: "30%", bottom: "5%""#;

/// The size of the picture's file, and its one colour.
const SIZE: (u32, u32) = (100, 40);
const COLOUR: [u8; 4] = [30, 120, 220, 255];

/// The deck with two pictures alone on its first slide: one in `frame` with `crop`, and one
/// uncropped away from it.
fn files(frame: &str, crop: &str) -> Files {
    let mut files = deck_files();
    let (w, h) = SIZE;
    let rgba: Vec<u8> = (0..w * h).flat_map(|_| COLOUR).collect();
    files.insert(
        "img/p.png".into(),
        encode_png(w, h, &rgba).expect("the picture encodes"),
    );
    let slide = format!(
        r#"import {{ Picture, Slide }} from "@typeslides/components";

export default function Pictures() {{
  return (
    <Slide layout="blank" key="bodies">
      <Picture key="photo" src="img/p.png" crop={{{{ {crop} }}}} frame={{{{ {frame} }}}} />
      <Picture key="other" src="img/p.png"
               frame={{{{ x: "10.2in", y: "5in", width: "2in", height: "1in" }}}} />
    </Slide>
  );
}}
"#
    );
    files.insert(FILE.into(), slide.into_bytes());
    files
}

/// The slide drawn for edit mode, and the keys of its two pictures.
fn drawn(frame: &str, crop: &str) -> (Arc<DrawnSlide>, [NodeKey; 2]) {
    let session = Session::view_files(files(frame, crop), ENTRY, Some(app()));
    assert!(session.problem().is_none(), "{:?}", session.problem());
    let deck = &DeckModel::of(session.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let slide = SlideCache::default().drawn(deck, 0, &options).unwrap();
    let keys = pictures(&*slide);
    (slide, keys)
}

fn pictures(slide: &dyn Answers) -> [NodeKey; 2] {
    let keys: Vec<NodeKey> = slide
        .elements()
        .iter()
        .filter(|e| e.own_part)
        .map(|e| NodeKey::new(e.key.as_str()).unwrap())
        .collect();
    keys.try_into().expect("two pictures")
}

/// Edit mode with the element `key` selected and crop mode on.
fn cropping(key: &NodeKey) -> EditState {
    let mut s = EditState {
        selected: vec![key.clone()],
        ..EditState::default()
    };
    s.start_crop();
    assert!(s.crops());
    s
}

/// A press at the page point `at` of the slide shown at one screen point a slide px, and the
/// handle under it.
fn press(s: &mut EditState, slide: &dyn Answers, at: (f64, f64)) -> Option<Handle> {
    let t = PageTransform {
        origin: pos2(0.0, 0.0),
        scale: 1.0,
    };
    let overlay = Overlay::of(s, slide, &t, (1280.0, 720.0), None);
    let handle = overlay.handle_at(t.to_screen(at.0, at.1));
    let target = slide.target(at.0, at.1, 1.0);
    s.press(slide, target, at, handle, Modifiers::NONE);
    handle
}

/// A drag in crop mode from the page point `from` to `to`, ⇧ held when `keep`: the handle it
/// took, and the frame and the crop it asks for.
fn drag(
    (slide, key): (&dyn Answers, &NodeKey),
    from: (f64, f64),
    to: (f64, f64),
    keep: bool,
) -> (Option<Handle>, ElementFrame, CropRect) {
    let mut s = cropping(key);
    let handle = press(&mut s, slide, from);
    match s.release(slide, to, 1.0, keep) {
        Some(Intent::Crop { key: k, frame, src }) if k == *key => (handle, frame, src),
        other => panic!("{other:?}"),
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn frame_is(f: &ElementFrame, x: f64, y: f64, width: f64, height: f64) -> bool {
    near(f.x, x) && near(f.y, y) && near(f.width, width) && near(f.height, height)
}

/// Whether `c` shows the part of the whole picture between `x0` and `x1` across and `y0` and
/// `y1` down, in fractions of its size.
fn shows(c: &CropRect, (x0, x1): (f64, f64), (y0, y1): (f64, f64)) -> bool {
    near(c.left, x0) && near(c.right, 1.0 - x1) && near(c.top, y0) && near(c.bottom, 1.0 - y1)
}

#[test]
fn a_crop_handle_moves_its_side_and_the_picture_stays() {
    let (slide, [photo, _]) = drawn(FRAME, CROP);
    let of = (&*slide as &dyn Answers, &photo);
    let (handle, frame, src) = drag(of, (194.0, 192.0), (234.0, 210.0), false);
    assert_eq!(handle, Some(Handle::Crop(Side::Left)));
    assert!(frame_is(&frame, 232.0, 96.0, 344.0, 192.0), "{frame:?}");
    assert!(
        shows(&src, (104.0 / 640.0, 0.7), (0.2, 0.95)),
        "the left side alone crops: {src:?}"
    );
    // Past the picture's edge the crop is negative: the frame is empty there.
    let (_, frame, src) = drag(of, (194.0, 192.0), (66.0, 192.0), false);
    assert!(frame_is(&frame, 64.0, 96.0, 512.0, 192.0), "{frame:?}");
    assert!(shows(&src, (-0.1, 0.7), (0.2, 0.95)), "{src:?}");
    // Past the frame's other side the frame is turned over.
    let (_, frame, src) = drag(of, (194.0, 192.0), (674.0, 192.0), false);
    assert!(frame_is(&frame, 576.0, 96.0, 96.0, 192.0), "{frame:?}");
    assert!(shows(&src, (0.7, 0.85), (0.2, 0.95)), "{src:?}");
}

#[test]
fn a_corner_keeps_the_frames_proportions_with_shift_by_the_side_that_changed_least() {
    let (slide, [photo, _]) = drawn(FRAME, CROP);
    let of = (&*slide as &dyn Answers, &photo);
    let (from, to) = ((574.0, 286.0), (478.0, 266.8));
    let (handle, frame, src) = drag(of, from, to, false);
    assert_eq!(handle, Some(Handle::Crop(Side::BottomRight)));
    assert!(frame_is(&frame, 192.0, 96.0, 288.0, 172.8), "{frame:?}");
    assert!(shows(&src, (0.1, 0.55), (0.2, 0.875)), "{src:?}");
    // A quarter off the width and a tenth off the height: a tenth off both.
    let (_, frame, src) = drag(of, from, to, true);
    assert!(frame_is(&frame, 192.0, 96.0, 345.6, 172.8), "{frame:?}");
    assert!(shows(&src, (0.1, 0.64), (0.2, 0.875)), "{src:?}");
}

#[test]
fn a_drag_of_the_picture_moves_it_under_its_frame() {
    let (slide, [photo, _]) = drawn(FRAME, CROP);
    let of = (&*slide as &dyn Answers, &photo);
    let (handle, frame, src) = drag(of, (384.0, 192.0), (416.0, 179.2), false);
    assert_eq!(handle, None);
    assert!(frame_is(&frame, 192.0, 96.0, 384.0, 192.0), "{frame:?}");
    assert!(shows(&src, (0.05, 0.65), (0.25, 1.0)), "{src:?}");
    // The part cut off is the picture too.
    let (handle, _, src) = drag(of, (700.0, 120.0), (764.0, 120.0), false);
    assert_eq!(handle, None);
    assert!(shows(&src, (0.0, 0.6), (0.2, 0.95)), "{src:?}");
}

#[test]
fn the_picture_moved_is_pulled_to_the_middle_of_the_slide() {
    let (slide, [photo, _]) = drawn(FRAME, CROP);
    let mut s = cropping(&photo);
    (s.smart, s.size, s.scale) = (true, (1280.0, 720.0), 1.0);
    press(&mut s, &*slide, (384.0, 192.0));
    // The whole picture's middle stands at (448, 172.8): 188 px on it is 4 px short of the
    // slide's.
    let Some(Intent::Crop { frame, src, .. }) = s.release(&*slide, (572.0, 192.0), 1.0, false)
    else {
        panic!("a crop");
    };
    assert!(frame_is(&frame, 192.0, 96.0, 384.0, 192.0), "{frame:?}");
    assert!(shows(&src, (-0.2, 0.4), (0.2, 0.95)), "{src:?}");
}

#[test]
fn the_whole_pictures_handles_scale_it_and_the_frame_stays() {
    let (slide, [photo, _]) = drawn(FRAME, CROP);
    let of = (&*slide as &dyn Answers, &photo);
    // A corner keeps the picture's proportions by the larger of its changes: a tenth.
    let (handle, frame, src) = drag(of, (768.0, 300.8), (832.0, 302.0), false);
    assert_eq!(handle, Some(Handle::Picture(Side::BottomRight)));
    assert!(frame_is(&frame, 192.0, 96.0, 384.0, 192.0), "{frame:?}");
    let part = |at: f64, whole: f64| at / whole;
    assert!(
        shows(
            &src,
            (part(64.0, 704.0), part(448.0, 704.0)),
            (part(51.2, 281.6), part(243.2, 281.6))
        ),
        "{src:?}"
    );
    // A side changes its own direction alone.
    let (handle, frame, src) = drag(of, (768.0, 172.8), (640.0, 172.8), false);
    assert_eq!(handle, Some(Handle::Picture(Side::Right)));
    assert!(frame_is(&frame, 192.0, 96.0, 384.0, 192.0), "{frame:?}");
    assert!(shows(&src, (0.125, 0.875), (0.2, 0.95)), "{src:?}");
}

#[test]
fn a_turned_and_mirrored_picture_is_cropped_along_its_own_sides() {
    let frame = format!(r#"{FRAME}, rotation: "30deg", flipH: true"#);
    let (slide, [photo, _]) = drawn(&frame, CROP);
    let e = slide.element(&photo).unwrap();
    // The frame's middle, the direction of its width as it is turned, and the point so far
    // along that from the middle of its right side.
    let c = e.centre();
    let turn = 30_f64.to_radians();
    let (ux, uy) = (libm::cos(turn), libm::sin(turn));
    let from_right = |by: f64| (c.x + ux * (192.0 + by), c.y + uy * (192.0 + by));
    let of = (&*slide as &dyn Answers, &photo);
    let (handle, frame, src) = drag(of, from_right(-2.0), from_right(-66.0), false);
    assert_eq!(handle, Some(Handle::Crop(Side::Right)));
    assert!(near(frame.width, 320.0) && near(frame.height, 192.0));
    // The mirrored picture's own left stands at the right of the screen.
    assert!(shows(&src, (0.2, 0.7), (0.2, 0.95)), "{src:?}");
    // The other side of the frame stays, and so does the picture.
    let left = |f: &ElementFrame| {
        let (x, y) = (f.x + f.width / 2.0, f.y + f.height / 2.0);
        (x - ux * f.width / 2.0, y - uy * f.width / 2.0)
    };
    let (was, is) = (left(&e.frame), left(&frame));
    assert!(near(was.0, is.0) && near(was.1, is.1), "{was:?} {is:?}");
    let after = e.with_crop(frame, src).unwrap();
    let corners = |e: &ElementGeometry| e.picture_corners().unwrap();
    for (a, b) in corners(e).into_iter().zip(corners(&after)) {
        assert!(near(a.x, b.x) && near(a.y, b.y), "{a:?} {b:?}");
    }
}

#[test]
fn a_press_beside_the_picture_ends_the_mode_and_is_taken_as_outside_it() {
    let (slide, [photo, other]) = drawn(FRAME, CROP);
    let mut s = cropping(&photo);
    press(&mut s, &*slide, (30.0, 700.0));
    assert!(!s.crops() && s.cropping.is_empty());
    assert!(s.selected.is_empty(), "{:?}", s.selected);
    let mut s = cropping(&photo);
    press(&mut s, &*slide, (1056.0, 528.0));
    assert!(!s.crops());
    assert_eq!(s.selected, [other]);
    assert!(matches!(s.drag, Some(Drag::Move { .. })), "{:?}", s.drag);
}

#[test]
fn crops_are_asked_for_one_at_a_time() {
    let (slide, [photo, _]) = drawn(FRAME, CROP);
    let mut s = cropping(&photo);
    let left_of = |intent: Option<Intent>| match intent {
        Some(Intent::Crop { frame, .. }) => frame.x,
        other => panic!("{other:?}"),
    };
    press(&mut s, &*slide, (194.0, 192.0));
    let first = s.release(&*slide, (214.0, 192.0), 1.0, false);
    assert!(near(left_of(first), 212.0));
    // The next drag starts from what the first left, and waits for its answer.
    let handle = press(&mut s, &*slide, (214.0, 192.0));
    assert_eq!(handle, Some(Handle::Crop(Side::Left)));
    assert_eq!(s.release(&*slide, (224.0, 192.0), 1.0, false), None);
    assert_eq!(s.next_crop(), None);
    s.settle_crop(&photo, Settled::Built);
    assert!(near(left_of(s.next_crop()), 222.0));
    // The mode ended meanwhile keeps what was asked for until its answer.
    s.stop_crop();
    assert!(!s.crops() && !s.cropping.is_empty());
    s.settle_crop(&photo, Settled::Refused);
    assert!(s.cropping.is_empty());
}

/// The picture and the place across of the frame a crop asks for.
fn asked(intent: Option<Intent>) -> Option<(NodeKey, f64)> {
    match intent? {
        Intent::Crop { key, frame, .. } => Some((key, frame.x)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_crop_that_waits_is_asked_for_after_another_picture_is_cropped() {
    let (slide, [photo, other]) = drawn(FRAME, CROP);
    let slide: &dyn Answers = &*slide;
    let mut s = cropping(&photo);
    press(&mut s, slide, (194.0, 192.0));
    s.release(slide, (214.0, 192.0), 1.0, false);
    press(&mut s, slide, (214.0, 192.0));
    s.release(slide, (224.0, 192.0), 1.0, false);
    // The mode goes to the other picture, whose crop waits for nothing.
    s.selected = vec![other.clone()];
    s.start_crop();
    assert!(s.crops());
    assert_eq!(s.cropping.len(), 2);
    press(&mut s, slide, (981.0, 528.0));
    let second = s.release(slide, (1001.0, 528.0), 1.0, false);
    assert_eq!(asked(second).map(|(key, _)| key), Some(other.clone()));
    assert_eq!(s.next_crop(), None);
    s.settle_crop(&photo, Settled::Built);
    let (key, x) = asked(s.next_crop()).expect("the first picture's second drag");
    assert!(key == photo && near(x, 222.0), "{key:?} {x}");
    // Each is let go of once it is answered; the mode stands on the other.
    s.settle_crop(&photo, Settled::Built);
    s.settle_crop(&other, Settled::Built);
    assert!(s.crops());
    let kept: Vec<&NodeKey> = s.cropping.iter().map(|c| &c.key).collect();
    assert_eq!(kept, [&other]);
}

#[test]
fn a_command_crops_from_what_is_drawn_and_waits_its_turn() {
    let (slide, [photo, _]) = drawn(FRAME, CROP);
    let built = slide.element(&photo).unwrap();
    let mut s = cropping(&photo);
    // Takes a tenth of the frame drawn off its right side, the crop as it is.
    let narrowed = |e: &ElementGeometry| {
        let frame = ElementFrame {
            width: e.frame.width * 0.9,
            ..e.frame
        };
        Some(Cropped {
            frame,
            src: e.crop?.src,
        })
    };
    let width = |intent: Option<Intent>| match intent {
        Some(Intent::Crop { frame, .. }) => frame.width,
        other => panic!("{other:?}"),
    };
    assert!(s.crop_to(built, narrowed));
    assert_eq!(s.crop_of(built).map(|c| c.frame.width.round()), Some(346.0));
    assert!(near(width(s.next_crop()), 345.6));
    // The next one goes from the first, not built yet, and is asked for once that is answered.
    assert!(s.crop_to(built, narrowed));
    assert_eq!(s.next_crop(), None);
    s.settle_crop(&photo, Settled::Built);
    assert!(near(width(s.next_crop()), 311.04));
    s.settle_crop(&photo, Settled::Refused);
    // What leaves the picture as it is asks for nothing, and neither does a picture not cropped.
    let same = |e: &ElementGeometry| {
        Some(Cropped {
            frame: e.frame,
            src: e.crop?.src,
        })
    };
    assert!(!s.crop_to(built, same));
    s.stop_crop();
    assert!(!s.crop_to(built, narrowed));
    assert!(s.next_crop().is_none() && s.cropping.is_empty());
}

/// The screen on the deck of `files` with the first picture cropped by a drag of its left
/// handle 48 slide px to the right, not released.
fn dragged() -> (Harness<'static, Screen>, NodeKey) {
    let session = Session::from_files(files(FRAME, CROP), ENTRY, Some(app()));
    let mut h = screen(session, 0, Zoom::Scale(1.0), vec2(0.0, 0.0));
    h.run();
    let (slide, [photo, _]) = drawn(FRAME, CROP);
    let edit = &mut h.state_mut().canvas.edit;
    *edit = cropping(&photo);
    press(edit, &*slide, (194.0, 192.0));
    edit.drag_crop(&*slide, (242.0, 192.0), Modifiers::NONE);
    (h, photo)
}

#[test]
fn a_crop_not_built_yet_is_drawn_as_its_build_draws_it() {
    let (mut h, photo) = dragged();
    let work = h.state().canvas.compose_work();
    let (slide, _) = drawn(FRAME, CROP);
    let edit = &mut h.state_mut().canvas.edit;
    let intent = edit.release(&*slide, (242.0, 192.0), 1.0, false);
    assert!(matches!(intent, Some(Intent::Crop { .. })), "{intent:?}");
    edit.stop_crop();
    h.run();
    let shown = h.render().unwrap();
    let after = h.state().canvas.compose_work();
    assert_eq!(after.composed - work.composed, 1, "one picture is drawn");
    assert_eq!(after.rastered - work.rastered, 1, "one box is rastered");
    let built = Session::view_files(
        files(
            r#"x: "2.5in", y: "1in", width: "3.5in", height: "2in""#,
            r#"left: "17.5%", top: "20%", right: "30%", bottom: "5%""#,
        ),
        ENTRY,
        Some(app()),
    );
    let mut built = screen(built, 0, Zoom::Scale(1.0), vec2(0.0, 0.0));
    built.run();
    let want = built.render().unwrap();
    assert_eq!(
        differing(&shown, &want, SCREEN_LEVELS),
        0,
        "pixels differing from the build with the crop"
    );
    // A crop refused is drawn no more.
    h.state_mut()
        .canvas
        .edit
        .settle_crop(&photo, Settled::Refused);
    h.run();
    assert!(differing(&h.render().unwrap(), &want, SCREEN_LEVELS) > 0);
}

#[test]
fn crop_mode_shows_the_parts_cut_off_in_grey() {
    let (mut h, _) = dragged();
    h.run();
    let shown = h.render().unwrap();
    let at = |x: u32, y: u32| shown.get_pixel(x, y).0;
    // The grey of the picture's colour at 0.184 of its strength over 70 of 255.
    let [r, g, b, _] = COLOUR.map(f64::from);
    let grey = (0.2126 * r + 0.7152 * g + 0.0722 * b) * 0.184 + 70.0;
    for (x, y) in [(140, 60), (220, 192), (700, 280), (400, 70)] {
        let drawn = at(x, y);
        assert!(
            drawn[..3]
                .iter()
                .all(|c| (f64::from(*c) - grey).abs() <= 2.0),
            "({x}, {y}): {drawn:?}, {grey}"
        );
    }
    // Inside the frame the picture stands as it is; past the whole picture the page does.
    let inside = at(400, 192);
    let own = inside.iter().zip(COLOUR).all(|(a, b)| a.abs_diff(b) <= 2);
    assert!(own, "{inside:?}");
    assert_eq!(at(100, 192), at(30, 700));
}

#[test]
fn escape_ends_the_mode_and_the_selection() {
    let (mut h, _) = dragged();
    h.run();
    h.key_press(Key::Escape);
    h.run();
    let edit = &h.state().canvas.edit;
    assert!(!edit.crops() && edit.cropping.is_empty());
    assert!(edit.selected.is_empty() && edit.drag.is_none());
}
