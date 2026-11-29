//! The overlay's style changes the overlay's pixels and no others; a style not painted leaves
//! the slide as it is drawn and still hands back the overlay's geometry. A highlight marks a
//! turned, rounded quadrilateral as well as a box.

mod common;
mod harness;

use egui::{Color32, Modifiers, Pos2, Rect, Shape, Stroke, vec2};
use egui_kittest::Harness;
use harness::{State, click, elements, harness, off_words, slide_size};
use image::RgbaImage;
use slideglance_canvas::{Mode, Overlay};
use slideglance_draw::{Point, Rect as SlideRect};
use typecore_canvas::{HandleShape, Highlight, OverlayStyle};

/// The edit harness with its first element selected.
fn selected() -> Harness<'static, State> {
    let mut h = harness(Mode::Edit);
    h.run();
    let key = elements(h.state())[0].0.clone();
    let at = off_words(h.state(), &key);
    click(&mut h, at, Modifiers::NONE);
    h.run();
    assert!(
        !h.state().overlay.handles.is_empty(),
        "one element is selected"
    );
    h
}

/// Where the overlay draws, with room for its strokes, handles and smoothing.
fn overlay_area(o: &Overlay) -> Vec<Rect> {
    let mut areas: Vec<Rect> = o
        .outlines
        .iter()
        .map(|q| Rect::from_points(q).expand(3.0))
        .collect();
    areas.extend(o.handles.iter().map(|(_, r)| r.expand(3.0)));
    areas
}

/// The pixels where `a` and `b` differ.
fn differing(a: &RgbaImage, b: &RgbaImage) -> Vec<Pos2> {
    assert_eq!(a.dimensions(), b.dimensions());
    a.enumerate_pixels()
        .filter(|(x, y, p)| *p != b.get_pixel(*x, *y))
        .map(|(x, y, _)| Pos2::new(x as f32 + 0.5, y as f32 + 0.5))
        .collect()
}

fn render(h: &mut Harness<'static, State>) -> RgbaImage {
    h.run();
    h.render().expect("the harness renders")
}

#[test]
fn a_style_changes_only_the_overlay_pixels() {
    let mut h = selected();
    let before = render(&mut h);
    let areas = overlay_area(&h.state().overlay);
    h.state_mut().canvas.overlay_style = OverlayStyle {
        accent: Color32::from_rgb(0xd0, 0x10, 0x60),
        handle_fill: Color32::from_rgb(0x20, 0xc0, 0x40),
        stroke: 2.0,
        handle_size: 9.0,
        handle_shape: HandleShape::Round,
        ..OverlayStyle::default()
    };
    let after = render(&mut h);
    // The handles are larger in the new style: both styles' geometry is the overlay's.
    let mut areas = areas;
    areas.extend(overlay_area(&h.state().overlay));
    let changed = differing(&before, &after);
    assert!(!changed.is_empty(), "the style changes the overlay");
    let outside: Vec<_> = changed
        .iter()
        .filter(|p| !areas.iter().any(|a| a.contains(**p)))
        .collect();
    assert!(
        outside.is_empty(),
        "pixels off the overlay changed: {outside:?}"
    );
    let handles = &h.state().overlay.handles;
    assert!(handles.iter().all(|(_, r)| (r.width() - 9.0).abs() < 1e-4));
}

#[test]
fn an_unpainted_style_draws_the_slide_alone_and_hands_back_the_geometry() {
    let mut h = selected();
    let painted = render(&mut h);
    let areas = overlay_area(&h.state().overlay);
    let geometry = h.state().overlay.clone();
    h.state_mut().canvas.overlay_style.painted = false;
    let bare = render(&mut h);
    assert_eq!(
        h.state().overlay,
        geometry,
        "the geometry is handed back the same"
    );
    let changed = differing(&painted, &bare);
    assert!(!changed.is_empty(), "the overlay is no longer painted");
    assert!(
        changed.iter().all(|p| areas.iter().any(|a| a.contains(*p))),
        "only the overlay's pixels went"
    );
    // The handles' squares now show the slide under them: no handle colour is left.
    let accent = OverlayStyle::default().accent;
    let (_, r) = geometry.handles[0];
    let c = r.center();
    let p = bare.get_pixel(c.x as u32, c.y as u32);
    assert_ne!([p[0], p[1], p[2]], [accent.r(), accent.g(), accent.b()]);
}

#[test]
fn a_turned_rounded_quad_marks_inside_its_corners_only() {
    let mut h = harness(Mode::View);
    h.run();
    let (w, hgt) = slide_size(h.state());
    // A square turned 45 degrees in the slide's empty lower right, its corners rounded.
    let (cx, cy, d) = (w * 0.8, hgt * 0.75, hgt * 0.15);
    let corners = [
        Point::new(cx, cy - d),
        Point::new(cx + d, cy),
        Point::new(cx, cy + d),
        Point::new(cx - d, cy),
    ];
    let fill = Color32::from_rgb(0x30, 0x90, 0xff);
    let plain = render(&mut h);
    h.state_mut().canvas.highlights = vec![
        Highlight::quad(corners, fill)
            .radius(d * 0.2)
            .stroke(Stroke::new(2.0, Color32::BLACK)),
    ];
    let marked = render(&mut h);
    let t = h.state().transform.unwrap();
    let at = |x: f64, y: f64| {
        let p = t.to_screen(x, y);
        let px = marked.get_pixel(p.x as u32, p.y as u32);
        [px[0], px[1], px[2]]
    };
    assert_eq!(
        at(cx, cy),
        [fill.r(), fill.g(), fill.b()],
        "the centre is filled"
    );
    // Inside the square's bounding box, outside the turned square: left as drawn.
    let off = t.to_screen(cx + d * 0.8, cy - d * 0.8);
    assert_eq!(
        marked.get_pixel(off.x as u32, off.y as u32),
        plain.get_pixel(off.x as u32, off.y as u32)
    );
    // The very tip of a corner is cut by the rounding.
    let tip = t.to_screen(cx, cy - d + 0.5);
    assert_eq!(
        marked.get_pixel(tip.x as u32, tip.y as u32),
        plain.get_pixel(tip.x as u32, tip.y as u32),
        "the corner is rounded"
    );
    // The box form still marks its whole box.
    h.state_mut().canvas.highlights = vec![Highlight::boxed(
        SlideRect::new(cx - d, cy - d, 2.0 * d, 2.0 * d),
        fill,
    )];
    let boxed = render(&mut h);
    let corner = t.to_screen(cx + d * 0.8, cy - d * 0.8);
    let p = boxed.get_pixel(corner.x as u32, corner.y as u32);
    assert_eq!([p[0], p[1], p[2]], [fill.r(), fill.g(), fill.b()]);
}

/// A host's mark painted in the canvas's place for marks lies over the slide and under the
/// handles: a handle stays drawn over a mark that covers the element.
#[test]
fn a_mark_in_the_place_for_marks_lies_under_the_handles() {
    let mut h = selected();
    let before = render(&mut h);
    let handles: Vec<Rect> = h.state().overlay.handles.iter().map(|(_, r)| *r).collect();
    let cover = handles
        .iter()
        .fold(handles[0], |all, r| all.union(*r))
        .expand(20.0);
    let red = Color32::from_rgb(0xff, 0x00, 0x00);
    h.state_mut().marks = vec![Shape::rect_filled(cover, 0.0, red)];
    let after = render(&mut h);
    // The mark is drawn where no handle is.
    let free = cover.left_top() + vec2(2.0, 2.0);
    let px = |img: &RgbaImage, at: Pos2| *img.get_pixel(at.x as u32, at.y as u32);
    assert_eq!(px(&after, free).0[..3], [0xff, 0x00, 0x00]);
    // Each handle's centre is as it was drawn with no mark.
    for r in &handles {
        assert_eq!(px(&after, r.center()), px(&before, r.center()), "{r:?}");
    }
}
