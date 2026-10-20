//! The toolbar: its frame, its buttons and the separator between groups.

use egui::{
    CornerRadius, FontFamily, Frame, Response, Role, Sense, Stroke, Ui, Widget, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::{line, name};
use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::tokens::toolbar::*;
use crate::tokens::{CHROME, HOVER, INK, INK_3, LINE, LINE_WIDTH, ON, PRESSED, text};

/// The toolbar row: the chrome colour, a line under it and the space at its ends (mockup
/// `.vtool`).
pub fn toolbar_frame() -> Frame {
    Frame::new().fill(CHROME).inner_margin(MARGIN)
}

/// A toolbar button: a 20 point icon and its name to the right, 28 points high (viewer.md
/// 「위젯」 도구 막대 단추). A button that is on (the view shown) has the 「켜짐」 grey; a
/// disabled one draws its name faint and its icon at 35 %. An icon-only button shows its name
/// as its tooltip.
#[derive(Debug)]
pub struct ToolbarButton<'a> {
    look: &'a Look,
    icon: Icon,
    text: ScreenText,
    show_text: bool,
    on: bool,
    enabled: bool,
}

impl<'a> ToolbarButton<'a> {
    /// The button `icon` named `text`, its name drawn beside the icon.
    #[must_use]
    pub fn new(look: &'a Look, icon: Icon, text: ScreenText) -> Self {
        ToolbarButton {
            look,
            icon,
            text,
            show_text: true,
            on: false,
            enabled: true,
        }
    }

    /// The button `icon` named `text`, drawn as the icon alone with its name as its tooltip.
    #[must_use]
    pub fn icon_only(look: &'a Look, icon: Icon, text: ScreenText) -> Self {
        ToolbarButton {
            show_text: false,
            ..ToolbarButton::new(look, icon, text)
        }
    }

    /// Whether the button is on, as the button of the view shown is.
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Whether the button can be pressed.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for ToolbarButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let icon_side = f32::from(IconSize::S20.points());
        let color = if self.enabled { INK } else { INK_3 };
        let galley = self
            .show_text
            .then(|| line(ui, &self.text, text::BODY, FontFamily::Proportional, color));
        let text_width = galley.as_ref().map_or(0.0, |g| GAP + g.size().x);
        let size = vec2(PADDING * 2.0 + icon_side + text_width, BUTTON_HEIGHT);
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(size, sense);
        if ui.is_rect_visible(rect) {
            let fill = if self.enabled && response.is_pointer_button_down_on() {
                Some(PRESSED)
            } else if self.on {
                Some(ON)
            } else if self.enabled && response.hovered() {
                Some(HOVER)
            } else {
                None
            };
            if let Some(fill) = fill {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(RADIUS), fill);
            }
            let icon_at = pos2(rect.left() + PADDING, rect.center().y - icon_side / 2.0);
            self.look
                .paint_icon(ui, self.icon, IconSize::S20, icon_at, INK, self.enabled);
            if let Some(galley) = galley {
                let at = pos2(
                    rect.left() + PADDING + icon_side + GAP,
                    rect.center().y - galley.size().y / 2.0,
                );
                ui.painter().galley(at, galley, color);
            }
        }
        if !self.show_text {
            response = response.on_hover_text(self.text.as_str());
        }
        name(&response, Role::Button, self.enabled, &self.text);
        response
    }
}

/// The vertical line between groups of toolbar buttons (viewer.md 「위젯」 구분선).
pub fn toolbar_separator(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(1.0 + SEPARATOR_MARGIN * 2.0, SEPARATOR_HEIGHT),
        Sense::hover(),
    );
    let x = rect.center().x;
    ui.painter()
        .vline(x, rect.y_range(), Stroke::new(LINE_WIDTH, LINE));
    response
}
