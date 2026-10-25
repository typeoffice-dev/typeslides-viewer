//! The toolbar: its frame, its buttons and the separator between groups.

use egui::{
    Color32, CornerRadius, FontFamily, Frame, Response, Role, Sense, Stroke, Ui, Widget, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::{line, name};
use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::palette::{Palette, colors};
use crate::tokens::toolbar::*;
use crate::tokens::{DISABLED_OPACITY, LINE_WIDTH, show, text};

/// The toolbar row: the chrome colour, a line under it and the space at its ends (mockup
/// `.vtool`).
pub fn toolbar_frame(p: &Palette) -> Frame {
    Frame::new().fill(p.chrome).inner_margin(MARGIN)
}

/// A toolbar button: a 20 point icon and its name to the right, 28 points high (viewer.md
/// 「위젯」 도구 막대 단추). A button that is on (the view shown) has the 「켜짐」 grey; a
/// disabled one draws its name faint and its icon at 35 %. An icon-only button shows its name
/// as its tooltip. On a dark surface (the presenter view's tools, the show's) its name is 12
/// points in `#B5B5B5` and the pointer lights it with white at 16 % (viewer.md 「치수」 발표자
/// 보기 · 위 도구, 슬라이드 쇼 · 쇼 도구 막대).
#[derive(Debug)]
pub struct ToolbarButton<'a> {
    look: &'a Look,
    icon: Icon,
    text: ScreenText,
    show_text: bool,
    on: bool,
    enabled: bool,
    dark: bool,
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
            dark: false,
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

    /// Draws the button for a dark surface ([`Surface::Show`](super::Surface::Show),
    /// [`Surface::Presenter`](super::Surface::Presenter)).
    #[must_use]
    pub fn dark(mut self) -> Self {
        self.dark = true;
        self
    }

    /// The name's size and colour, the icon's colour and the fills under the pointer, pressed
    /// and on.
    fn colors(&self, p: &Palette) -> (f32, Color32, Color32, [Color32; 3]) {
        match (self.dark, self.enabled) {
            (false, true) => (text::BODY, p.ink, p.ink, [p.hover, p.pressed, p.on]),
            (false, false) => (text::BODY, p.ink_3, p.ink, [p.hover, p.pressed, p.on]),
            (true, enabled) => {
                let ink = if enabled {
                    show::TOOL_TEXT
                } else {
                    show::TOOL_TEXT.gamma_multiply(DISABLED_OPACITY)
                };
                let lit = show::TOOL_HOVER;
                (text::DARK_TOOL, ink, show::TOOL_TEXT, [lit, lit, lit])
            }
        }
    }
}

impl ToolbarButton<'_> {
    /// The width the button takes in `ui` with its name shown.
    #[must_use]
    pub fn width(&self, ui: &Ui) -> f32 {
        let icon_side = f32::from(IconSize::S20.points());
        let (size_pt, color, ..) = self.colors(colors(ui));
        let text_width = match self.show_text {
            true => {
                GAP + line(ui, &self.text, size_pt, FontFamily::Proportional, color)
                    .size()
                    .x
            }
            false => 0.0,
        };
        PADDING * 2.0 + icon_side + text_width
    }

    /// The width of a button drawn as its icon alone.
    #[must_use]
    pub fn icon_width() -> f32 {
        PADDING * 2.0 + f32::from(IconSize::S20.points())
    }
}

impl Widget for ToolbarButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let icon_side = f32::from(IconSize::S20.points());
        let (size_pt, color, icon_color, [hover, pressed, on]) = self.colors(colors(ui));
        let galley = self
            .show_text
            .then(|| line(ui, &self.text, size_pt, FontFamily::Proportional, color));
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
                Some(pressed)
            } else if self.on {
                Some(on)
            } else if self.enabled && response.hovered() {
                Some(hover)
            } else {
                None
            };
            if let Some(fill) = fill {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(RADIUS), fill);
            }
            let icon_at = pos2(rect.left() + PADDING, rect.center().y - icon_side / 2.0);
            self.look.paint_icon(
                ui,
                self.icon,
                IconSize::S20,
                icon_at,
                icon_color,
                self.enabled,
            );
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
        .vline(x, rect.y_range(), Stroke::new(LINE_WIDTH, colors(ui).line));
    response
}
