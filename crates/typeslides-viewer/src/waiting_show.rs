//! A show asked for while the first presentation of the window is read and its slides are made
//! (viewer.md 「빌드하는 중」): it is kept and starts once the presentation is open. It goes with the
//! presentation it was asked for: another one chosen, or one that is refused or asks for its password,
//! drops it.

use crate::Viewer;
use crate::commands::{Command, ViewerCommand};
use crate::keys::VIEWER_MAKING_THEN_SHOW;
use egui::Context;
use typecore_app::dispatch::DispatchCore;
use typecore_app::refusal::{Reading, ReadingNotice};
use typecore_l10n::Message;

/// A show that waits for its presentation.
pub(crate) struct WaitingShow {
    /// The command that starts it.
    command: Command,
    /// The name of the presentation it was asked for.
    presentation: String,
}

/// Whether `command` starts a show.
fn starts_show(command: Command) -> bool {
    matches!(
        command,
        Command::Product(
            ViewerCommand::FromStart | ViewerCommand::FromCurrent | ViewerCommand::Presenter
        )
    )
}

impl Viewer {
    /// The presentation a show asked for now would wait for: one is being read or made and the
    /// window shows none. A host that draws the viewer without its frame starts its shows itself.
    fn awaited(&self) -> Option<&Reading> {
        match self.app.shown().is_none() && !self.slides.frameless.on {
            true => self.app.being_read(),
            false => None,
        }
    }

    /// Whether a show waits for its presentation. A host that may take the whole screen only inside
    /// the press that asks for it (a browser) takes it while this is so.
    #[must_use]
    pub fn show_awaits_slides(&self) -> bool {
        self.slides.waiting_show.is_some()
    }

    /// Drops the show that waits: the person left the whole screen a host took for it.
    pub fn drop_waiting_show(&mut self) {
        self.slides.waiting_show = None;
    }

    /// Whether `command` starts a show that would wait for its presentation.
    pub(crate) fn show_can_wait(&self, command: Command) -> bool {
        starts_show(command) && self.awaited().is_some()
    }

    /// Keeps the show `command` starts until its presentation is open; answers whether it waits. The
    /// last one asked for is the one kept.
    pub(crate) fn wait_with_show(&mut self, ctx: &Context, command: Command) -> bool {
        if !self.show_can_wait(command) {
            return false;
        }
        let waiting = self.awaited().map(|reading| WaitingShow {
            command,
            presentation: reading.name.clone(),
        });
        self.slides.waiting_show = waiting;
        ctx.request_repaint();
        true
    }

    /// Starts the show that waited once its presentation is open, or drops it when that one is no
    /// longer being opened.
    pub(crate) fn follow_waiting_show(&mut self, ctx: &Context) {
        let Some(waiting) = &self.slides.waiting_show else {
            return;
        };
        if let Some(reading) = self.awaited() {
            if reading.name != waiting.presentation {
                self.slides.waiting_show = None;
            }
            return;
        }
        if let Some(waiting) = self.slides.waiting_show.take() {
            // Off when nothing opened: the command asks for slides as it does anywhere.
            self.run(ctx, waiting.command);
        }
    }

    /// What the slide area says of the presentation being read: that its show starts next, when one
    /// waits for it.
    pub(crate) fn opening_notice(&self) -> Option<ReadingNotice> {
        let notice = self.reading_notice()?;
        Some(match self.slides.waiting_show {
            Some(_) => ReadingNotice {
                hint: Message::from(VIEWER_MAKING_THEN_SHOW),
                ..notice
            },
            None => notice,
        })
    }
}
