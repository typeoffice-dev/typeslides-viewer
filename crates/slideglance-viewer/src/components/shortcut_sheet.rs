//! The keyboard shortcuts page: an information page of the look with a back button, the
//! title and the groups of commands side by side, each row a command's name and its keys.

use egui::Ui;
use slideglance_l10n::ScreenText;
use slideglance_look::Look;
use slideglance_look::tokens::CONTENT_WIDTH;
use slideglance_look::widgets::page::info_page;
use slideglance_look::widgets::{Button, Label, Tone, scrolled};

/// One row of the sheet: a command's name and its keys, dimmed when the viewer does not carry
/// the command.
pub(crate) struct SheetRow {
    pub name: ScreenText,
    pub keys: ScreenText,
    pub enabled: bool,
}

/// One group of the sheet, its rows in order.
pub(crate) struct SheetGroup {
    pub name: ScreenText,
    pub rows: Vec<SheetRow>,
}

/// The page, drawn from the texts it is given.
pub(crate) struct ShortcutSheet {
    pub back: ScreenText,
    pub title: ScreenText,
    pub groups: Vec<SheetGroup>,
}

impl ShortcutSheet {
    /// Draws the page over the whole of `ui` in `look`: the look's information page, its
    /// content column holding the groups in equal columns (stacked when the column is too
    /// narrow for three), each row a name and its keys wrapped in the halves of its group's
    /// column; says whether the back button was pressed.
    pub(crate) fn show(self, look: &Look, ui: &mut Ui) -> bool {
        info_page(ui, |ui| {
            let back = ui.add(Button::secondary(look, self.back)).clicked();
            // The look's heading style is the information page's title (viewer.md 「정보 쪽」).
            ui.heading(self.title.as_str());
            scrolled(ui, "slideglance-viewer-shortcuts", |ui| {
                // The content column at its full width holds the three groups side by side; a
                // narrower one stacks them in as many columns as hold a group that wide.
                let group_width = CONTENT_WIDTH / 3.0;
                let fit = (ui.available_width() / group_width).floor() as usize;
                let count = fit.clamp(1, self.groups.len().max(1));
                ui.columns(count, |columns| {
                    for (index, group) in self.groups.into_iter().enumerate() {
                        let ui = &mut columns[index % count];
                        ui.add(Label::new(group.name).tone(Tone::Secondary));
                        for row in group.rows {
                            let (name, keys) = match row.enabled {
                                true => (Tone::Body, Tone::Secondary),
                                false => (Tone::Faint, Tone::Faint),
                            };
                            // A name and its keys share the group's column and wrap inside
                            // their halves, so a long list of keys stays in its column.
                            ui.columns(2, |halves| {
                                halves[0].add(Label::new(row.name).tone(name).wrap());
                                halves[1].add(Label::new(row.keys).tone(keys).wrap());
                            });
                        }
                    }
                });
            });
            back
        })
    }
}
