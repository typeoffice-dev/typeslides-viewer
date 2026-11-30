//! The presentation's part of `opening`.

use egui::Ui;
use slideglance_panels::start_texts;
use std::time::SystemTime;
use typecore_look::widgets::{StartAction, StartPage};
// The session crate names what a thread opens `Opening`, as this module names its own state.
use crate::Viewer;
use crate::commands::Command;
use crate::commands::{ViewerCommand, ViewerCommands};
use crate::dispatch::DispatchCore;
use crate::hosts::HostsCore;
use crate::opening::OpeningCore;
use crate::recent::local_date_time;
use typecore_commands::CoreCommand;

impl Viewer {
    /// Draws the start page in `ui` (「뷰어 · 프레젠테이션 없음」) with the bar over it, and does
    /// what its user asked: 「찾아보기…」 asks for the open dialog, a row opens its entry.
    pub(crate) fn start_page(&mut self, ui: &mut Ui) {
        let now = local_date_time(SystemTime::now());
        self.write_rows(now);
        self.show_bar_in_flow(ui);
        let entries = self.app.start_entries();
        let texts = start_texts(self.app.l10n());
        let mut page = StartPage::new(self.app.look(), self.app.l10n(), entries, &texts);
        // 「새 창에서 열기」 is a row's shortcut menu where the app opens windows.
        if self.enabled(Command::Product(ViewerCommand::OpenInNewWindow)) {
            page = page.row_menu(
                self.app.l10n().text(
                    Command::Product(ViewerCommand::OpenInNewWindow)
                        .spec()
                        .label,
                ),
            );
        }
        match page.show(ui) {
            Some(StartAction::Browse) => {
                let ctx = ui.ctx().clone();
                self.run(&ctx, Command::Core(CoreCommand::Open));
            }
            Some(StartAction::Open(index)) => self.open_recent(index),
            Some(StartAction::RowMenu(index))
                if self.enabled(Command::Product(ViewerCommand::OpenInNewWindow)) =>
            {
                self.open_recent_in_new_window(index);
            }
            // The viewer's page has no new presentation row.
            Some(StartAction::RowMenu(_) | StartAction::New) | None => {}
        }
    }
}
