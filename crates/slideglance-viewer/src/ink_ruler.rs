//! The show's ruler (viewer.md 「펜 보조 기능」 자): a bar laid on the slide that a pen or a
//! highlighter stroke started beside one of its long edges follows. Everything here is in slide
//! heights (the slide is 1 high and as wide as its ratio), angles in radians turned clockwise on
//! the screen.

use egui::{Pos2, Vec2, pos2, vec2};

/// The ruler's length and thickness, in slide heights (viewer.md 「치수」 자).
pub(crate) const LENGTH: f32 = 1.0;
pub(crate) const THICKNESS: f32 = 0.09;

/// How far outside a long edge, and beyond an end, a stroke may start and still follow the edge,
/// in slide heights.
pub(crate) const EDGE_REACH: f32 = 0.02;

/// How near a multiple of [`COARSE_STEP`] a turned ruler is drawn at that multiple, in degrees.
pub(crate) const MAGNET: f32 = 2.0;

/// What a key turns the ruler by, in degrees: a step, and with ⇧ a coarse step.
pub(crate) const FINE_STEP: f32 = 1.0;
pub(crate) const COARSE_STEP: f32 = 15.0;

/// How many degrees a wheel's point or line or page turns the ruler by.
pub(crate) const WHEEL_POINT: f32 = 0.05;
pub(crate) const WHEEL_LINE: f32 = 1.0;
pub(crate) const WHEEL_PAGE: f32 = 15.0;

fn radians(degrees: f32) -> f32 {
    degrees.to_radians()
}

/// The ruler on the slide: where its middle stands and the angle it was turned to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ruler {
    /// The middle of the bar, in slide heights from the slide's top left.
    pub(crate) center: Pos2,
    /// The angle a gesture turned it to, before the magnet; kept apart so turning on past a
    /// multiple of 15° is not held there by the magnet.
    turned: f32,
    /// Whether a key set the angle, which the magnet leaves as it is.
    exact: bool,
}

impl Ruler {
    /// A ruler lying level in the middle of a slide of ratio `ratio` (width over height).
    pub(crate) fn centred(ratio: f32) -> Ruler {
        Ruler {
            center: pos2(ratio.max(0.1) / 2.0, 0.5),
            turned: 0.0,
            exact: true,
        }
    }

    /// The angle it is drawn and followed at, in `[0, π)`: the ruler is the same turned half a
    /// way round. A ruler turned by a gesture takes the multiple of 15° it is within
    /// [`MAGNET`] of.
    pub(crate) fn angle(&self) -> f32 {
        let a = self.turned.rem_euclid(std::f32::consts::PI);
        if self.exact {
            return a;
        }
        let step = radians(COARSE_STEP);
        let near = (a / step).round() * step;
        let a = if (a - near).abs() <= radians(MAGNET) {
            near
        } else {
            a
        };
        a.rem_euclid(std::f32::consts::PI)
    }

    /// The angle in whole degrees, `0` to `179`.
    pub(crate) fn degrees(&self) -> u32 {
        (self.angle().to_degrees().round() as u32) % 180
    }

    /// The direction along the bar.
    pub(crate) fn axis(&self) -> Vec2 {
        let a = self.angle();
        vec2(libm::cosf(a), libm::sinf(a))
    }

    /// The direction across the bar, from its top edge toward its bottom edge when level.
    pub(crate) fn normal(&self) -> Vec2 {
        let axis = self.axis();
        vec2(-axis.y, axis.x)
    }

    /// `p` in the bar's own frame: how far along and how far across, from its middle.
    pub(crate) fn local(&self, p: Pos2) -> Vec2 {
        let d = p - self.center;
        vec2(d.dot(self.axis()), d.dot(self.normal()))
    }

    /// Whether `p` lies on the bar itself, where a press takes the bar.
    pub(crate) fn contains(&self, p: Pos2) -> bool {
        let l = self.local(p);
        l.x.abs() <= LENGTH / 2.0 && l.y.abs() <= THICKNESS / 2.0
    }

    /// The corners of the bar, clockwise from the top left when level.
    pub(crate) fn corners(&self) -> [Pos2; 4] {
        let (a, n) = (
            self.axis() * (LENGTH / 2.0),
            self.normal() * (THICKNESS / 2.0),
        );
        [
            self.center - a - n,
            self.center + a - n,
            self.center + a + n,
            self.center - a + n,
        ]
    }

    /// The long edge a stroke started at `p` follows: `-1` the top one when level, `1` the
    /// bottom one; `None` when `p` stands on the bar or too far from both edges.
    pub(crate) fn edge_at(&self, p: Pos2) -> Option<f32> {
        let l = self.local(p);
        let off = l.y.abs() - THICKNESS / 2.0;
        (l.x.abs() <= LENGTH / 2.0 + EDGE_REACH && off > 0.0 && off <= EDGE_REACH)
            .then(|| l.y.signum())
    }

    /// The point on the edge `side` nearest `p`, kept between the bar's ends.
    pub(crate) fn on_edge(&self, side: f32, p: Pos2) -> Pos2 {
        let along = self.local(p).x.clamp(-LENGTH / 2.0, LENGTH / 2.0);
        self.center + self.axis() * along + self.normal() * (side * THICKNESS / 2.0)
    }

    /// The ruler moved to put its middle at `center`, kept on a slide of ratio `ratio`.
    pub(crate) fn placed(mut self, center: Pos2, ratio: f32) -> Ruler {
        self.center = pos2(
            center.x.clamp(0.0, ratio.max(0.1)),
            center.y.clamp(0.0, 1.0),
        );
        self
    }

    /// The ruler turned by a gesture by `radians`.
    pub(crate) fn turned_by(mut self, radians: f32) -> Ruler {
        if radians.is_finite() {
            self.turned += radians;
            self.exact = false;
        }
        self
    }

    /// The ruler turned by a key a step toward `clockwise` or against it: one degree, or the
    /// next multiple of 15° when `coarse`; the angle is then exactly that.
    pub(crate) fn stepped(mut self, clockwise: bool, coarse: bool) -> Ruler {
        let now = self.angle().to_degrees();
        let sign = if clockwise { 1.0 } else { -1.0 };
        let next = if coarse {
            let multiples = now / COARSE_STEP;
            // From a multiple to the next one; from between two to the nearer one in that
            // direction.
            let to = if clockwise {
                (multiples + 1e-3).floor() + 1.0
            } else {
                (multiples - 1e-3).ceil() - 1.0
            };
            to * COARSE_STEP
        } else {
            now.round() + sign * FINE_STEP
        };
        self.turned = radians(next);
        self.exact = true;
        self
    }
}

/// A stroke following a ruler's edge: the ruler as it stood when the stroke started, so turning
/// it on halfway leaves the stroke where it was, and the edge's side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Edge {
    ruler: Ruler,
    side: f32,
}

impl Edge {
    /// The edge of `ruler` a stroke started at `p` follows, if it follows one.
    pub(crate) fn at(ruler: &Ruler, p: Pos2) -> Option<Edge> {
        ruler.edge_at(p).map(|side| Edge {
            ruler: *ruler,
            side,
        })
    }

    /// Where a stroke passing `p` stands: on the edge.
    pub(crate) fn follow(&self, p: Pos2) -> Pos2 {
        self.ruler.on_edge(self.side, p)
    }
}

/// The marks along a ruler's edge: where each stands from the bar's left end in slide heights
/// and how long it is as a share of the thickness (`tick` 0 a millimetre's, 1 five, 2 a
/// centimetre's, which is also numbered). `mm` is a millimetre in slide heights; marks closer
/// than `min_gap` apart are left out, a millimetre's before a centimetre's.
pub(crate) fn marks(mm: f32, min_gap: f32) -> Vec<(f32, usize)> {
    if !(mm.is_finite() && mm > 0.0) {
        return Vec::new();
    }
    let count = (LENGTH / mm).floor() as usize;
    (0..=count.min(1000))
        .filter_map(|i| {
            let tick = match i {
                _ if i % 10 == 0 => 2,
                _ if i % 5 == 0 => 1,
                _ => 0,
            };
            let keep = match tick {
                0 => mm >= min_gap,
                1 => mm * 5.0 >= min_gap,
                _ => mm * 10.0 >= min_gap,
            };
            keep.then_some((i as f32 * mm, tick))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> Ruler {
        Ruler::centred(16.0 / 9.0)
    }

    #[test]
    fn a_level_ruler_lies_in_the_slide_s_middle_and_holds_its_body_only() {
        let r = level();
        assert_eq!(r.center, pos2(16.0 / 18.0, 0.5));
        assert_eq!(r.degrees(), 0);
        assert!(r.contains(r.center));
        assert!(!r.contains(r.center + vec2(0.0, 0.06)));
        assert!(!r.contains(r.center + vec2(0.6, 0.0)));
    }

    #[test]
    fn a_stroke_started_beside_a_long_edge_follows_it_and_stops_at_the_ends() {
        let r = level();
        let above = r.center + vec2(0.1, -(THICKNESS / 2.0 + 0.01));
        assert_eq!(r.edge_at(above), Some(-1.0));
        let on = r.on_edge(-1.0, above + vec2(0.0, -0.005));
        assert!((on.y - (0.5 - THICKNESS / 2.0)).abs() < 1e-5, "{on:?}");
        // Past the end, the stroke stays at the end.
        let far = r.on_edge(-1.0, r.center + vec2(5.0, -0.06));
        assert!((far.x - (r.center.x + LENGTH / 2.0)).abs() < 1e-5);
        // Too far from the edge, on the body, and past the end by more than the reach: none.
        assert_eq!(r.edge_at(r.center + vec2(0.0, -0.2)), None);
        assert_eq!(r.edge_at(r.center), None);
        assert_eq!(r.edge_at(r.center + vec2(LENGTH / 2.0 + 0.05, -0.05)), None);
    }

    #[test]
    fn a_turned_ruler_is_followed_along_its_turned_edge() {
        let r = level()
            .stepped(true, true)
            .stepped(true, true)
            .stepped(true, true);
        assert_eq!(r.degrees(), 45);
        let p = r.center + r.normal() * (THICKNESS / 2.0 + 0.01) + r.axis() * 0.2;
        let side = r.edge_at(p).unwrap();
        let on = r.on_edge(side, p);
        let local = r.local(on);
        assert!((local.y - THICKNESS / 2.0).abs() < 1e-5 && (local.x - 0.2).abs() < 1e-5);
        // Two points on the edge give a line at the ruler's angle.
        let a = r.on_edge(side, r.center - r.axis() * 0.3);
        let b = r.on_edge(side, r.center + r.axis() * 0.3);
        let angle = libm::atan2f(b.y - a.y, b.x - a.x).to_degrees();
        assert!((angle - 45.0).abs() < 1e-3, "{angle}");
    }

    #[test]
    fn keys_turn_by_a_degree_or_to_the_next_multiple_of_fifteen_and_hold_it() {
        let r = level().stepped(true, false);
        assert_eq!(r.degrees(), 1);
        let r = r.stepped(true, false).stepped(true, false);
        assert_eq!(r.degrees(), 3, "the magnet does not hold a key's angle");
        let r = r.stepped(true, true);
        assert_eq!(r.degrees(), 15);
        let r = r.stepped(true, true);
        assert_eq!(r.degrees(), 30);
        let r = r
            .stepped(false, true)
            .stepped(false, true)
            .stepped(false, true);
        assert_eq!(r.degrees(), 165, "turning back past 0 wraps within 180");
        let r = level().stepped(false, false);
        assert_eq!(r.degrees(), 179);
    }

    #[test]
    fn a_gesture_is_drawn_at_a_multiple_of_fifteen_within_the_magnet_and_turns_on_past_it() {
        let r = level().turned_by(radians(14.0));
        assert_eq!(r.degrees(), 15);
        let r = r.turned_by(radians(0.3));
        assert_eq!(r.degrees(), 15, "14.3, within the magnet");
        let r = r.turned_by(radians(4.0));
        assert_eq!(
            r.degrees(),
            18,
            "18.3, past the magnet's reach it follows the gesture"
        );
        assert_eq!(level().turned_by(f32::NAN).degrees(), 0);
        assert_eq!(level().turned_by(f32::INFINITY).degrees(), 0);
    }

    #[test]
    fn a_ruler_is_placed_within_the_slide() {
        let r = level().placed(pos2(-3.0, 9.0), 16.0 / 9.0);
        assert_eq!(r.center, pos2(0.0, 1.0));
    }

    #[test]
    fn the_marks_are_a_millimetre_five_and_a_centimetre_and_thin_out_when_close() {
        let mm = 1.0 / 190.5;
        let all = marks(mm, 0.0);
        assert_eq!(all[0], (0.0, 2));
        assert_eq!(all[5].1, 1);
        assert_eq!(all[1].1, 0);
        assert!(all.len() > 150);
        let thin = marks(mm, 0.02);
        assert!(
            thin.iter().all(|(_, t)| *t >= 1),
            "millimetres left out first"
        );
        assert!(marks(0.0, 0.0).is_empty() && marks(f32::NAN, 0.0).is_empty());
    }

    #[test]
    fn a_stroke_edge_keeps_the_ruler_as_it_stood() {
        let r = level();
        let edge = Edge::at(&r, r.center + vec2(0.0, -0.06)).unwrap();
        let moved = r.stepped(true, true);
        assert_ne!(moved.degrees(), r.degrees());
        let p = edge.follow(r.center + vec2(0.2, -0.3));
        assert!((p.y - (0.5 - THICKNESS / 2.0)).abs() < 1e-5, "{p:?}");
    }
}
