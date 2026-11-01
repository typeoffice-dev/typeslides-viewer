//! The touch gestures as inputs of the command table (viewer.md 「터치 제스처」): a gesture read
//! from the frame's touches is looked up in [`GESTURES`] for the view shown and its command runs
//! through [`Viewer::run`], which refuses it where the table disables it. A pinch or a spread in
//! the normal view changes the scale in proportion to the fingers' distance, held within
//! `ZOOM_STEPS`' ends, as its 「확대」 · 「축소」 row says; in the show the same gestures run their
//! rows once each time the fingers pass the table's distances.

use egui::{Context, Rect};
use slideglance_canvas::ZOOM_STEPS;
use slideglance_look::gesture::Swipe;

use crate::Viewer;
use crate::commands::{Command, Gesture, gesture_command};

impl Viewer {
    /// Runs the command the table gives `gesture` in the view shown; whether one ran.
    pub(crate) fn gesture(&mut self, ctx: &Context, gesture: Gesture) -> bool {
        match gesture_command(self.view, gesture) {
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
            let double = self.double_presses.read(&i.events, i.time, area);
            let pinch = i
                .multi_touch()
                .filter(|m| area.contains(m.center_pos))
                .map(|m| m.zoom_delta);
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
        let Some(command) = gesture_command(self.view, gesture) else {
            return;
        };
        if !matches!(command, Command::ZoomIn | Command::ZoomOut) || !self.enabled(command) {
            return;
        }
        let (Some(&least), Some(&most)) = (ZOOM_STEPS.first(), ZOOM_STEPS.last()) else {
            return;
        };
        let scale = (self.shown_scale() * factor).clamp(least, most);
        self.zoom_to(scale);
    }
}
