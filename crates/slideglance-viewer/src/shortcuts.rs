//! The keyboard shortcuts page: every command with an input, from the command table, in its
//! group, the groups side by side; a command the viewer does not carry yet is listed dimmed.
//! 「돌아가기」 and Escape go back to the view it covers.

use egui::Ui;
use typecore_look::widgets::{Surface, WindowLayout};

use crate::Viewer;
use crate::commands::ViewerCommands;
use crate::commands::{Need, Notation, sheet, shortcut_text};
use crate::components::{SheetGroup, SheetRow, ShortcutSheet};
use crate::keys::{VIEWER_SHORTCUTS_BACK, VIEWER_SHORTCUTS_TITLE};
use crate::shell::ShellCore;

impl Viewer {
    /// The shortcuts page over the whole window below the title bar.
    pub(crate) fn shortcuts_page(&mut self, ui: &mut Ui) {
        let notation = Notation::of(ui.ctx());
        let groups = sheet()
            .into_iter()
            .map(|(group, rows)| SheetGroup {
                name: self.app.l10n.text(group.label()),
                rows: rows
                    .into_iter()
                    .filter_map(|command| {
                        let spec = command.spec();
                        Some(SheetRow {
                            name: self.app.l10n.text(spec.label),
                            keys: shortcut_text(&self.app.l10n, command, notation)?,
                            enabled: spec.product.when.needs != Need::Absent,
                        })
                    })
                    .collect(),
            })
            .collect();
        let page = ShortcutSheet {
            back: self.app.l10n.text(VIEWER_SHORTCUTS_BACK),
            title: self.app.l10n.text(VIEWER_SHORTCUTS_TITLE),
            groups,
        };
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "shortcuts");
        self.title_bar(&ctx, &mut layout);
        if layout.body(Surface::Panel, |ui| page.show(&self.app.look, ui)) {
            self.app.page = None;
        }
    }
}
