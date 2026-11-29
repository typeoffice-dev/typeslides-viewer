//! Scrolling that turns pages (viewer.md 「스크롤로 슬라이드 넘기기」), as PowerPoint for Mac
//! 16.114 does over a slide that fits its space and in a show. The rules and constants were
//! measured by posting CGEvent scroll events to PowerPoint (line and pixel units, with scroll
//! and momentum phases) and reading the slide shown after each burst:
//!
//! - a wheel notch (a line or page event) turns one page, however many lines it carries, with
//!   no pause between notches (two notches 26 ms apart turn two pages);
//! - a precise (trackpad) gesture adds its vertical points up, signed, from the event that
//!   starts it, and turns one page when the sum reaches [`PRECISE_PAGE`] on a later event of
//!   the gesture or at its end; the sum then starts again from zero, and a new gesture starts
//!   from zero too;
//! - after a precise turn the next one waits [`PRECISE_REST`], though the points scrolled in
//!   that time still count;
//! - momentum (the glide after the fingers lift) turns no page;
//! - in normal view sideways scrolling turns no page; in a show a sideways notch turns one, as
//!   a vertical one does.

use egui::{Event, MouseWheelSource, MouseWheelUnit, TouchPhase};

/// The points a precise gesture scrolls before it turns a page: 49 turned none and 50 one,
/// in one event and in steps alike.
pub const PRECISE_PAGE: f32 = 50.0;

/// The seconds between two pages a precise gesture turns: events 136 ms apart turned every
/// other page, 146 ms apart every page.
pub const PRECISE_REST: f64 = 0.14;

/// A page a scroll turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Next,
    Previous,
}

impl Turn {
    /// Scrolling down (content moving up, a negative delta) turns to the next page.
    fn of(delta: f32) -> Turn {
        if delta < 0.0 {
            Turn::Next
        } else {
            Turn::Previous
        }
    }
}

/// Which scrolling turns pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pages {
    /// Normal view: vertical notches and precise vertical gestures.
    Normal,
    /// A show: notches either way; precise gestures turn none.
    Show,
}

/// Reads page turns from a frame's scroll events. Bound: one sum and one time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelPager {
    sum: f32,
    turned_at: Option<f64>,
}

impl WheelPager {
    /// The pages the scroll events of this frame turn, in order, at input time `now`. A host
    /// passes only the events of a frame in which the pointer is over the paged area.
    pub fn read(&mut self, events: &[Event], now: f64, pages: Pages) -> Vec<Turn> {
        let mut turns = Vec::new();
        for event in events {
            let Event::MouseWheel {
                unit,
                delta,
                phase,
                source,
                modifiers,
            } = event
            else {
                continue;
            };
            // ⌘ or Ctrl with the wheel zooms; it turns no page.
            if modifiers.command || modifiers.ctrl {
                continue;
            }
            let notch = matches!(unit, MouseWheelUnit::Line | MouseWheelUnit::Page);
            match (notch, source) {
                (_, MouseWheelSource::Momentum) => {}
                (true, _) => {
                    let along = match pages {
                        Pages::Normal => delta.y,
                        Pages::Show if delta.y != 0.0 => delta.y,
                        Pages::Show => delta.x,
                    };
                    if along != 0.0 {
                        turns.push(Turn::of(along));
                    }
                }
                (false, _) if pages == Pages::Show => {}
                (false, _) => match phase {
                    TouchPhase::Start => self.sum = delta.y,
                    TouchPhase::Move | TouchPhase::End => {
                        self.sum += delta.y;
                        let rested = self.turned_at.is_none_or(|t| now - t >= PRECISE_REST);
                        if self.sum.abs() >= PRECISE_PAGE && rested {
                            turns.push(Turn::of(self.sum));
                            self.sum = 0.0;
                            self.turned_at = Some(now);
                        }
                        if *phase == TouchPhase::End {
                            self.sum = 0.0;
                        }
                    }
                    TouchPhase::Cancel => self.sum = 0.0,
                },
            }
        }
        turns
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, vec2};

    fn notch(dx: f32, dy: f32) -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(dx, dy),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }
    }

    fn precise(phase: TouchPhase, dy: f32) -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, dy),
            phase,
            source: MouseWheelSource::Trackpad,
            modifiers: Modifiers::NONE,
        }
    }

    fn glide(phase: TouchPhase, dy: f32) -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, dy),
            phase,
            source: MouseWheelSource::Momentum,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn a_notch_turns_one_page_whatever_its_lines_and_without_a_rest() {
        let mut p = WheelPager::default();
        assert_eq!(
            p.read(&[notch(0.0, -1.0)], 0.0, Pages::Normal),
            [Turn::Next]
        );
        assert_eq!(
            p.read(&[notch(0.0, -3.0)], 0.01, Pages::Normal),
            [Turn::Next]
        );
        assert_eq!(
            p.read(&[notch(0.0, 1.0), notch(0.0, 1.0)], 0.02, Pages::Normal),
            [Turn::Previous, Turn::Previous]
        );
    }

    #[test]
    fn a_sideways_notch_turns_a_page_only_in_a_show() {
        let mut p = WheelPager::default();
        assert!(p.read(&[notch(-1.0, 0.0)], 0.0, Pages::Normal).is_empty());
        assert_eq!(p.read(&[notch(-1.0, 0.0)], 0.0, Pages::Show), [Turn::Next]);
        assert_eq!(
            p.read(&[notch(1.0, 0.0)], 0.0, Pages::Show),
            [Turn::Previous]
        );
    }

    #[test]
    fn small_precise_deltas_turn_nothing_below_the_threshold() {
        let mut p = WheelPager::default();
        let mut events = vec![precise(TouchPhase::Start, -6.0)];
        events.extend((0..7).map(|_| precise(TouchPhase::Move, -6.0)));
        events.push(precise(TouchPhase::End, 0.0));
        assert!(p.read(&events, 0.0, Pages::Normal).is_empty(), "48 points");
        let events = [
            precise(TouchPhase::Start, -7.0),
            precise(TouchPhase::Move, -43.0),
        ];
        assert_eq!(
            p.read(&events, 1.0, Pages::Normal),
            [Turn::Next],
            "50 points"
        );
    }

    #[test]
    fn the_sum_starts_again_after_a_turn_and_with_each_gesture() {
        let mut p = WheelPager::default();
        let events = [
            precise(TouchPhase::Start, 0.0),
            precise(TouchPhase::Move, -90.0),
        ];
        assert_eq!(p.read(&events, 0.0, Pages::Normal), [Turn::Next]);
        // 90 turned a page and left nothing over: 20 more stays under 50.
        assert!(
            p.read(&[precise(TouchPhase::Move, -20.0)], 0.5, Pages::Normal)
                .is_empty()
        );
        p.read(&[precise(TouchPhase::End, 0.0)], 0.6, Pages::Normal);
        // Two gestures of 40 each turn nothing.
        let half = [
            precise(TouchPhase::Start, -10.0),
            precise(TouchPhase::Move, -30.0),
            precise(TouchPhase::End, 0.0),
        ];
        assert!(p.read(&half, 1.0, Pages::Normal).is_empty());
        assert!(p.read(&half, 1.5, Pages::Normal).is_empty());
    }

    #[test]
    fn a_change_of_direction_takes_points_back() {
        let mut p = WheelPager::default();
        let events = [
            precise(TouchPhase::Start, -60.0),
            precise(TouchPhase::Move, 60.0),
            precise(TouchPhase::End, 0.0),
        ];
        assert!(p.read(&events, 0.0, Pages::Normal).is_empty());
        let events = [
            precise(TouchPhase::Start, -40.0),
            precise(TouchPhase::Move, 8.0),
            precise(TouchPhase::Move, -40.0),
        ];
        assert_eq!(p.read(&events, 1.0, Pages::Normal), [Turn::Next], "72 net");
    }

    #[test]
    fn the_start_event_counts_but_turns_only_on_a_later_event() {
        let mut p = WheelPager::default();
        assert!(
            p.read(&[precise(TouchPhase::Start, -60.0)], 0.0, Pages::Normal)
                .is_empty()
        );
        assert_eq!(
            p.read(&[precise(TouchPhase::End, 0.0)], 0.4, Pages::Normal),
            [Turn::Next]
        );
    }

    #[test]
    fn precise_turns_rest_between_pages_while_points_still_count() {
        let mut p = WheelPager::default();
        p.read(&[precise(TouchPhase::Start, 0.0)], 0.0, Pages::Normal);
        assert_eq!(
            p.read(&[precise(TouchPhase::Move, -60.0)], 0.0, Pages::Normal),
            [Turn::Next]
        );
        assert!(
            p.read(&[precise(TouchPhase::Move, -60.0)], 0.1, Pages::Normal)
                .is_empty()
        );
        assert_eq!(
            p.read(&[precise(TouchPhase::Move, -1.0)], 0.14, Pages::Normal),
            [Turn::Next]
        );
    }

    #[test]
    fn momentum_turns_no_page_and_a_gesture_turns_at_most_its_rested_pages() {
        let mut p = WheelPager::default();
        let mut events = vec![
            precise(TouchPhase::Start, -10.0),
            precise(TouchPhase::End, -30.0),
        ];
        events.push(glide(TouchPhase::Start, -20.0));
        events.extend((0..40).map(|_| glide(TouchPhase::Move, -20.0)));
        events.push(glide(TouchPhase::End, 0.0));
        assert!(p.read(&events, 0.0, Pages::Normal).is_empty());
        // 1200 points in one burst turn one page: the rest holds the others back.
        let mut fast = vec![precise(TouchPhase::Start, -40.0)];
        fast.extend((0..29).map(|_| precise(TouchPhase::Move, -40.0)));
        assert_eq!(p.read(&fast, 5.0, Pages::Normal), [Turn::Next]);
    }

    #[test]
    fn precise_gestures_turn_no_page_in_a_show_and_zoom_keys_turn_none() {
        let mut p = WheelPager::default();
        let events = [
            precise(TouchPhase::Start, 0.0),
            precise(TouchPhase::Move, -200.0),
        ];
        assert!(p.read(&events, 0.0, Pages::Show).is_empty());
        let zoom = Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::COMMAND,
        };
        assert!(p.read(&[zoom], 0.0, Pages::Normal).is_empty());
    }
}
