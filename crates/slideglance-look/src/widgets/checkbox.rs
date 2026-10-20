//! The checkbox of settings rows and dialogs (viewer.md 「위젯」 확인란).

use egui::{
    Color32, CornerRadius, FontFamily, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget,
    WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::{describe, line, wrapped};
use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::tokens::checkbox::*;
use crate::tokens::{
    ACCENT, CHECK_BORDER, DISABLED_OPACITY, INK, INK_2, INK_3, LINE_WIDTH, ON_ACCENT, PANEL,
    PROSE_WIDTH, text,
};

/// A checkbox toggling `checked`, labelled `text`, with an optional description under the
/// label, wrapped at [`PROSE_WIDTH`] and given to screen readers as the checkbox's
/// description. Checked, the box takes the accent colour with a white `checkmark`.
#[derive(Debug)]
pub struct Checkbox<'a> {
    look: &'a Look,
    checked: &'a mut bool,
    text: ScreenText,
    description: Option<ScreenText>,
    enabled: bool,
}

impl<'a> Checkbox<'a> {
    /// The checkbox `text` toggling `checked`.
    #[must_use]
    pub fn new(look: &'a Look, checked: &'a mut bool, text: ScreenText) -> Self {
        Checkbox {
            look,
            checked,
            text,
            description: None,
            enabled: true,
        }
    }

    /// Shows `description` under the label, as a settings row does.
    #[must_use]
    pub fn description(mut self, description: ScreenText) -> Self {
        self.description = Some(description);
        self
    }

    /// Whether it can be toggled.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for Checkbox<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let ink = if self.enabled { INK } else { INK_3 };
        let label = line(ui, &self.text, text::SMALL, FontFamily::Proportional, ink);
        let wrap_at = (ui.available_width() - BOX - GAP).clamp(0.0, PROSE_WIDTH);
        let description = self.description.as_ref().map(|d| {
            wrapped(
                ui,
                d,
                text::SMALL,
                if self.enabled { INK_2 } else { INK_3 },
                wrap_at,
            )
        });
        let text_width = description
            .as_ref()
            .map_or(label.size().x, |d| label.size().x.max(d.size().x));
        let text_height = label.size().y
            + description
                .as_ref()
                .map_or(0.0, |d| DESCRIPTION_GAP + d.size().y);
        let size = vec2(BOX + GAP + text_width, HEIGHT.max(text_height));
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(size, sense);
        if response.clicked() {
            *self.checked = !*self.checked;
            response.mark_changed();
        }
        if ui.is_rect_visible(rect) {
            let first_line = if description.is_some() {
                rect.top() + label.size().y / 2.0
            } else {
                rect.center().y
            };
            let box_rect =
                Rect::from_min_size(pos2(rect.left(), first_line - BOX / 2.0), vec2(BOX, BOX));
            let dim = |c: Color32| {
                if self.enabled {
                    c
                } else {
                    c.gamma_multiply(DISABLED_OPACITY)
                }
            };
            let radius = CornerRadius::same(RADIUS);
            if *self.checked {
                ui.painter().rect_filled(box_rect, radius, dim(ACCENT));
                let side = f32::from(IconSize::S12.points());
                self.look.paint_icon(
                    ui,
                    Icon::Checkmark,
                    IconSize::S12,
                    box_rect.center() - vec2(side, side) / 2.0,
                    ON_ACCENT,
                    self.enabled,
                );
            } else {
                ui.painter().rect(
                    box_rect,
                    radius,
                    PANEL,
                    Stroke::new(LINE_WIDTH, dim(CHECK_BORDER)),
                    StrokeKind::Inside,
                );
            }
            let x = box_rect.right() + GAP;
            let label_top = first_line - label.size().y / 2.0;
            let label_height = label.size().y;
            ui.painter().galley(pos2(x, label_top), label, ink);
            if let Some(d) = description {
                ui.painter().galley(
                    pos2(x, label_top + label_height + DESCRIPTION_GAP),
                    d,
                    INK_2,
                );
            }
        }
        let (checked, enabled, name) = (*self.checked, self.enabled, self.text.as_str().to_owned());
        response.widget_info(move || {
            WidgetInfo::selected(Role::CheckBox, enabled, checked, name.clone())
        });
        if let Some(d) = &self.description {
            describe(&response, d);
        }
        response
    }
}
