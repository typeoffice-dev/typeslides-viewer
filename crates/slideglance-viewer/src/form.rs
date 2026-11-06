//! The window's form (viewer.md 「너비 등급과 터치 배치」), read in one place each frame: the
//! input kind the host reports ([`Viewer::set_touch_input`]), the width of the window (on the
//! web the visible viewport) and the size orientation and the phone class are read from (on the
//! web the layout viewport, [`Viewer::set_layout_size`]), and the status bar height the
//! settings chose. The look's widgets read their sizes from it and the screens their layout
//! variant; nothing else asks about touch. The window is the whole viewport, the safe-area
//! insets in it too: they move the bars' content, not the window's class.
//!
//! Live editing: the form depends on the window alone, so an edit of the presentation changes
//! nothing of it; a change of the form redraws the frame and rebuilds no slide.

use egui::{Context, Event, Vec2};
use slideglance_look::form::{Form, InputKind};
use slideglance_look::tokens::touch::LONG_PRESS;

use crate::Viewer;

/// How much shorter than the layout viewport the window must stand for the on-screen keyboard
/// to be up: more than a browser's bars take.
const KEYBOARD: f32 = 120.0;

impl Viewer {
    /// Sets the size the orientation and the phone class are read from where it differs from
    /// the window's (the web's layout viewport, which the on-screen keyboard does not shorten);
    /// `None` reads them from the window.
    pub fn set_layout_size(&mut self, size: Option<Vec2>) {
        self.layout_size = size;
    }

    /// Follows the touch screen of a desktop window from the events of the frame `ctx` last ran:
    /// a finger on the window (winit reports one wherever the operating system has a touch
    /// screen for the window: Windows, X11 and Wayland) makes the main input touch, and a pointer
    /// that moves or presses with no finger in the same frame (a mouse or a trackpad, whose
    /// events the touch screen's own emulated pointer events never come without) makes it the
    /// pointer again. A frame with neither leaves the input as it was. The web reads its input
    /// from the page instead ([`Viewer::set_touch_input`]).
    pub fn follow_touch_events(&mut self, ctx: &Context) {
        let (finger, pointer) = ctx.input(|i| {
            let finger = i.events.iter().any(|e| matches!(e, Event::Touch { .. }));
            let pointer = i
                .events
                .iter()
                .any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }));
            (finger, pointer)
        });
        match (finger, pointer) {
            (true, _) => self.set_touch_input(true),
            (false, true) => self.set_touch_input(false),
            (false, false) => {}
        }
    }

    /// The window's form this frame.
    #[must_use]
    pub fn form(&self) -> Form {
        self.form
    }

    /// Whether the on-screen keyboard is up: the window stands well shorter than the layout
    /// viewport it was read against.
    pub(crate) fn keyboard_up(&self) -> bool {
        self.layout_size
            .is_some_and(|layout| layout.y - self.window_height > KEYBOARD)
    }

    /// Reads the form from `ctx`'s window and hands it to the look's widgets.
    pub(crate) fn read_form(&mut self, ctx: &Context) {
        let window = ctx.viewport_rect().size();
        self.window_height = window.y;
        let input = match self.touch_input {
            true => InputKind::Touch,
            false => InputKind::Pointer,
        };
        let form = Form::of(input, window.x, self.layout_size.unwrap_or(window))
            .with_status(self.settings.status_bar);
        // A press held as long as a long press is no click on a touch screen: it shows the
        // name of what it holds (the tooltip) and runs nothing (viewer.md 「터치 제스처」).
        if form.touch() != self.form.touch() || !self.form_read {
            ctx.options_mut(|o| {
                o.input_options.max_click_duration = match form.touch() {
                    true => LONG_PRESS,
                    false => self.pointer_click_duration,
                };
            });
        }
        self.form = form;
        self.form_read = true;
        form.store(ctx);
    }
}
