//! How far an arrow key moves the selected elements, as PowerPoint moves them: one screen
//! point at the scale the page is drawn at, whatever the zoom, and further while a key is
//! held down (PowerPoint 16.114 moved a shape 1 pt at 100 %, 2 pt at 50 % and 0.5 pt at 200 % per press, ⌘ and ⌃ held alike).
//!
//! A press that follows the one before it within [`SERIES`] seconds counts on in one series:
//! the press numbered `n` of a series moves `min(MOST, (n + 2) / 3)` screen points, so a
//! single press moves one and a key held down speeds up by a point every third repeat
//! (measured in PowerPoint 16.114 at zoom 100: 36 presses 40 ms apart moved a shape 225 pt, which
//! the top of 10 gives and 234 pt without it; six presses 100 to 130 ms apart moved 9 pt and six
//! 140 ms or more apart mostly 6 pt, `testing/powerpoint-probes/nudge-series` in the builder).  ⌘ and ⌃
//! move the same distance. With the document's grid on, a press goes to the grid instead
//! ([`crate::edit::Grid`]), ⌘ held alike (measured in PowerPoint 16.114).

/// The most seconds between two presses of one series: between the 130 ms that ran on in every
/// round PowerPoint 16.114 was measured at and the 140 ms that ended the series in most.
pub const SERIES: f64 = 0.135;

/// The most screen points one press of a series moves.
pub const MOST: u32 = 10;

/// The scale the slide is drawn at and the series of arrow presses running.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nudge {
    /// Screen points a slide px is drawn at; none before the canvas draws the slide.
    scale: Option<f64>,
    /// The input clock now, in seconds.
    now: f64,
    /// When the last press of the series came, and how many presses it holds.
    series: Option<(f64, u32)>,
}

impl Nudge {
    /// Takes the scale the slide is drawn at (screen points a slide px) and the input clock
    /// (seconds) the frame's events come at; the canvas calls it before it hands them on.
    pub fn at(&mut self, scale: f64, now: f64) {
        self.scale = (scale.is_finite() && scale > 0.0).then_some(scale);
        self.now = now;
    }

    /// The slide px a press now moves: the press counted into the series running, or the
    /// first of a new one.
    pub(crate) fn step(&mut self) -> f64 {
        let count = match self.series {
            Some((last, count)) if (0.0..=SERIES).contains(&(self.now - last)) => count + 1,
            _ => 1,
        };
        self.series = Some((self.now, count));
        let points = f64::from(MOST.min(count.saturating_add(2) / 3));
        points / self.scale.unwrap_or(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_moves_one_screen_point_at_the_scale_the_slide_is_drawn_at() {
        let mut n = Nudge::default();
        assert_eq!(
            n.step(),
            1.0,
            "a slide px a point before the slide is drawn"
        );
        for (scale, px) in [(1.0, 1.0), (0.5, 2.0), (2.0, 0.5)] {
            n.at(scale, 10.0 * scale);
            assert_eq!(n.step(), px, "at {scale}");
        }
    }

    #[test]
    fn a_held_key_speeds_up_by_a_point_every_third_press_to_ten() {
        let mut n = Nudge::default();
        let mut moved = Vec::new();
        for i in 0..32 {
            n.at(1.0, f64::from(i) * 0.05);
            moved.push(n.step());
        }
        assert_eq!(&moved[..7], &[1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0]);
        assert_eq!(moved[27], 10.0);
        assert_eq!(moved[31], 10.0);
        // A pause longer than a series starts again from one point.
        n.at(1.0, 1.6 + SERIES + 0.01);
        assert_eq!(n.step(), 1.0);
    }

    /// Six presses 130 ms apart run on in one series (9 points), six 140 ms apart are single
    /// presses (6 points), as PowerPoint 16.114 moved a shape.
    #[test]
    fn presses_130_ms_apart_run_on_and_140_ms_apart_start_again() {
        let moved = |gap: f64| {
            let mut n = Nudge::default();
            (0..6)
                .map(|i| {
                    n.at(1.0, 10.0 + f64::from(i) * gap);
                    n.step()
                })
                .sum::<f64>()
        };
        assert_eq!(moved(0.130), 9.0);
        assert_eq!(moved(0.140), 6.0);
    }
}
