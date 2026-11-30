//! The window's form (viewer.md 「너비 등급과 터치 배치」): the shared app's
//! ([`typecore_app::form::FormState`]), read each frame with the status bar height the viewer's
//! settings chose.

use egui::{Context, Vec2};
use typecore_look::form::Form;

use crate::App;
use crate::hooks::AppHooks;

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub(crate) trait FormCore: AppHooks {
    /// Reads the form from `ctx`'s window and hands it to the look's widgets.
    fn read_form(&mut self, ctx: &Context) {
        let status_bar = self.app_settings().status_bar();
        self.app_mut().window_form.read(ctx, status_bar);
    }
}

impl<H: AppHooks + ?Sized> FormCore for H {}

impl App {
    /// Sets the size the orientation and the phone class are read from where it differs from
    /// the window's (the web's layout viewport, which the on-screen keyboard does not shorten);
    /// `None` reads them from the window.
    pub fn set_layout_size(&mut self, size: Option<Vec2>) {
        self.window_form.set_layout_size(size);
    }

    /// Follows the touch screen of a desktop window from the events of the frame `ctx` last ran
    /// ([`typecore_app::form::FormState::follow_touch_events`]).
    pub fn follow_touch_events(&mut self, ctx: &Context) {
        self.window_form.follow_touch_events(ctx);
    }

    /// The window's form this frame.
    #[must_use]
    pub fn form(&self) -> Form {
        self.window_form.form()
    }

    /// Whether the on-screen keyboard is up.
    pub(crate) fn keyboard_up(&self) -> bool {
        self.window_form.keyboard_up()
    }
}
