//! The primary and secondary buttons of dialogs, message bars and information pages.

use egui::{
    Color32, CornerRadius, FontFamily, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, Widget,
    pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::{line, name};
use crate::Look;
use crate::form::Metrics;
use crate::icons::Icon;
use crate::palette::colors;
use crate::tokens::button::{ButtonMetrics, LARGE, RADIUS, REGULAR, TOUCH, TOUCH_RADIUS};
use crate::tokens::{DISABLED_OPACITY, LINE_WIDTH};

/// A primary button (the accent colour with white text) or a secondary one (white with a
/// border) (viewer.md 「위젯」 주 단추 · 보조 단추), with an optional icon before its text. A
/// disabled secondary button draws its text faint and its icon at 35 %; a disabled primary
/// button draws all of it at 35 %.
#[derive(Debug)]
pub struct Button<'a> {
    look: &'a Look,
    text: ScreenText,
    primary: bool,
    icon: Option<Icon>,
    large: bool,
    enabled: bool,
}

impl<'a> Button<'a> {
    /// The primary button `text`.
    #[must_use]
    pub fn primary(look: &'a Look, text: ScreenText) -> Self {
        Button {
            look,
            text,
            primary: true,
            icon: None,
            large: false,
            enabled: true,
        }
    }

    /// The secondary button `text`.
    #[must_use]
    pub fn secondary(look: &'a Look, text: ScreenText) -> Self {
        Button {
            primary: false,
            ..Button::primary(look, text)
        }
    }

    /// Draws `icon` before the text.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The start page's size.
    #[must_use]
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Whether the button can be pressed.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Button<'_> {
    fn metrics(&self, ui: &Ui) -> ButtonMetrics {
        match (self.large, Metrics::of(ui).touch()) {
            (true, _) => LARGE,
            (false, true) => TOUCH,
            (false, false) => REGULAR,
        }
    }

    /// The size the button takes in `ui`.
    #[must_use]
    pub fn size(&self, ui: &Ui) -> Vec2 {
        let m = self.metrics(ui);
        let galley = line(
            ui,
            &self.text,
            m.text,
            FontFamily::Proportional,
            colors(ui).ink,
        );
        self.size_of(ui, &m, galley.size().x, galley.size().y)
    }

    fn size_of(&self, ui: &Ui, m: &ButtonMetrics, text_width: f32, text_height: f32) -> Vec2 {
        let icon = self
            .icon
            .map_or(0.0, |_| f32::from(m.icon.points()) + m.gap);
        // The border stands outside the padding, as the mockup's `.pbtn` (a content box with a
        // 1px border) draws it.
        let target = Metrics::of(ui).min_target;
        // In a column laid out justified (the stacked buttons of a narrow dialog or page) a
        // button is as wide as the column.
        let across = match ui.layout().horizontal_justify() && ui.layout().is_vertical() {
            true => ui.available_width(),
            false => 0.0,
        };
        vec2(
            ((m.padding.0 + LINE_WIDTH) * 2.0 + icon + text_width)
                .max(target)
                .max(across),
            ((m.padding.1 + LINE_WIDTH) * 2.0 + text_height).max(target),
        )
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let m = self.metrics(ui);
        let dim = |c: Color32| {
            if self.enabled {
                c
            } else {
                c.gamma_multiply(DISABLED_OPACITY)
            }
        };
        let (fill, stroke, ink) = if self.primary {
            (
                dim(colors(ui).accent),
                dim(colors(ui).accent),
                dim(colors(ui).on_accent),
            )
        } else {
            (
                colors(ui).panel,
                colors(ui).field_border,
                if self.enabled {
                    colors(ui).ink
                } else {
                    colors(ui).ink_3
                },
            )
        };
        let galley = line(ui, &self.text, m.text, FontFamily::Proportional, ink);
        let icon_side = self
            .icon
            .map_or(0.0, |_| f32::from(m.icon.points()) + m.gap);
        let size = self.size_of(ui, &m, galley.size().x, galley.size().y);
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        if ui.is_rect_visible(rect) {
            let fill = match (self.primary, self.enabled) {
                (false, true) if response.is_pointer_button_down_on() => colors(ui).pressed,
                (false, true) if response.hovered() => colors(ui).hover,
                _ => fill,
            };
            let radius = CornerRadius::same(match Metrics::of(ui).touch() {
                true => TOUCH_RADIUS,
                false => RADIUS,
            });
            ui.painter().rect(
                rect,
                radius,
                fill,
                Stroke::new(LINE_WIDTH, stroke),
                StrokeKind::Inside,
            );
            // The content stands in the middle of a button the touch target widened.
            let content = icon_side + galley.size().x;
            let mut x = rect.center().x - content / 2.0;
            if let Some(icon) = self.icon {
                let side = f32::from(m.icon.points());
                let at = pos2(x, rect.center().y - side / 2.0);
                // A disabled primary button's colour is already at 35 %.
                let icon_enabled = self.enabled || self.primary;
                let icon_color = if self.primary { ink } else { colors(ui).ink };
                self.look
                    .paint_icon(ui, icon, m.icon, at, icon_color, icon_enabled);
                x += icon_side;
            }
            let at = pos2(x, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, ink);
        }
        name(&response, Role::Button, self.enabled, &self.text);
        response
    }
}
