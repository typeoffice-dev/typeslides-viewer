//! When the slide show's tools bar shows, as PowerPoint 16 for Mac shows its slide show
//! controls (viewer.md 「보기」 슬라이드 쇼, measured on PowerPoint 16.114 by synthesized input
//! and screen captures):
//!
//! - the show's first frame shows the bar, which hides [`TOOLS_SHOWN`] after it;
//! - the pointer moving shows the bar until it has rested [`TOOLS_SHOWN`];
//! - a click, a key or a wheel turn leaves the bar as it was: a click that steps the show does
//!   not show it;
//! - the bar stays while the pointer is over it and hides [`TOOLS_SHOWN`] after it leaves;
//! - the bar shows and hides at once, without a fade, and the pointer hides with it.
//!
//! The bar also stays while one of its menus is open, since the menu hangs from its button.
//! A touch press shows the bar as a pointer move does (viewer.md 「터치」 쇼 도구). The state
//! reads egui's input time only, so a show standing still asks for one frame, when the bar hides.

use std::mem;

use crate::tokens::show::TOOLS_SHOWN;
use egui::{Event, Pos2, Rect};

/// Whether the show tools bar shows, and until when.
#[derive(Clone, Debug, Default)]
pub struct ToolsShown {
    /// egui's input time until which the bar shows, in seconds; `None` before the first frame.
    until: Option<f64>,
    /// Where the pointer was last seen, on the screen it was seen over: a pointer position on
    /// another screen (the window going to the whole screen) is no move.
    pointer: Option<(Pos2, Rect)>,
    /// Whether the last frame kept the bar ([`ToolsShown::hovered`]).
    kept: bool,
}

impl ToolsShown {
    /// Reads a frame's input at `now` over `screen`: the show's first frame, a pointer that
    /// moved and a touch show the bar; a press, a key and the wheel do not. A bar the last frame
    /// kept is there still, however long after it this one comes.
    pub fn read(&mut self, events: &[Event], screen: Rect, now: f64) {
        if self.until.is_none() {
            self.until = Some(now + TOOLS_SHOWN);
        }
        let mut stirred = mem::take(&mut self.kept);
        for event in events {
            match event {
                Event::PointerMoved(pos) => {
                    if let Some((was, on)) = self.pointer
                        && on == screen
                        && was != *pos
                    {
                        stirred = true;
                    }
                    self.pointer = Some((*pos, screen));
                }
                Event::Touch { .. } => stirred = true,
                _ => {}
            }
        }
        if stirred {
            self.stir(now);
        }
    }

    /// The pointer stands over the bar at `now`, or a menu of it is open: it keeps showing until
    /// the pointer has left it, or the menu closed, [`TOOLS_SHOWN`].
    pub fn hovered(&mut self, now: f64) {
        self.kept = true;
        self.stir(now);
    }

    fn stir(&mut self, now: f64) {
        self.until = Some(
            self.until
                .map_or(now + TOOLS_SHOWN, |u| u.max(now + TOOLS_SHOWN)),
        );
    }

    /// How long the bar still shows at `now`, in seconds; `None` while it is hidden.
    pub fn left(&self, now: f64) -> Option<f64> {
        self.until.filter(|u| now < *u).map(|u| u - now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{
        Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, TouchDeviceId, TouchId,
        TouchPhase, pos2, vec2,
    };

    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0))
    }

    fn moved(x: f32) -> Event {
        Event::PointerMoved(pos2(x, 500.0))
    }

    fn press() -> Event {
        Event::PointerButton {
            pos: pos2(900.0, 500.0),
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }
    }

    /// A tools state after the show's first frame at 0 and `TOOLS_SHOWN` of rest, with the
    /// pointer seen at x 900.
    fn rested() -> (ToolsShown, f64) {
        let mut tools = ToolsShown::default();
        tools.read(&[moved(900.0)], screen(), 0.0);
        let now = TOOLS_SHOWN + 0.5;
        tools.read(&[], screen(), now);
        assert_eq!(tools.left(now), None);
        (tools, now)
    }

    #[test]
    fn the_first_frame_shows_the_bar_for_the_idle_time() {
        let mut tools = ToolsShown::default();
        tools.read(&[], screen(), 10.0);
        assert_eq!(tools.left(10.0), Some(TOOLS_SHOWN));
        assert!(tools.left(10.0 + TOOLS_SHOWN - 0.01).is_some());
        assert_eq!(tools.left(10.0 + TOOLS_SHOWN), None);
    }

    #[test]
    fn a_click_does_not_show_the_bar() {
        let (mut tools, now) = rested();
        let release = Event::PointerButton {
            pos: pos2(900.0, 500.0),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        };
        // A click where the pointer already stands reports its place again, unmoved.
        tools.read(&[moved(900.0), press(), release], screen(), now);
        assert_eq!(tools.left(now), None);
    }

    #[test]
    fn a_pointer_move_shows_the_bar_until_it_rests() {
        let (mut tools, now) = rested();
        tools.read(&[moved(901.0)], screen(), now);
        assert_eq!(tools.left(now), Some(TOOLS_SHOWN));
        tools.read(&[moved(910.0)], screen(), now + 1.0);
        assert!(tools.left(now + TOOLS_SHOWN + 0.5).is_some());
        assert_eq!(tools.left(now + 1.0 + TOOLS_SHOWN), None);
    }

    #[test]
    fn the_idle_time_hides_the_bar() {
        let mut tools = ToolsShown::default();
        tools.read(&[moved(900.0)], screen(), 0.0);
        tools.read(&[moved(950.0)], screen(), 2.0);
        assert!(tools.left(2.0 + TOOLS_SHOWN - 0.01).is_some());
        assert_eq!(tools.left(2.0 + TOOLS_SHOWN), None);
    }

    #[test]
    fn the_bar_stays_while_the_pointer_is_over_it() {
        let (mut tools, now) = rested();
        tools.read(&[moved(40.0)], screen(), now);
        for t in 1..20 {
            let at = now + f64::from(t);
            assert!(tools.left(at).is_some(), "hidden at {at} while hovered");
            tools.hovered(at);
        }
        let left_at = now + 19.0;
        assert_eq!(tools.left(left_at + TOOLS_SHOWN), None);
    }

    #[test]
    fn a_late_frame_does_not_hide_the_bar_under_the_pointer() {
        let (mut tools, now) = rested();
        tools.read(&[moved(40.0)], screen(), now);
        tools.hovered(now);
        let late = now + TOOLS_SHOWN + 0.2;
        tools.read(&[], screen(), late);
        assert!(tools.left(late + TOOLS_SHOWN - 0.01).is_some());
        assert_eq!(tools.left(late + TOOLS_SHOWN), None);
    }

    #[test]
    fn keys_and_the_wheel_leave_the_bar_as_it_was() {
        let (mut tools, now) = rested();
        let key = Event::Key {
            key: Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -30.0),
            modifiers: Modifiers::NONE,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Trackpad,
        };
        tools.read(&[key.clone(), wheel.clone()], screen(), now);
        assert_eq!(tools.left(now), None);
        // Shown, a key does not hide it either.
        tools.read(&[moved(920.0)], screen(), now);
        tools.read(&[key, wheel], screen(), now + 1.0);
        assert!(tools.left(now + 1.0).is_some());
    }

    #[test]
    fn a_pointer_seen_over_another_screen_is_no_move() {
        let (mut tools, now) = rested();
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(2560.0, 1440.0));
        tools.read(&[moved(1200.0)], whole, now);
        assert_eq!(tools.left(now), None);
        tools.read(&[moved(1201.0)], whole, now + 0.1);
        assert!(tools.left(now + 0.1).is_some());
    }

    #[test]
    fn a_touch_shows_the_bar() {
        let (mut tools, now) = rested();
        let touch = Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(1),
            phase: TouchPhase::Start,
            pos: pos2(500.0, 500.0),
            force: None,
        };
        tools.read(&[touch], screen(), now);
        assert_eq!(tools.left(now), Some(TOOLS_SHOWN));
    }
}
