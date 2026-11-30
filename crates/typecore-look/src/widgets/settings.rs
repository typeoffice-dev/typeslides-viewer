//! The settings row: its name and description on the left, its value on the right (viewer.md
//! 「위젯」 설정 행), and the group of rows under its title, which the viewer's settings and the
//! editor's options both draw.

use egui::{
    Align, FontFamily, FontId, Label as EguiLabel, Layout, Rect, Response, RichText, Role, Sense,
    Stroke, Ui, UiBuilder, pos2, vec2,
};
use typecore_apphost::appearance::Appearance;
use typecore_l10n::{Key, Localizer, ScreenText};

use super::{Checkbox, describe, name};
use crate::Look;
use crate::fonts::bold;
use crate::form::Form;
use crate::keys::{LOOK_DARK_MODE_OFF, LOOK_GROUP_PERSONAL};
use crate::palette::colors;
use crate::tokens::settings::*;
use crate::tokens::{LINE_WIDTH, PROSE_WIDTH, text};

/// One setting: `name` and an optional `description` (wrapped at [`PROSE_WIDTH`]) on the left,
/// the value the caller draws in a column on the right, a line above. The value column is
/// [`SETTING_VALUE_WIDTH`] wide, or as wide as the widest value drawn in it, and the name
/// column takes what is left (viewer.md 「위젯」: 위젯은 앱의 문구를 자르지 않는다). Screen
/// readers read the row as a group named by its name and described by its description.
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

    /// Draws the row as one that toggles `checked`: a line above, then the checkbox with the
    /// name as its label and the description under it (mockup `.vw-sr.vw-chk`).
    pub fn checkbox(self, ui: &mut Ui, look: &Look, checked: &mut bool) -> Response {
        let width = ui.available_width();
        let top = ui.cursor().min;
        ui.painter().hline(
            top.x..=top.x + width,
            top.y + 0.5,
            Stroke::new(LINE_WIDTH, colors(ui).line_soft),
        );
        ui.add_space(PADDING);
        let mut checkbox = Checkbox::new(look, checked, self.name);
        if let Some(description) = self.description {
            checkbox = checkbox.description(description);
        }
        let response = ui.add(checkbox);
        ui.add_space(PADDING);
        response
    }

    /// Draws the row as wide as `ui`, its value drawn by `value`; in the narrow layout the
    /// value stands under the name and the description (viewer.md 「너비 등급과 터치 배치」 설정
    /// 쪽).
    pub fn show<R>(self, ui: &mut Ui, value: impl FnOnce(&mut Ui) -> R) -> (Response, R) {
        if Form::get(ui.ctx()).narrow() {
            return self.show_stacked(ui, value);
        }
        let width = ui.available_width();
        // The value column's width as the last frame measured it: 280 or the widest value.
        let measured = ui.make_persistent_id(("slideglance-look setting row", self.name.as_str()));
        let value_width = ui
            .data(|d| d.get_temp::<f32>(measured))
            .unwrap_or(SETTING_VALUE_WIDTH)
            .max(SETTING_VALUE_WIDTH);
        let left_width = (width - value_width - COLUMN_GAP).max(0.0);
        let text_width = left_width.min(PROSE_WIDTH);
        let title = ui.painter().layout(
            self.name.as_str().to_owned(),
            FontId::new(text::LARGE, FontFamily::Proportional),
            colors(ui).ink,
            left_width,
        );
        let description = self.description.as_ref().map(|d| {
            ui.painter().layout(
                d.as_str().to_owned(),
                FontId::new(text::SMALL, FontFamily::Proportional),
                colors(ui).ink_2,
                text_width,
            )
        });
        let text_height = title.size().y
            + description
                .as_ref()
                .map_or(0.0, |d| DESCRIPTION_GAP + d.size().y);
        let top = ui.cursor().min;
        let value_rect = Rect::from_min_size(
            pos2(top.x + width - value_width, top.y + PADDING),
            vec2(value_width, text_height),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(value_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let inner = value(&mut child);
        let used = child.min_rect().width().max(SETTING_VALUE_WIDTH);
        if (used - value_width).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(measured, used));
            ui.ctx()
                .request_discard("a setting's value column took the width of its value");
        }
        let height = text_height.max(child.min_rect().height()) + PADDING * 2.0;
        let rect = Rect::from_min_size(top, vec2(width, height));
        let response = ui.allocate_rect(rect, Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(LINE_WIDTH, colors(ui).line_soft),
        );
        let text_top = rect.center().y - text_height / 2.0;
        let title_height = title.size().y;
        ui.painter()
            .galley(pos2(rect.left(), text_top), title, colors(ui).ink);
        if let Some(d) = description {
            ui.painter().galley(
                pos2(rect.left(), text_top + title_height + DESCRIPTION_GAP),
                d,
                colors(ui).ink_2,
            );
        }
        let group = response.clone();
        name(&group, Role::Group, true, &self.name);
        if let Some(d) = &self.description {
            describe(&group, d);
        }
        (response, inner)
    }

    /// [`SettingRow::show`] in the narrow layout: the name and the description across the
    /// row, the value under them.
    fn show_stacked<R>(self, ui: &mut Ui, value: impl FnOnce(&mut Ui) -> R) -> (Response, R) {
        let width = ui.available_width();
        let title = ui.painter().layout(
            self.name.as_str().to_owned(),
            FontId::new(text::LARGE, FontFamily::Proportional),
            colors(ui).ink,
            width,
        );
        let description = self.description.as_ref().map(|d| {
            ui.painter().layout(
                d.as_str().to_owned(),
                FontId::new(text::SMALL, FontFamily::Proportional),
                colors(ui).ink_2,
                width.min(PROSE_WIDTH),
            )
        });
        let text_height = title.size().y
            + description
                .as_ref()
                .map_or(0.0, |d| DESCRIPTION_GAP + d.size().y);
        let top = ui.cursor().min;
        let value_top = top.y + PADDING + text_height + DESCRIPTION_GAP * 2.0;
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    pos2(top.x, value_top),
                    vec2(width, f32::INFINITY),
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        let inner = value(&mut child);
        let bottom = child.min_rect().bottom().max(value_top) + PADDING;
        let rect = Rect::from_min_max(top, pos2(top.x + width, bottom));
        let response = ui.allocate_rect(rect, Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(LINE_WIDTH, colors(ui).line_soft),
        );
        let title_height = title.size().y;
        let text_top = top.y + PADDING;
        ui.painter()
            .galley(pos2(rect.left(), text_top), title, colors(ui).ink);
        if let Some(d) = description {
            ui.painter().galley(
                pos2(rect.left(), text_top + title_height + DESCRIPTION_GAP),
                d,
                colors(ui).ink_2,
            );
        }
        name(&response, Role::Group, true, &self.name);
        if let Some(d) = &self.description {
            describe(&response, d);
        }
        (response, inner)
    }
}

/// A group of settings: its title, bold, with the rows it holds drawn by the caller, and the
/// space that keeps it from the next group (mockup `.vw-sg`).
#[derive(Debug)]
pub struct SettingGroup {
    title: Option<ScreenText>,
}

impl SettingGroup {
    /// A group with no title.
    #[must_use]
    pub fn untitled() -> Self {
        SettingGroup { title: None }
    }

    /// A group titled `title`.
    #[must_use]
    pub fn titled(title: ScreenText) -> Self {
        SettingGroup { title: Some(title) }
    }

    /// Draws the group, its rows drawn by `rows`.
    pub fn show<R>(self, ui: &mut Ui, rows: impl FnOnce(&mut Ui) -> R) -> R {
        if let Some(title) = &self.title {
            let rich = RichText::new(title.as_str())
                .size(GROUP_TITLE)
                .family(bold())
                .color(colors(ui).ink);
            ui.add(EguiLabel::new(rich).selectable(false).extend());
            ui.add_space(GROUP_TITLE_GAP);
        }
        let inner = rows(ui);
        ui.add_space(GROUP_GAP);
        inner
    }
}

/// 「개인 설정」 and its one row 「어둡게 모드 끄기」, as the viewer's settings and the editor's
/// options both draw it: a checkbox, off at first so the screens follow the system's appearance,
/// on to draw them light whatever the system draws (PowerPoint 16.114's 환경설정 › 일반 › 개인 설정,
/// measured). Each app keeps its own value.
#[derive(Debug)]
pub struct AppearanceGroup<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    appearance: Appearance,
    description: Key,
}

impl<'a> AppearanceGroup<'a> {
    /// The group showing `appearance`, its row described by the product's `description`: what
    /// the setting leaves as it is, in the product's words.
    #[must_use]
    pub fn new(
        look: &'a Look,
        l10n: &'a Localizer,
        appearance: Appearance,
        description: Key,
    ) -> Self {
        AppearanceGroup {
            look,
            l10n,
            appearance,
            description,
        }
    }

    /// Draws the group; the appearance chosen when the checkbox was pressed this frame.
    pub fn show(self, ui: &mut Ui) -> Option<Appearance> {
        let (look, l10n) = (self.look, self.l10n);
        SettingGroup::titled(l10n.text(LOOK_GROUP_PERSONAL)).show(ui, |ui| {
            let mut on = self.appearance.is_dark_mode_off();
            let toggled = SettingRow::new(l10n.text(LOOK_DARK_MODE_OFF))
                .description(l10n.text(self.description))
                .checkbox(ui, look, &mut on);
            toggled.changed().then(|| Appearance::dark_mode_off(on))
        })
    }
}
