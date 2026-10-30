//! Touch gestures (viewer.md 「터치 제스처」): a finger moved and lifted read as a swipe, by the
//! distances of the touch tokens ([`crate::tokens::touch`]). A swipe that starts at the screen's
//! edge belongs to the browser and the system (back, switching apps) and is not read; a mouse
//! drag and a move of two fingers are no swipe.

use egui::{Event, Pos2, Rect, TouchId, TouchPhase};

use crate::tokens::touch::{
    DOUBLE_PRESS, DOUBLE_PRESS_REACH, EDGE, LONG_PRESS, LONG_PRESS_REACH, SWIPE, SWIPE_RATIO,
};

/// Which way a finger swiped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swipe {
    Left,
    Right,
    Up,
    Down,
}

impl Swipe {
    /// The swipe of a finger that touched at `from` and lifted at `to`, on `screen`; `None`
    /// when it moved too little, too much across its direction, or started at the edge.
    #[must_use]
    pub fn of(from: Pos2, to: Pos2, screen: Rect) -> Option<Swipe> {
        if !screen.shrink(EDGE).contains(from) {
            return None;
        }
        let d = to - from;
        let (along, across) = (d.x.abs(), d.y.abs());
        if along >= SWIPE && along >= SWIPE_RATIO * across {
            return Some(if d.x < 0.0 { Swipe::Left } else { Swipe::Right });
        }
        if across >= SWIPE && across >= SWIPE_RATIO * along {
            return Some(if d.y < 0.0 { Swipe::Up } else { Swipe::Down });
        }
        None
    }
}

/// The finger a swipe is read from, between the frames it moves in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Finger {
    id: TouchId,
    from: Pos2,
    at: Pos2,
}

/// Reads swipes from a frame's touch events, one finger at a time. Bound: one finger.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SwipeReader {
    finger: Option<Finger>,
    /// A second finger joined: the touch is no swipe until every finger has lifted.
    spoiled: bool,
    down: usize,
}

impl SwipeReader {
    /// The swipe the events of this frame end, on `screen`.
    pub fn read(&mut self, events: &[Event], screen: Rect) -> Option<Swipe> {
        let mut swiped = None;
        for event in events {
            let Event::Touch { id, phase, pos, .. } = event else {
                continue;
            };
            match phase {
                TouchPhase::Start => {
                    self.down += 1;
                    match self.finger {
                        None if !self.spoiled => {
                            self.finger = Some(Finger {
                                id: *id,
                                from: *pos,
                                at: *pos,
                            });
                        }
                        _ => {
                            self.finger = None;
                            self.spoiled = true;
                        }
                    }
                }
                TouchPhase::Move => {
                    if let Some(f) = &mut self.finger
                        && f.id == *id
                    {
                        f.at = *pos;
                    }
                }
                TouchPhase::End | TouchPhase::Cancel => {
                    self.down = self.down.saturating_sub(1);
                    if let Some(f) = self.finger
                        && f.id == *id
                    {
                        self.finger = None;
                        if *phase == TouchPhase::End {
                            swiped = Swipe::of(f.from, *pos, screen);
                        }
                    }
                    if self.down == 0 {
                        self.spoiled = false;
                    }
                }
            }
        }
        swiped
    }
}

/// A press of one finger that lifted where it touched, soon: the start of a double press.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    at: Pos2,
    time: f64,
}

/// Reads double presses from a frame's touch events: two presses at most [`DOUBLE_PRESS`]
/// seconds and [`DOUBLE_PRESS_REACH`] points apart, each lifted within [`LONG_PRESS_REACH`] of
/// where it touched and before a long press. Bound: one press kept.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DoublePressReader {
    down: Option<Press>,
    last: Option<Press>,
}

impl DoublePressReader {
    /// Whether the events of this frame, at `time`, end a double press inside `area`.
    pub fn read(&mut self, events: &[Event], time: f64, area: Rect) -> bool {
        let mut pressed = false;
        for event in events {
            let Event::Touch { phase, pos, .. } = event else {
                continue;
            };
            match phase {
                TouchPhase::Start => {
                    self.down = area.contains(*pos).then_some(Press { at: *pos, time });
                }
                TouchPhase::Move => {
                    if self
                        .down
                        .is_some_and(|d| d.at.distance(*pos) > LONG_PRESS_REACH)
                    {
                        self.down = None;
                        self.last = None;
                    }
                }
                TouchPhase::End => {
                    let Some(down) = self.down.take() else {
                        continue;
                    };
                    if time - down.time >= LONG_PRESS || down.at.distance(*pos) > LONG_PRESS_REACH {
                        self.last = None;
                        continue;
                    }
                    match self.last {
                        Some(last)
                            if time - last.time <= DOUBLE_PRESS
                                && last.at.distance(down.at) <= DOUBLE_PRESS_REACH =>
                        {
                            pressed = true;
                            self.last = None;
                        }
                        _ => self.last = Some(Press { at: down.at, time }),
                    }
                }
                TouchPhase::Cancel => {
                    self.down = None;
                    self.last = None;
                }
            }
        }
        pressed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{TouchDeviceId, pos2, vec2};

    fn screen() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 768.0))
    }

    #[test]
    fn a_swipe_moves_far_enough_mostly_one_way_and_not_from_the_edge() {
        let s = screen();
        let at = pos2(500.0, 400.0);
        assert_eq!(Swipe::of(at, at + vec2(-32.0, 0.0), s), Some(Swipe::Left));
        assert_eq!(
            Swipe::of(at, at + vec2(-31.0, 0.0), s),
            None,
            "under 32 points"
        );
        assert_eq!(Swipe::of(at, at + vec2(40.0, 20.0), s), Some(Swipe::Right));
        assert_eq!(
            Swipe::of(at, at + vec2(40.0, 21.0), s),
            None,
            "not twice as far"
        );
        assert_eq!(Swipe::of(at, at + vec2(0.0, 50.0), s), Some(Swipe::Down));
        assert_eq!(
            Swipe::of(pos2(10.0, 400.0), pos2(200.0, 400.0), s),
            None,
            "from the edge"
        );
        assert_eq!(
            Swipe::of(pos2(17.0, 400.0), pos2(200.0, 400.0), s),
            Some(Swipe::Right)
        );
    }

    fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(id),
            phase,
            pos,
            force: None,
        }
    }

    #[test]
    fn two_quick_presses_near_each_other_are_a_double_press() {
        let mut r = DoublePressReader::default();
        let s = screen();
        let at = pos2(500.0, 400.0);
        assert!(!r.read(&[touch(1, TouchPhase::Start, at)], 0.0, s));
        assert!(!r.read(&[touch(1, TouchPhase::End, at)], 0.1, s));
        assert!(!r.read(&[touch(2, TouchPhase::Start, at + vec2(10.0, 0.0))], 0.2, s));
        assert!(r.read(&[touch(2, TouchPhase::End, at + vec2(10.0, 0.0))], 0.3, s));
        // Too far apart in time, then in place.
        r.read(&[touch(3, TouchPhase::Start, at)], 1.0, s);
        r.read(&[touch(3, TouchPhase::End, at)], 1.1, s);
        r.read(&[touch(4, TouchPhase::Start, at)], 1.5, s);
        assert!(
            !r.read(&[touch(4, TouchPhase::End, at)], 1.6, s),
            "over 0.3 s"
        );
        r.read(&[touch(5, TouchPhase::Start, at + vec2(30.0, 0.0))], 1.7, s);
        assert!(
            !r.read(&[touch(5, TouchPhase::End, at + vec2(30.0, 0.0))], 1.8, s),
            "over 22 points"
        );
    }

    #[test]
    fn one_finger_swipes_and_a_second_finger_spoils_the_touch() {
        let mut r = SwipeReader::default();
        let s = screen();
        assert_eq!(
            r.read(&[touch(1, TouchPhase::Start, pos2(600.0, 300.0))], s),
            None
        );
        assert_eq!(
            r.read(&[touch(1, TouchPhase::Move, pos2(500.0, 305.0))], s),
            None
        );
        assert_eq!(
            r.read(&[touch(1, TouchPhase::End, pos2(480.0, 305.0))], s),
            Some(Swipe::Left)
        );
        let two = [
            touch(1, TouchPhase::Start, pos2(600.0, 300.0)),
            touch(2, TouchPhase::Start, pos2(700.0, 300.0)),
        ];
        assert_eq!(r.read(&two, s), None);
        let lift = [
            touch(1, TouchPhase::End, pos2(400.0, 300.0)),
            touch(2, TouchPhase::End, pos2(500.0, 300.0)),
        ];
        assert_eq!(r.read(&lift, s), None, "two fingers are no swipe");
        r.read(&[touch(3, TouchPhase::Start, pos2(600.0, 300.0))], s);
        assert_eq!(
            r.read(&[touch(3, TouchPhase::End, pos2(700.0, 300.0))], s),
            Some(Swipe::Right),
            "the next touch reads again"
        );
    }
}
