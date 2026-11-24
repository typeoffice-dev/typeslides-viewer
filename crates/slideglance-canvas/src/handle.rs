//! The handles of the one element selected and what a drag of one leaves: the sides and
//! corners of its turned box, the rotation handle above it, its yellow adjust handles and a
//! connector's two ends.
//!
//! Where each handle stands is read off the element's edit geometry
//! (`slideglance_render::boxes::edit::ElementGeometry`): its corners, its rotation handle, its
//! adjust handles and its box's map to the slide. A drag adds the pointer's movement to those
//! answers: a side moves in the box's own axes, so a turned box keeps its opposite side where
//! it is; a turn is the angle the pointer swept about the box's centre, in the space the frame
//! is stated in; an adjust handle's values are `ElementGeometry::adjust_to`'s.
//!
//! An element offers no handle for an operation its locks forbid or its kept content does not
//! take (slideglance-editor interactions.md, 「원칙」): `noResize` takes its sides and a
//! connector's ends, `noChangeAspect` its middle sides (a corner then keeps the box's
//! proportions), `noRot` its rotation handle and `noAdjustHandles` its adjust handles; an
//! element holding content kept as written (`ElementGeometry::preserved`) is only moved and
//! resized, so it has neither a rotation handle nor adjust handles.

use std::collections::BTreeMap;

use slideglance_draw::{Affine, Point, Rect};
use slideglance_model::element::ElementKind;
use slideglance_render::boxes::edit::{ElementFrame, ElementGeometry};

/// How far above the top of a selected box its rotation handle stands, in screen points.
pub const ROTATION_REACH: f64 = 20.0;

/// A side or corner of a selected element's box that a drag resizes it by, named as the box
/// stands unturned and unflipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Side {
    /// Whether the handle stands on a corner of the box.
    #[must_use]
    pub fn is_corner(self) -> bool {
        matches!(
            self,
            Side::TopLeft | Side::TopRight | Side::BottomRight | Side::BottomLeft
        )
    }

    pub const ALL: [Side; 8] = [
        Side::TopLeft,
        Side::Top,
        Side::TopRight,
        Side::Right,
        Side::BottomRight,
        Side::Bottom,
        Side::BottomLeft,
        Side::Left,
    ];

    /// Where the handle stands on `r`.
    #[must_use]
    pub fn point(self, r: Rect) -> (f64, f64) {
        let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        match self {
            Side::TopLeft => (r.x, r.y),
            Side::Top => (cx, r.y),
            Side::TopRight => (r.right(), r.y),
            Side::Right => (r.right(), cy),
            Side::BottomRight => (r.right(), r.bottom()),
            Side::Bottom => (cx, r.bottom()),
            Side::BottomLeft => (r.x, r.bottom()),
            Side::Left => (r.x, cy),
        }
    }

    /// `r` with this handle dragged by `(dx, dy)`; a side that would cross the opposite one
    /// stops on it.
    #[must_use]
    pub fn drag(self, r: Rect, dx: f64, dy: f64) -> Rect {
        let (mut left, mut top, mut right, mut bottom) = (r.x, r.y, r.right(), r.bottom());
        let (moves_left, moves_top, moves_right, moves_bottom) = match self {
            Side::TopLeft => (true, true, false, false),
            Side::Top => (false, true, false, false),
            Side::TopRight => (false, true, true, false),
            Side::Right => (false, false, true, false),
            Side::BottomRight => (false, false, true, true),
            Side::Bottom => (false, false, false, true),
            Side::BottomLeft => (true, false, false, true),
            Side::Left => (true, false, false, false),
        };
        if moves_left {
            left = (left + dx).min(right);
        }
        if moves_right {
            right = (right + dx).max(left);
        }
        if moves_top {
            top = (top + dy).min(bottom);
        }
        if moves_bottom {
            bottom = (bottom + dy).max(top);
        }
        Rect::new(left, top, right - left, bottom - top)
    }
}

/// One end of a connector: where its box starts and where it ends, a flip swapping them on
/// the slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Start,
    End,
}

/// A handle of the one element selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// A side or corner of its box: a drag resizes it.
    Resize(Side),
    /// The handle above its box: a drag turns it.
    Rotate,
    /// Its geometry's adjust handle at this index: a drag sets its adjust values.
    Adjust(usize),
    /// An end of a connector: a drag moves it, onto a connection site or anywhere.
    End(End),
}

/// Every handle of `e` on the slide, at `scale` screen points a slide px. A connector has its
/// two ends and its adjust handles, and no rotation handle: PowerPoint turns a connector without
/// `noRot` through its rotate commands but draws no rotation handle on a selected one, straight,
/// elbow or curved, turned or not; a graphic frame its sides; a group its sides and the
/// rotation handle; a shape or a picture its sides, the rotation handle and its adjust handles.
/// A lock or kept content leaves out the handles of what it forbids.
#[must_use]
pub fn handles(e: &ElementGeometry, scale: f64) -> Vec<(Handle, Point)> {
    let mut out = Vec::new();
    let locks = &e.locks;
    match e.kind {
        ElementKind::Connector if locks.no_resize => {}
        ElementKind::Connector => {
            let at = e.box_to_slide();
            out.push((Handle::End(End::Start), at.apply(Point::new(0.0, 0.0))));
            out.push((
                Handle::End(End::End),
                at.apply(Point::new(e.frame.width, e.frame.height)),
            ));
        }
        _ => {
            let map = box_map(e);
            let local = Rect::new(0.0, 0.0, e.frame.width, e.frame.height);
            let sides = Side::ALL
                .into_iter()
                .filter(|s| !locks.no_resize && (s.is_corner() || !locks.no_change_aspect));
            for side in sides {
                let (x, y) = side.point(local);
                out.push((Handle::Resize(side), map.apply(Point::new(x, y))));
            }
            if matches!(
                e.kind,
                ElementKind::Shape | ElementKind::Picture | ElementKind::Group
            ) && !locks.no_rot
                && !e.preserved
                && scale > 0.0
            {
                out.push((Handle::Rotate, e.rotation_handle(ROTATION_REACH / scale).1));
            }
        }
    }
    if e.kind != ElementKind::Group && !locks.no_adjust_handles && !e.preserved {
        out.extend(
            e.adjust_handles()
                .into_iter()
                .map(|h| (Handle::Adjust(h.index), h.at)),
        );
    }
    out
}

/// The map from `e`'s box, unflipped, to the slide: what its corners and its sides stand on,
/// a flip mirroring the element inside the box and leaving the box where it is.
#[must_use]
pub fn box_map(e: &ElementGeometry) -> Affine {
    frame_map(e, &e.frame)
}

/// The map from the unflipped box of `frame`, stated in `e`'s parent's space, to the slide.
fn frame_map(e: &ElementGeometry, frame: &ElementFrame) -> Affine {
    let (cx, cy) = (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
    e.to_slide
        .then(Affine::rotate(frame.rotation, cx, cy))
        .then(Affine::translate(frame.x, frame.y))
}

/// The frame `e` takes when its side `side` is dragged from the slide point `from` to `to`;
/// `None` for a box mapped to nothing. Under `noChangeAspect` a corner keeps the box's
/// proportions, by the larger of the two changes it was dragged through.
#[must_use]
pub fn resized(e: &ElementGeometry, side: Side, from: Point, to: Point) -> Option<ElementFrame> {
    let back = box_map(e).inverse()?;
    let (a, b) = (back.apply(from), back.apply(to));
    let f = e.frame;
    let whole = Rect::new(0.0, 0.0, f.width, f.height);
    let mut local = side.drag(whole, b.x - a.x, b.y - a.y);
    if e.locks.no_change_aspect && side.is_corner() && f.width > 0.0 && f.height > 0.0 {
        local = kept_aspect(side, whole, local);
    }
    // The new box's centre, from the old box's space into the parent's: the frame turns about
    // its own centre, so the side left alone stays where it was on the slide.
    let centre = Affine::rotate(f.rotation, f.x + f.width / 2.0, f.y + f.height / 2.0)
        .then(Affine::translate(f.x, f.y))
        .apply(Point::new(
            local.x + local.width / 2.0,
            local.y + local.height / 2.0,
        ));
    Some(ElementFrame {
        x: centre.x - local.width / 2.0,
        y: centre.y - local.height / 2.0,
        width: local.width,
        height: local.height,
        ..f
    })
}

/// `dragged`, the box `whole` with its corner `side` dragged, scaled back to `whole`'s
/// proportions by the larger of its two changes, the opposite corner left where it is.
fn kept_aspect(side: Side, whole: Rect, dragged: Rect) -> Rect {
    let k = (dragged.width / whole.width).max(dragged.height / whole.height);
    let (w, h) = (whole.width * k, whole.height * k);
    let x = match side {
        Side::TopLeft | Side::BottomLeft => whole.right() - w,
        _ => whole.x,
    };
    let y = match side {
        Side::TopLeft | Side::TopRight => whole.bottom() - h,
        _ => whole.y,
    };
    Rect::new(x, y, w, h)
}

/// The rotation `e` takes when its rotation handle is dragged from the slide point `from` to
/// `to`: its own plus the angle the pointer swept about its centre, in its parent's space,
/// clockwise in degrees from 0 up to 360. `snap` keeps it to whole steps of 15 degrees, as ⇧
/// does. `None` for a parent mapped to nothing.
#[must_use]
pub fn rotated(e: &ElementGeometry, from: Point, to: Point, snap: bool) -> Option<f64> {
    let back = e.to_slide.inverse()?;
    let f = e.frame;
    let (cx, cy) = (f.x + f.width / 2.0, f.y + f.height / 2.0);
    let angle = |p: Point| {
        let p = back.apply(p);
        libm::atan2(p.y - cy, p.x - cx).to_degrees()
    };
    let mut turned = f.rotation + angle(to) - angle(from);
    if snap {
        turned = (turned / 15.0).round() * 15.0;
    }
    Some(turned.rem_euclid(360.0))
}

/// The map from where `e` is drawn to where it would be drawn with the frame `frame`: its box
/// stretched to the new size and placed by the new frame.
#[must_use]
pub fn reframed(e: &ElementGeometry, frame: &ElementFrame) -> Option<Affine> {
    let ratio = |a: f64, b: f64| if a > 0.0 { b / a } else { 1.0 };
    let stretch = Affine::scale(
        ratio(e.frame.width, frame.width),
        ratio(e.frame.height, frame.height),
    );
    Some(
        frame_map(e, frame)
            .then(stretch)
            .then(box_map(e).inverse()?),
    )
}

/// Where `e`'s adjust handle `index` stands when dragged to the slide point `to`, and the
/// adjust values it sets there (`ElementGeometry::adjust_to`, which holds each value in its
/// range).
#[must_use]
pub fn adjusted(
    e: &ElementGeometry,
    index: usize,
    to: Point,
) -> Option<(Point, BTreeMap<String, f64>)> {
    let values = e.adjust_to(index, to)?;
    let mut moved = e.clone();
    moved.adjust = values.clone();
    let at = moved
        .adjust_handles()
        .into_iter()
        .find(|h| h.index == index)?
        .at;
    Some((at, values))
}

/// Where `e`'s end `end` stands on the slide.
#[must_use]
pub fn end_point(e: &ElementGeometry, end: End) -> Point {
    let p = match end {
        End::Start => Point::new(0.0, 0.0),
        End::End => Point::new(e.frame.width, e.frame.height),
    };
    e.box_to_slide().apply(p)
}
