//! Where a slide stands on the screen: the one map between slide px and screen points that
//! drawing, hit tests and the caret all go through.

use egui::{Pos2, Rect, Vec2, vec2};
use slideglance_draw::Rect as SlideRect;

/// How large the canvas shows its slide.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Zoom {
    /// As large as the space the canvas is given holds, centred in it.
    #[default]
    Fit,
    /// This many screen points a slide px, centred where the space is larger.
    Scale(f32),
}

/// The scales ⌘+ and ⌘− step through, in screen points a slide px: PowerPoint's zoom
/// menu from 10% to 400%.
pub const ZOOM_STEPS: [f32; 11] = [0.1, 0.25, 0.33, 0.5, 0.66, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];

impl Zoom {
    /// The step after `scale` (the scale the slide is shown at now, a fitted one included),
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

/// A slide placed on the screen: its top left corner in screen points and the screen
/// points one slide px takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlideTransform {
    pub origin: Pos2,
    pub scale: f32,
}

impl SlideTransform {
    /// The slide of `size` (slide px) placed in `space` at `zoom`: scaled to fit it or at the
    /// zoom's scale, centred in it where it is smaller than the space, and scrolled by `pan`
    /// screen points where it is larger, `pan` kept within how far it overhangs.
    #[must_use]
    pub fn place(size: (f64, f64), space: Rect, zoom: Zoom, pan: Vec2) -> Self {
        let slide = vec2(size.0 as f32, size.1 as f32);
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

    /// `pan` kept within how far the slide of `size` placed in `space` at `zoom` overhangs it.
    #[must_use]
    pub fn clamp_pan(size: (f64, f64), space: Rect, zoom: Zoom, pan: Vec2) -> Vec2 {
        let t = SlideTransform::place(size, space, zoom, Vec2::ZERO);
        let slide = vec2(size.0 as f32, size.1 as f32) * t.scale;
        pan.clamp(Vec2::ZERO, (slide - space.size()).max(Vec2::ZERO))
    }

    /// The screen point of the slide point `(x, y)`.
    #[must_use]
    pub fn to_screen(&self, x: f64, y: f64) -> Pos2 {
        self.origin + vec2(x as f32, y as f32) * self.scale
    }

    /// The screen rectangle of a rectangle in slide px.
    #[must_use]
    pub fn rect_to_screen(&self, r: SlideRect) -> Rect {
        Rect::from_min_max(
            self.to_screen(r.x, r.y),
            self.to_screen(r.right(), r.bottom()),
        )
    }

    /// The slide point under the screen point `p`.
    #[must_use]
    pub fn to_slide(&self, p: Pos2) -> (f64, f64) {
        let at = (p - self.origin) / self.scale;
        (f64::from(at.x), f64::from(at.y))
    }

    /// The screen rectangle the whole slide of `size` covers.
    #[must_use]
    pub fn slide_rect(&self, size: (f64, f64)) -> Rect {
        Rect::from_min_size(self.origin, vec2(size.0 as f32, size.1 as f32) * self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn a_fitted_slide_is_centred_and_maps_back_to_itself() {
        let space = Rect::from_min_size(pos2(10.0, 20.0), vec2(500.0, 500.0));
        let t = SlideTransform::place((960.0, 540.0), space, Zoom::Fit, Vec2::ZERO);
        assert!((t.scale - 500.0 / 960.0).abs() < 1e-6);
        let rect = t.slide_rect((960.0, 540.0));
        assert!((rect.center().x - space.center().x).abs() < 1e-3);
        assert!((rect.center().y - space.center().y).abs() < 1e-3);
        let (x, y) = t.to_slide(t.to_screen(123.5, 456.25));
        assert!((x - 123.5).abs() < 1e-3 && (y - 456.25).abs() < 1e-3);
    }

    #[test]
    fn a_zoomed_slide_larger_than_its_space_starts_at_its_corner() {
        let space = Rect::from_min_size(pos2(5.0, 5.0), vec2(100.0, 100.0));
        let t = SlideTransform::place((960.0, 540.0), space, Zoom::Scale(2.0), Vec2::ZERO);
        assert_eq!(t.origin, pos2(5.0, 5.0));
        assert_eq!(t.to_screen(10.0, 10.0), pos2(25.0, 25.0));
        // Scrolled by 30 points across and past the end down: the slide overhangs by 1820
        // and 980 points.
        let t = SlideTransform::place((960.0, 540.0), space, Zoom::Scale(2.0), vec2(30.0, 5000.0));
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
}
