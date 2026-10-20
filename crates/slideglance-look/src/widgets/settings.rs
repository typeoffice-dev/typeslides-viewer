//! The settings row: its name and description on the left, its value on the right (viewer.md
//! 「위젯」 설정 행).

use egui::{
    Align, FontFamily, FontId, Layout, Rect, Response, Sense, Stroke, Ui, UiBuilder, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use crate::tokens::settings::*;
use crate::tokens::{INK, INK_2, LINE_SOFT, LINE_WIDTH, PROSE_WIDTH, text};

/// One setting: `name` and an optional `description` (at most [`PROSE_WIDTH`] wide) on the
/// left, the value the caller draws in a [`SETTING_VALUE_WIDTH`] column on the right, a line
/// above.
#[derive(Debug)]
pub struct SettingRow {
    name: ScreenText,
    description: Option<ScreenText>,
}

impl SettingRow {
    /// The row `name`.
    #[must_use]
    pub fn new(name: ScreenText) -> Self {
        SettingRow {
            name,
            description: None,
        }
    }

    /// Writes `description` under the name.
    #[must_use]
    pub fn description(mut self, description: ScreenText) -> Self {
        self.description = Some(description);
        self
    }

    /// Draws the row as wide as `ui`, its value drawn by `value`.
    pub fn show<R>(self, ui: &mut Ui, value: impl FnOnce(&mut Ui) -> R) -> (Response, R) {
        let width = ui.available_width();
        let left_width = (width - SETTING_VALUE_WIDTH - COLUMN_GAP).max(0.0);
        let text_width = left_width.min(PROSE_WIDTH);
        let name = ui.painter().layout(
            self.name.as_str().to_owned(),
            FontId::new(text::LARGE, FontFamily::Proportional),
            INK,
            left_width,
        );
        let description = self.description.as_ref().map(|d| {
            ui.painter().layout(
                d.as_str().to_owned(),
                FontId::new(text::SMALL, FontFamily::Proportional),
                INK_2,
                text_width,
            )
        });
        let text_height = name.size().y
            + description
                .as_ref()
                .map_or(0.0, |d| DESCRIPTION_GAP + d.size().y);
        let top = ui.cursor().min;
        let value_rect = Rect::from_min_size(
            pos2(top.x + width - SETTING_VALUE_WIDTH, top.y + PADDING),
            vec2(SETTING_VALUE_WIDTH, text_height),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(value_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let inner = value(&mut child);
        let height = text_height.max(child.min_rect().height()) + PADDING * 2.0;
        let rect = Rect::from_min_size(top, vec2(width, height));
        let response = ui.allocate_rect(rect, Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(LINE_WIDTH, LINE_SOFT),
        );
        let text_top = rect.center().y - text_height / 2.0;
        let name_height = name.size().y;
        ui.painter().galley(pos2(rect.left(), text_top), name, INK);
        if let Some(d) = description {
            ui.painter().galley(
                pos2(rect.left(), text_top + name_height + DESCRIPTION_GAP),
                d,
                INK_2,
            );
        }
        (response, inner)
    }
}
