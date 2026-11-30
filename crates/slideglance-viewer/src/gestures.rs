//! The touch gestures as inputs of the command table (viewer.md 「터치 제스처」): a gesture read
//! from the frame's touches is looked up in [`GESTURES`] for the view shown and its command runs
//! through [`Viewer::run`], which refuses it where the table disables it. A pinch or a spread in
//! the normal view changes the scale in proportion to the fingers' distance, held within
//! `ZOOM_STEPS`' ends, as its 「확대」 · 「축소」 row says; in the show the same gestures run their
//! rows once each time the fingers pass the table's distances.

use egui::{Context, Event, MouseWheelUnit, Rect};
use typecore_canvas::ZOOM_STEPS;
use typecore_look::gesture::Swipe;

use crate::Viewer;
use crate::commands::{Command, Gesture, gesture_command};
use crate::dispatch::DispatchCore;
use typecore_commands::CoreCommand;

impl Viewer {
    /// Runs the command the table gives `gesture` in the view shown; whether one ran.
    pub(crate) fn gesture(&mut self, ctx: &Context, gesture: Gesture) -> bool {
        match gesture_command(self.slides.view, gesture) {
            Some(command) => self.run(ctx, command),
            None => false,
        }
    }

    /// A swipe as its gesture.
    pub(crate) fn swiped(&mut self, ctx: &Context, swipe: Swipe) -> bool {
        let gesture = match swipe {
            Swipe::Left => Gesture::SwipeLeft,
            Swipe::Right => Gesture::SwipeRight,
            Swipe::Up => Gesture::SwipeUp,
            Swipe::Down => Gesture::SwipeDown,
        };
        self.gesture(ctx, gesture)
    }

    /// The normal view's two-finger and double-press gestures over the slide area `area`: a
    /// double press is 「창에 맞춤」, two fingers change the scale in proportion to their
    /// distance where the table's 「확대」 · 「축소」 rows are enabled.
    pub(crate) fn slide_gestures(&mut self, ctx: &Context, area: Rect, doubles: bool) {
        let (double, pinch) = ctx.input(|i| {
            let double = self.app.double_presses.read(&i.events, i.time, area);
            let pinch = i
                .multi_touch()
                .filter(|m| area.contains(m.center_pos))
                .map(|m| m.zoom_delta);
            // ⌘ with a scroll over the slide is a pinch as well.
            let wheel = i
                .pointer
                .hover_pos()
                .filter(|p| area.contains(*p))
                .and_then(|_| command_wheel_factor(&i.events));
            let pinch = match (pinch, wheel) {
                (None, None) => None,
                (a, b) => Some(a.unwrap_or(1.0) * b.unwrap_or(1.0)),
            };
            (double, pinch)
        });
        // A finger that draws makes two quick presses two dots, not 「창에 맞춤」.
        if double && doubles {
            self.gesture(ctx, Gesture::DoublePress);
        }
        let Some(factor) = pinch.filter(|f| (*f - 1.0).abs() > f32::EPSILON) else {
            return;
        };
        let gesture = match factor > 1.0 {
            true => Gesture::Spread,
            false => Gesture::Pinch,
        };
        let Some(command) = gesture_command(self.slides.view, gesture) else {
            return;
        };
        if !matches!(
            command,
            Command::Core(CoreCommand::ZoomIn) | Command::Core(CoreCommand::ZoomOut)
        ) || !self.enabled(command)
        {
            return;
        }
        let (Some(&least), Some(&most)) = (ZOOM_STEPS.first(), ZOOM_STEPS.last()) else {
            return;
        };
        let scale = (self.shown_scale() * factor).clamp(least, most);
        self.zoom_to(scale);
    }
}

/// How many points of scroll make the scale grow by a factor of e.
const WHEEL_ZOOM_POINTS: f32 = 200.0;

/// What a notch of a wheel counts in points of scroll.
const WHEEL_LINE_POINTS: f32 = 50.0;

/// What a page of a wheel counts in points of scroll.
const WHEEL_PAGE_POINTS: f32 = 400.0;

/// The factor the scale changes by for the scroll events of a frame that hold ⌘ (or Ctrl): a
/// scroll up grows it, in proportion to the distance scrolled; `None` when no event holds the
/// modifier.
pub(crate) fn command_wheel_factor(events: &[Event]) -> Option<f32> {
    let mut points = None;
    for event in events {
        let Event::MouseWheel {
            unit,
            delta,
            modifiers,
            ..
        } = event
        else {
            continue;
        };
        if !(modifiers.command || modifiers.ctrl) {
            continue;
        }
        let each = match unit {
            MouseWheelUnit::Point => 1.0,
            MouseWheelUnit::Line => WHEEL_LINE_POINTS,
            MouseWheelUnit::Page => WHEEL_PAGE_POINTS,
        };
        *points.get_or_insert(0.0) += delta.y * each;
    }
    points.map(|p: f32| libm::expf(p / WHEEL_ZOOM_POINTS))
}

#[cfg(test)]
mod tests {
    use egui::{Modifiers, MouseWheelSource, TouchPhase, vec2};

    use super::*;

    fn wheel(unit: MouseWheelUnit, dy: f32, modifiers: Modifiers) -> Event {
        Event::MouseWheel {
            unit,
            delta: vec2(0.0, dy),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers,
        }
    }

    #[test]
    fn only_a_scroll_that_holds_command_or_control_changes_the_scale() {
        let plain = [wheel(MouseWheelUnit::Point, 100.0, Modifiers::NONE)];
        assert_eq!(command_wheel_factor(&plain), None);
        let up = command_wheel_factor(&[wheel(MouseWheelUnit::Point, 100.0, Modifiers::COMMAND)]);
        assert!(up.is_some_and(|f| f > 1.0), "{up:?}");
        let down = command_wheel_factor(&[wheel(MouseWheelUnit::Point, -100.0, Modifiers::CTRL)]);
        assert!(down.is_some_and(|f| f < 1.0), "{down:?}");
    }

    #[test]
    fn a_notch_counts_as_fifty_points_and_the_events_of_a_frame_add_up() {
        let notch = command_wheel_factor(&[wheel(MouseWheelUnit::Line, 1.0, Modifiers::COMMAND)]);
        let points =
            command_wheel_factor(&[wheel(MouseWheelUnit::Point, 50.0, Modifiers::COMMAND)]);
        assert_eq!(notch, points);
        let two = command_wheel_factor(&[
            wheel(MouseWheelUnit::Point, 50.0, Modifiers::COMMAND),
            wheel(MouseWheelUnit::Point, 50.0, Modifiers::COMMAND),
        ]);
        let one = command_wheel_factor(&[wheel(MouseWheelUnit::Point, 100.0, Modifiers::COMMAND)]);
        assert!((two.unwrap() - one.unwrap()).abs() < 1e-6);
    }
}
