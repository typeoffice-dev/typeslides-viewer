//! The path of the primary button's press as a frame's events tell it.
//!
//! A drawing tool is driven by what the pointer did, not by the widget's drag flags: a frame that
//! takes a press, its moves and its release together (a slow frame) reports no drag at all, and a
//! press in one frame with the moves and release in the next reports none either. The events of
//! each frame, in the order they came, give the same path however they fall into frames.

use egui::{Event, PointerButton, Pos2};

use super::aids::swept;

/// The most screen points between two places an eraser is tried at along its path.
const SWEEP_STEP: f32 = 3.0;

/// What the pointer did in one frame while a press that the tool owns was down.
#[derive(Debug, Default, PartialEq)]
pub struct Stretch {
    /// Where the pointer stood before this frame, when the press began in an earlier one.
    pub from: Option<Pos2>,
    /// The press began in this frame: `points[0]` is where.
    pub began: bool,
    /// The places the pointer took in this frame in order, from the press when it began here;
    /// the place it stands at when the frame holds no move of a press still down.
    pub points: Vec<Pos2>,
    /// The press ended in this frame.
    pub ended: bool,
}

impl Stretch {
    /// The places an eraser passes over in this frame: those the pointer took and those between
    /// them, since a fast pointer leaves strokes between two of its places.
    pub fn swept(&self) -> Vec<Pos2> {
        let mut from = self.from;
        let mut out = Vec::with_capacity(self.points.len());
        for &to in &self.points {
            out.extend(swept(from.unwrap_or(to), to, SWEEP_STEP));
            from = Some(to);
        }
        out
    }
}

/// Where a press owned by a tool stands from one frame to the next.
#[derive(Debug, Default)]
pub struct PointerPath {
    down: bool,
    last: Pos2,
}

impl PointerPath {
    /// Whether an owned press is down.
    #[cfg(test)]
    pub fn is_down(&self) -> bool {
        self.down
    }

    /// Lets go of a press (the tool changed, the view changed): its end is not told.
    pub fn drop_press(&mut self) {
        self.down = false;
    }

    /// Reads one frame's `events`. A press counts when `owns` says the place it came at belongs
    /// to the tool (the top layer there is the slide's and the place is on it); the moves and the
    /// release that follow count whatever they come over. Linear in the frame's events.
    pub fn read(&mut self, events: &[Event], owns: impl Fn(Pos2) -> bool) -> Stretch {
        let mut stretch = Stretch {
            from: self.down.then_some(self.last),
            ..Stretch::default()
        };
        for event in events {
            match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    self.down = owns(*pos);
                    if self.down {
                        stretch = Stretch {
                            from: None,
                            began: true,
                            points: vec![*pos],
                            ended: false,
                        };
                        self.last = *pos;
                    }
                }
                Event::PointerMoved(pos) if self.down => {
                    stretch.points.push(*pos);
                    self.last = *pos;
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } if self.down => {
                    stretch.points.push(*pos);
                    stretch.ended = true;
                    self.down = false;
                    self.last = *pos;
                }
                _ => {}
            }
        }
        stretch.points.dedup();
        if self.down && stretch.points.is_empty() {
            stretch.points.push(self.last);
        }
        stretch
    }
}

#[cfg(test)]
mod tests {
    use egui::{Modifiers, pos2};

    use super::*;

    fn press(x: f32, pressed: bool) -> Event {
        Event::PointerButton {
            pos: pos2(x, 0.0),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn moved(x: f32) -> Event {
        Event::PointerMoved(pos2(x, 0.0))
    }

    fn anywhere(_: Pos2) -> bool {
        true
    }

    #[test]
    fn a_press_moves_and_release_in_one_frame_are_one_stretch() {
        let mut path = PointerPath::default();
        let s = path.read(
            &[press(1.0, true), moved(2.0), moved(3.0), press(3.0, false)],
            anywhere,
        );
        assert!(s.began && s.ended);
        assert_eq!(s.points, [pos2(1.0, 0.0), pos2(2.0, 0.0), pos2(3.0, 0.0)]);
        assert!(!path.is_down());
    }

    #[test]
    fn a_press_in_one_frame_and_the_rest_in_the_next_are_one_path() {
        let mut path = PointerPath::default();
        let first = path.read(&[press(1.0, true)], anywhere);
        assert!(first.began && !first.ended);
        assert_eq!(first.points, [pos2(1.0, 0.0)]);
        assert!(path.is_down());
        let second = path.read(&[moved(2.0), moved(3.0), press(3.0, false)], anywhere);
        assert!(!second.began && second.ended);
        assert_eq!(second.points, [pos2(2.0, 0.0), pos2(3.0, 0.0)]);
    }

    #[test]
    fn a_frame_without_events_keeps_the_place_of_a_press_still_down() {
        let mut path = PointerPath::default();
        path.read(&[press(1.0, true), moved(4.0)], anywhere);
        let idle = path.read(&[], anywhere);
        assert_eq!(idle.points, [pos2(4.0, 0.0)]);
        assert!(!idle.began && !idle.ended);
    }

    /// However the moves fall into frames, an eraser passes over every place between them.
    #[test]
    fn an_eraser_passes_over_what_lies_between_two_places() {
        let close = |points: &[Pos2]| {
            points
                .windows(2)
                .all(|w| (w[1] - w[0]).length() <= SWEEP_STEP + 1e-3)
        };
        let mut path = PointerPath::default();
        let whole = path
            .read(&[press(0.0, true), press(40.0, false)], anywhere)
            .swept();
        assert_eq!(whole.first(), Some(&pos2(0.0, 0.0)));
        assert_eq!(whole.last(), Some(&pos2(40.0, 0.0)));
        assert!(close(&whole));

        let mut parted = path.read(&[press(0.0, true)], anywhere).swept();
        parted.extend(path.read(&[press(40.0, false)], anywhere).swept());
        assert_eq!(parted, whole);
    }

    #[test]
    fn a_press_the_tool_does_not_own_and_its_moves_are_nothing() {
        let mut path = PointerPath::default();
        let s = path.read(&[press(1.0, true), moved(2.0), press(2.0, false)], |_| {
            false
        });
        assert_eq!(s, Stretch::default());
        assert!(!path.is_down());
    }

    #[test]
    fn the_second_press_of_a_frame_is_the_one_that_counts() {
        let mut path = PointerPath::default();
        let s = path.read(
            &[
                press(1.0, true),
                press(1.0, false),
                press(5.0, true),
                moved(6.0),
            ],
            anywhere,
        );
        assert!(s.began && !s.ended);
        assert_eq!(s.points, [pos2(5.0, 0.0), pos2(6.0, 0.0)]);
    }
}
