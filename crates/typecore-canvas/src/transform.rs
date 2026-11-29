//! Where a page stands on the screen: the one map between page px and screen points that
//! drawing, hit tests and the caret all go through.

use egui::{Pos2, Rect, Vec2, vec2};
use slideglance_draw::Rect as SlideRect;

/// How large the canvas shows its page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Zoom {
    /// As large as the space the canvas is given holds, centred in it.
    #[default]
    Fit,
    /// This many screen points a page px, centred where the space is larger.
    Scale(f32),
}

/// The scales ⌘+ and ⌘− step through, in screen points a page px: PowerPoint's zoom
/// menu from 10% to 400%.
pub const ZOOM_STEPS: [f32; 11] = [0.1, 0.25, 0.33, 0.5, 0.66, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];

impl Zoom {
    /// The step after `scale` (the scale the page is shown at now, a fitted one included),
    /// larger or smaller; the end step past the ends.
    #[must_use]
    pub fn step(scale: f32, larger: bool) -> Zoom {
        // A scale within a thousandth of a step is that step.
        let next = match larger {
            true => ZOOM_STEPS.iter().find(|s| **s > scale * 1.001),
            false => ZOOM_STEPS.iter().rev().find(|s| **s < scale / 1.001),
        };
        let end = match larger {
            true => ZOOM_STEPS[ZOOM_STEPS.len() - 1],
            false => ZOOM_STEPS[0],
        };
        Zoom::Scale(next.copied().unwrap_or(end))
    }
}

/// A page of a surface: its size at 100 %, in px. A presentation's slide is one page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PageBox {
    pub width: f64,
    pub height: f64,
}

impl From<(f64, f64)> for PageBox {
    fn from((width, height): (f64, f64)) -> Self {
        PageBox { width, height }
    }
}

/// How the canvas arranges the pages of a surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arrangement {
    /// One page, centred: a presentation's slide.
    #[default]
    Single,
}

/// A page placed on the screen: its top left corner in screen points and the screen
/// points one page px takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlideTransform {
    pub origin: Pos2,
    pub scale: f32,
}

impl SlideTransform {
    /// The `pages` arranged by `arrangement` placed in `space` at `zoom`: a single page
    /// (the first; none is a page of no size) scaled to fit the space or at the zoom's scale,
    /// centred in it where it is smaller than the space, and scrolled by `pan` screen points
    /// where it is larger, `pan` kept within how far it overhangs.
    #[must_use]
    pub fn place(
        pages: &[PageBox],
        arrangement: Arrangement,
        space: Rect,
        zoom: Zoom,
        pan: Vec2,
    ) -> Self {
        let page = match arrangement {
            Arrangement::Single => pages.first().copied().unwrap_or_default(),
        };
        let slide = vec2(page.width as f32, page.height as f32);
        let scale = match zoom {
            Zoom::Fit if slide.x > 0.0 && slide.y > 0.0 => {
                (space.width() / slide.x).min(space.height() / slide.y)
            }
            Zoom::Fit => 1.0,
            Zoom::Scale(scale) => scale,
        };
        let left_over = (space.size() - slide * scale).max(Vec2::ZERO);
        let overhang = (slide * scale - space.size()).max(Vec2::ZERO);
        SlideTransform {
            origin: space.min + left_over / 2.0 - pan.clamp(Vec2::ZERO, overhang),
            scale,
        }
    }

    /// The space a page at `zoom` is placed in within `rect`: for a fitted page `rect` less
    /// `margin` points on every side (less where `rect` is narrower than two margins), for a
    /// page at a scale the whole of `rect`, which a page larger than it fills edge to edge.
    #[must_use]
    pub fn space(rect: Rect, zoom: Zoom, margin: f32) -> Rect {
        match zoom {
            Zoom::Fit => {
                let room = (rect.size() - Vec2::splat(1.0)).max(Vec2::ZERO) / 2.0;
                rect.shrink2(Vec2::splat(margin.max(0.0)).min(room))
            }
            Zoom::Scale(_) => rect,
        }
    }

    /// `pan` kept within how far the `pages` arranged by `arrangement` and placed in `space`
    /// at `zoom` overhang it.
    #[must_use]
    pub fn clamp_pan(
        pages: &[PageBox],
        arrangement: Arrangement,
        space: Rect,
        zoom: Zoom,
        pan: Vec2,
    ) -> Vec2 {
        let t = SlideTransform::place(pages, arrangement, space, zoom, Vec2::ZERO);
        let page = match arrangement {
            Arrangement::Single => pages.first().copied().unwrap_or_default(),
        };
        let slide = vec2(page.width as f32, page.height as f32) * t.scale;
        pan.clamp(Vec2::ZERO, (slide - space.size()).max(Vec2::ZERO))
    }

    /// The screen point of the page point `(x, y)`.
    #[must_use]
    pub fn to_screen(&self, x: f64, y: f64) -> Pos2 {
        self.origin + vec2(x as f32, y as f32) * self.scale
    }

    /// The screen rectangle of a rectangle in page px.
    #[must_use]
    pub fn rect_to_screen(&self, r: SlideRect) -> Rect {
        Rect::from_min_max(
            self.to_screen(r.x, r.y),
            self.to_screen(r.right(), r.bottom()),
        )
    }

    /// The page point under the screen point `p`.
    #[must_use]
    pub fn to_slide(&self, p: Pos2) -> (f64, f64) {
        let at = (p - self.origin) / self.scale;
        (f64::from(at.x), f64::from(at.y))
    }

    /// The screen rectangle the whole of the placed `page` covers.
    #[must_use]
    pub fn slide_rect(&self, page: PageBox) -> Rect {
        Rect::from_min_size(
            self.origin,
            vec2(page.width as f32, page.height as f32) * self.scale,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn a_fitted_slide_is_centred_and_maps_back_to_itself() {
        let space = Rect::from_min_size(pos2(10.0, 20.0), vec2(500.0, 500.0));
        let t = SlideTransform::place(
            &[(960.0, 540.0).into()],
            Arrangement::Single,
            space,
            Zoom::Fit,
            Vec2::ZERO,
        );
        assert!((t.scale - 500.0 / 960.0).abs() < 1e-6);
        let rect = t.slide_rect((960.0, 540.0).into());
        assert!((rect.center().x - space.center().x).abs() < 1e-3);
        assert!((rect.center().y - space.center().y).abs() < 1e-3);
        let (x, y) = t.to_slide(t.to_screen(123.5, 456.25));
        assert!((x - 123.5).abs() < 1e-3 && (y - 456.25).abs() < 1e-3);
    }

    #[test]
    fn a_fitted_slide_keeps_its_margin_and_a_zoomed_one_none() {
        let rect = Rect::from_min_size(pos2(252.0, 73.0), vec2(1348.0, 850.0));
        let space = SlideTransform::space(rect, Zoom::Fit, 28.0);
        let t = SlideTransform::place(
            &[(960.0, 540.0).into()],
            Arrangement::Single,
            space,
            Zoom::Fit,
            Vec2::ZERO,
        );
        let slide = t.slide_rect((960.0, 540.0).into());
        // The width holds the page: 28 points left and right, centred down.
        assert!((slide.left() - (252.0 + 28.0)).abs() < 1e-3, "{slide:?}");
        assert!(
            (slide.right() - (252.0 + 1348.0 - 28.0)).abs() < 1e-3,
            "{slide:?}"
        );
        assert!((slide.center().y - rect.center().y).abs() < 1e-3);
        assert_eq!(SlideTransform::space(rect, Zoom::Scale(2.0), 28.0), rect);
        // A space narrower than two margins keeps a point of room.
        let narrow = Rect::from_min_size(pos2(0.0, 0.0), vec2(30.0, 400.0));
        let space = SlideTransform::space(narrow, Zoom::Fit, 28.0);
        assert!((space.width() - 1.0).abs() < 1e-3 && space.height() > 340.0);
    }

    #[test]
    fn a_zoomed_slide_larger_than_its_space_starts_at_its_corner() {
        let space = Rect::from_min_size(pos2(5.0, 5.0), vec2(100.0, 100.0));
        let t = SlideTransform::place(
            &[(960.0, 540.0).into()],
            Arrangement::Single,
            space,
            Zoom::Scale(2.0),
            Vec2::ZERO,
        );
        assert_eq!(t.origin, pos2(5.0, 5.0));
        assert_eq!(t.to_screen(10.0, 10.0), pos2(25.0, 25.0));
        // Scrolled by 30 points across and past the end down: the page overhangs by 1820
        // and 980 points.
        let t = SlideTransform::place(
            &[(960.0, 540.0).into()],
            Arrangement::Single,
            space,
            Zoom::Scale(2.0),
            vec2(30.0, 5000.0),
        );
        assert_eq!(t.origin, pos2(5.0 - 30.0, 5.0 - 980.0));
    }

    #[test]
    fn zoom_steps_go_to_the_next_step_from_any_scale() {
        assert_eq!(Zoom::step(0.42, true), Zoom::Scale(0.5));
        assert_eq!(Zoom::step(0.42, false), Zoom::Scale(0.33));
        assert_eq!(Zoom::step(1.0, true), Zoom::Scale(1.5));
        assert_eq!(Zoom::step(1.0, false), Zoom::Scale(0.75));
        assert_eq!(
            Zoom::step(0.9999, true),
            Zoom::Scale(1.5),
            "within a thousandth"
        );
        assert_eq!(Zoom::step(4.0, true), Zoom::Scale(4.0));
        assert_eq!(Zoom::step(0.05, false), Zoom::Scale(0.1));
    }

    /// Sizes smaller and larger than their spaces, fitted and at scales, panned before, within
    /// and past both ends.
    fn grid() -> Vec<((f64, f64), Rect, Zoom, Vec2)> {
        let mut out = Vec::new();
        for size in [(960.0, 540.0), (540.0, 960.0), (100.0, 100.0), (0.0, 0.0)] {
            for space in [
                Rect::from_min_size(pos2(10.0, 20.0), vec2(500.0, 500.0)),
                Rect::from_min_size(pos2(252.5, 73.25), vec2(1348.0, 850.0)),
                Rect::from_min_size(pos2(0.0, 0.0), vec2(30.0, 400.0)),
            ] {
                for zoom in [
                    Zoom::Fit,
                    Zoom::Scale(0.33),
                    Zoom::Scale(1.0),
                    Zoom::Scale(4.0),
                ] {
                    for pan in [
                        vec2(-5.0, -5.0),
                        Vec2::ZERO,
                        vec2(30.0, 17.5),
                        vec2(5000.0, 5000.0),
                    ] {
                        out.push((size, space, zoom, pan));
                    }
                }
            }
        }
        out
    }

    /// The origin, scale and clamped pan of every case of [`grid`], as bits: placing a page
    /// gives these exact values.
    const PINNED: &str = include_str!("transform_pins/grid.txt");

    #[test]
    fn placing_over_the_grid_gives_the_pinned_values_bit_for_bit() {
        let pinned: Vec<Vec<u32>> = PINNED
            .lines()
            .map(|l| {
                l.split_whitespace()
                    .map(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).unwrap())
                    .collect()
            })
            .collect();
        let cases = grid();
        assert_eq!(pinned.len(), cases.len());
        for ((size, space, zoom, pan), want) in cases.into_iter().zip(pinned) {
            let pages = [PageBox::from(size)];
            let t = SlideTransform::place(&pages, Arrangement::Single, space, zoom, pan);
            let c = SlideTransform::clamp_pan(&pages, Arrangement::Single, space, zoom, pan);
            let got = [
                t.origin.x.to_bits(),
                t.origin.y.to_bits(),
                t.scale.to_bits(),
                c.x.to_bits(),
                c.y.to_bits(),
            ];
            assert_eq!(
                got.as_slice(),
                want.as_slice(),
                "{size:?} {space:?} {zoom:?} {pan:?}"
            );
        }
    }
}
