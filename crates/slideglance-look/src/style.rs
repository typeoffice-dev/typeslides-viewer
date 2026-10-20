//! The egui `Style` and `Visuals` made from the tokens. The look has one theme, the light one
//! the design draws; [`style`] makes it and [`Look`](crate::Look) makes it once.

use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, Style, TextStyle, Visuals};

use crate::fonts::bold;
use crate::tokens::{
    CHROME, ERROR, FIELD_BORDER, HOVER, INK, INK_3, LINE_SOFT, LINE_WIDTH, MESSAGE_WARNING, PANE,
    PANEL, POPOVER_BORDER, PRESSED, SELECT, SELECTION_OPACITY, button, popover, text,
};

/// The egui style of the look: text sizes, widget colours and the visuals of [`visuals`].
#[must_use]
pub fn style() -> Style {
    let mut style = Style {
        visuals: visuals(),
        ..Style::default()
    };
    style.text_styles = [
        (TextStyle::Heading, FontId::new(text::PAGE_TITLE, bold())),
        (
            TextStyle::Body,
            FontId::new(text::BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(text::BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(text::STATUS, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(text::BODY, FontFamily::Monospace),
        ),
    ]
    .into();
    style
}

/// The light visuals of the look: the chrome colour behind panels, white windows and
/// fields, the hover and pressed greys, the selection and error colours.
#[must_use]
pub fn visuals() -> Visuals {
    let widget = |fill: Color32, stroke: Color32| WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(LINE_WIDTH, stroke),
        corner_radius: CornerRadius::same(button::RADIUS),
        fg_stroke: Stroke::new(LINE_WIDTH, INK),
        expansion: 0.0,
    };
    let mut visuals = Visuals {
        dark_mode: false,
        override_text_color: None,
        widgets: Widgets {
            noninteractive: widget(PANEL, LINE_SOFT),
            inactive: widget(PANEL, FIELD_BORDER),
            hovered: widget(HOVER, FIELD_BORDER),
            active: widget(PRESSED, FIELD_BORDER),
            open: widget(PRESSED, FIELD_BORDER),
        },
        selection: Selection {
            bg_fill: SELECT.gamma_multiply(SELECTION_OPACITY),
            stroke: Stroke::new(LINE_WIDTH, SELECT),
        },
        hyperlink_color: SELECT,
        faint_bg_color: PANE,
        extreme_bg_color: PANEL,
        text_edit_bg_color: Some(PANEL),
        code_bg_color: PANEL,
        warn_fg_color: MESSAGE_WARNING.icon,
        error_fg_color: ERROR,
        window_corner_radius: CornerRadius::same(popover::RADIUS),
        window_shadow: popover::SHADOW,
        window_fill: PANEL,
        window_stroke: Stroke::new(LINE_WIDTH, POPOVER_BORDER),
        menu_corner_radius: CornerRadius::same(popover::RADIUS),
        panel_fill: CHROME,
        popup_shadow: popover::SHADOW,
        ..Visuals::light()
    };
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(LINE_WIDTH, INK);
    visuals.weak_text_color = Some(INK_3);
    visuals.text_cursor.stroke = Stroke::new(LINE_WIDTH, INK);
    visuals
}
