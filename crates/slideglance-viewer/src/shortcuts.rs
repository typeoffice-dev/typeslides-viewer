//! The keyboard shortcuts page: every command with an input, from the command table, in its
//! group, the groups side by side; a command the viewer does not carry yet is listed dimmed.
//! 「돌아가기」 and Escape go back to the view it covers.

use egui::Ui;

use crate::Viewer;
use crate::commands::{Need, Notation, sheet, shortcut_text};
use crate::components::{SheetGroup, SheetRow, ShortcutSheet};
use crate::keys::{VIEWER_SHORTCUTS_BACK, VIEWER_SHORTCUTS_TITLE};

impl Viewer {
    /// The shortcuts page over the whole window.
    pub(crate) fn shortcuts_page(&mut self, ui: &mut Ui) {
        let notation = Notation::of(ui.ctx());
        let groups = sheet()
            .into_iter()
            .map(|(group, rows)| SheetGroup {
                name: self.l10n.text(group.label()),
                rows: rows
                    .into_iter()
                    .filter_map(|command| {
                        let spec = command.spec();
                        Some(SheetRow {
                            name: self.l10n.text(spec.label),
                            keys: shortcut_text(&self.l10n, command, notation)?,
                            enabled: spec.when.needs != Need::Absent,
                        })
                    })
                    .collect(),
            })
            .collect();
        let page = ShortcutSheet {
            back: self.l10n.text(VIEWER_SHORTCUTS_BACK),
            title: self.l10n.text(VIEWER_SHORTCUTS_TITLE),
            groups,
        };
        if page.show(&self.look, ui) {
            self.page = None;
        }
    }
}
