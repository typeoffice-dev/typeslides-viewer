//! The checkbox of settings rows and dialogs (viewer.md 「위젯」 확인란), and its mixed state
//! for a value several things hold differently.

use egui::accesskit::Toggled;
use egui::{
    Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo,
    pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::{describe, wrapped};
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::checkbox::*;
use crate::tokens::{DISABLED_OPACITY, LINE_WIDTH, PROSE_WIDTH, text};

/// A checkbox toggling `checked`, labelled `text`, with an optional description under the
/// label, wrapped at [`PROSE_WIDTH`] and given to screen readers as the checkbox's
/// description. Checked, the box takes the accent colour with a white `checkmark`. Mixed (the
/// things it is about hold the value differently), the box takes the accent colour with a white
/// bar, screen readers hear it as mixed, and a press checks it.
#[derive(Debug)]
pub struct Checkbox<'a> {
    look: &'a Look,
    checked: &'a mut bool,
    text: ScreenText,
    description: Option<ScreenText>,
    enabled: bool,
    mixed: bool,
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
            mixed: false,
        }
    }

    /// Shows the mixed state in place of `checked`: a press then checks it.
    #[must_use]
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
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
        let ink = if self.enabled {
            colors(ui).ink
        } else {
            colors(ui).ink_3
        };
        let wrap_at = (ui.available_width() - BOX - GAP).clamp(0.0, PROSE_WIDTH);
        // A name longer than the room wraps under itself, the box beside its first line.
        let label = wrapped(ui, &self.text, text::SMALL, ink, wrap_at);
        let description = self.description.as_ref().map(|d| {
            wrapped(
                ui,
                d,
                text::SMALL,
                if self.enabled {
                    colors(ui).ink_2
                } else {
                    colors(ui).ink_3
                },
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
        let size = vec2(
            BOX + GAP + text_width,
            HEIGHT.max(text_height).max(Metrics::of(ui).min_target),
        );
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(size, sense);
        if response.clicked() {
            *self.checked = self.mixed || !*self.checked;
            response.mark_changed();
        }
        // The state drawn is the one before the press, as the frame shows it.
        let mixed = self.mixed && !response.changed();
        if ui.is_rect_visible(rect) {
            let first_line = match (description.is_some(), label.rows.as_slice()) {
                (false, [_]) => rect.center().y,
                (_, [first, ..]) => rect.top() + first.height() / 2.0,
                (_, []) => rect.center().y,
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
            if mixed {
                ui.painter()
                    .rect_filled(box_rect, radius, dim(colors(ui).accent));
                let bar =
                    Rect::from_center_size(box_rect.center(), vec2(MIXED_BAR, LINE_WIDTH * 2.0));
                ui.painter()
                    .rect_filled(bar, CornerRadius::same(1), colors(ui).on_accent);
            } else if *self.checked {
                ui.painter()
                    .rect_filled(box_rect, radius, dim(colors(ui).accent));
                let side = f32::from(IconSize::S12.points());
                self.look.paint_icon(
                    ui,
                    Icon::Checkmark,
                    IconSize::S12,
                    box_rect.center() - vec2(side, side) / 2.0,
                    colors(ui).on_accent,
                    self.enabled,
                );
            } else {
                ui.painter().rect(
                    box_rect,
                    radius,
                    colors(ui).panel,
                    Stroke::new(LINE_WIDTH, dim(colors(ui).check_border)),
                    StrokeKind::Inside,
                );
            }
            let x = box_rect.right() + GAP;
            // A name on one line stands centred on its box; a longer one starts at the top.
            let label_top = match (description.is_some(), label.rows.len()) {
                (false, 1) => first_line - label.size().y / 2.0,
                _ => rect.top(),
            };
            let label_height = label.size().y;
            ui.painter().galley(pos2(x, label_top), label, ink);
            if let Some(d) = description {
                ui.painter().galley(
                    pos2(x, label_top + label_height + DESCRIPTION_GAP),
                    d,
                    colors(ui).ink_2,
                );
            }
        }
        let (checked, enabled, name) = (*self.checked, self.enabled, self.text.as_str().to_owned());
        response.widget_info(move || {
            WidgetInfo::selected(Role::CheckBox, enabled, checked, name.clone())
        });
        if mixed {
            response.ctx.accesskit_node_builder(response.id, |node| {
                node.set_toggled(Toggled::Mixed);
            });
        }
        if let Some(d) = &self.description {
            describe(&response, d);
        }
        response
    }
}
