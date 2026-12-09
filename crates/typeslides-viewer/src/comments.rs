//! The comments pane (viewer.md 「메모 창」): `typeslides_panels`' comments pane and the view
//! state's threads, placed and answered by the viewer.

use egui::Context;
use jiff::tz::TimeZone;
use typecore_look::widgets::WindowLayout;
use typecore_panels::PanelEnv;
use typecore_panels::comments::Thread;
use typecore_panels::widgets::CommentsAnswer;
use typeslides_panels::{ShownZone, comments_pane};

use crate::Viewer;

impl Viewer {
    /// Whether the comments pane is open.
    #[must_use]
    pub fn comments_open(&self) -> bool {
        self.slides.deck_view.comments.open
    }

    /// The comment threads of the build shown, and the one last shown.
    #[must_use]
    pub fn comment_threads(&self) -> (&[Thread], Option<usize>) {
        (
            &self.slides.deck_view.comments.threads,
            self.slides.deck_view.comments.current,
        )
    }

    /// The comments pane at the right of the window, when open and the deck has comments.
    pub(crate) fn comments_pane(&mut self, layout: &mut WindowLayout<'_>) {
        let Some(shown) = &self.app.shown() else {
            return;
        };
        let env = PanelEnv {
            look: self.app.look(),
            l10n: self.app.l10n(),
            form: self.app.window_form().form(),
            waits: self.app.font_downloads(),
        };
        let Some(answer) = comments_pane(layout, shown, &mut self.slides.deck_view, &env) else {
            return;
        };
        match answer {
            CommentsAnswer::Close => self.slides.deck_view.comments.open = false,
            CommentsAnswer::Previous => self.step_thread(false),
            CommentsAnswer::Next => self.step_thread(true),
            CommentsAnswer::Thread(i) => self.show_thread(i),
            // `comments_pane` draws no writing or edit commands: the viewer edits no comments.
            CommentsAnswer::NewComment
            | CommentsAnswer::Post
            | CommentsAnswer::Cancel
            | CommentsAnswer::DeleteThread(_)
            | CommentsAnswer::ResolveThread(_)
            | CommentsAnswer::ReopenThread(_)
            | CommentsAnswer::DeleteReply { .. }
            | CommentsAnswer::PostReply(_) => {}
        }
    }

    /// Steps to the next thread, or the previous one, and shows it.
    fn step_thread(&mut self, forward: bool) {
        if let Some(shown) = &self.app.shown() {
            self.slides.deck_view.step_thread(shown, forward);
        }
        self.mark_hits();
    }

    /// Shows the times of the modern comments in `zone`: the system's time zone unless set.
    pub fn set_time_zone(&mut self, zone: TimeZone) {
        match &self.app.shown() {
            Some(shown) => self.slides.deck_view.set_time_zone(shown, zone),
            None => self.slides.deck_view.time_zone = ShownZone(zone),
        }
    }

    /// Shows the thread `i`: its slide, and the element it points at outlined for a moment.
    pub fn show_thread(&mut self, i: usize) {
        if let Some(shown) = &self.app.shown() {
            self.slides.deck_view.show_thread(shown, i);
        }
        self.mark_hits();
    }

    /// Starts the outline's time on its first frame and lets it go when its time passes,
    /// asking for the frame that does.
    pub(crate) fn follow_flash(&mut self, now: f64, ctx: &Context) {
        if self.slides.deck_view.follow_flash(now, ctx) {
            self.mark_hits();
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
