//! The settings page's 「보기」 section (mockup 「뷰어 · 설정 · 보기」): what a presentation opens
//! with (its view, its zoom, the notes pane, the comments pane), how the slides changed
//! from outside are shown (「방금 바뀜」, opening them), whether a finger draws (touch input) and how
//! high the status bar stands.

use typecore_look::form::StatusBarSize;

use crate::settings::{OpenView, OpenZoom, Settings};

/// A value of the 「보기」 section the user changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ViewIntent {
    OpenView(OpenView),
    OpenZoom(OpenZoom),
    ShowNotes(bool),
    OpenComments(bool),
    OpenAnimations(bool),
    MarkChanged(bool),
    FollowChanges(bool),
    StatusBar(StatusBarSize),
    TouchDraw(bool),
}

impl ViewIntent {
    /// Writes the value into `settings`.
    pub(crate) fn apply(self, settings: &mut Settings) {
        match self {
            ViewIntent::OpenView(v) => settings.open_view = v,
            ViewIntent::OpenZoom(z) => settings.open_zoom = z,
            ViewIntent::ShowNotes(on) => settings.show_notes = on,
            ViewIntent::OpenComments(on) => settings.open_comments = on,
            ViewIntent::OpenAnimations(on) => settings.open_animations = on,
            ViewIntent::MarkChanged(on) => settings.mark_changed = on,
            ViewIntent::FollowChanges(on) => settings.follow_changes = on,
            ViewIntent::StatusBar(size) => settings.status_bar = size,
            ViewIntent::TouchDraw(on) => settings.touch_draw = on,
        }
    }
}
