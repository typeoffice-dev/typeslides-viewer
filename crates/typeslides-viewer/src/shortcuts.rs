//! The presentation's keyboard shortcuts sheet: every command with an input, from the command
//! table, in its group, the groups side by side; a command the viewer does not carry yet is
//! listed dimmed.

use egui::Ui;

use crate::Viewer;
use crate::commands::ViewerCommands;
use crate::commands::{Need, Notation, sheet, shortcut_text};
use crate::components::SheetGroup;
use crate::components::SheetRow;
use crate::components::ShortcutSheet;
use crate::keys;

impl Viewer {
    /// Draws the shortcuts sheet in `ui`; answers whether 「돌아가기」 or Escape asked to go back.
    pub(crate) fn shortcut_sheet(&self, ui: &mut Ui) -> bool {
        let notation = Notation::of(ui.ctx());
        let l10n = self.app.l10n();
        let groups = sheet()
            .into_iter()
            .map(|(group, rows)| SheetGroup {
                name: l10n.text(group.label()),
                rows: rows
                    .into_iter()
                    .filter_map(|command| {
                        let spec = command.spec();
                        Some(SheetRow {
                            name: l10n.text(spec.label),
                            keys: shortcut_text(l10n, command, notation)?,
                            enabled: spec.product.when.needs != Need::Absent,
                        })
                    })
                    .collect(),
            })
            .collect();
        let page = ShortcutSheet {
            back: l10n.text(keys::VIEWER_SHORTCUTS_BACK),
            title: l10n.text(keys::VIEWER_SHORTCUTS_TITLE),
            groups,
        };
        page.show(self.app.look(), ui)
    }
}
