//! The egui `Style` and `Visuals` made from the tokens, one for each theme: [`style`] makes the
//! style of a theme in its palette and [`Look`](crate::Look) makes both once.

use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Stroke, Style, TextStyle, Theme,
    ThemePreference, Visuals,
};

use crate::fonts::bold;
use crate::palette::Palette;
use crate::tokens::{LINE_WIDTH, SELECTION_OPACITY, button, popover, text};

/// The egui style of the look in `theme`: text sizes, widget colours and the visuals of
/// [`visuals`].
#[must_use]
pub fn style(theme: Theme) -> Style {
    let mut style = Style {
        visuals: visuals(theme),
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

/// The visuals of the look in `theme`, drawn in its palette: the chrome colour behind panels, the panel colour of
/// windows and fields, the hover and pressed colours, the selection and error colours.
#[must_use]
pub fn visuals(theme: Theme) -> Visuals {
    let Palette {
        chrome,
        error,
        field_border,
        hover,
        ink,
        ink_3,
        line_soft,
        message_warning,
        pane,
        panel,
        popover_border,
        pressed,
        select,
        ..
    } = *Palette::of(theme);
    let dark_mode = theme == Theme::Dark;
    let widget = |fill: Color32, stroke: Color32| WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(LINE_WIDTH, stroke),
        corner_radius: CornerRadius::same(button::RADIUS),
        fg_stroke: Stroke::new(LINE_WIDTH, ink),
        expansion: 0.0,
    };
    let mut visuals = Visuals {
        dark_mode,
        override_text_color: None,
        widgets: Widgets {
            noninteractive: widget(panel, line_soft),
            inactive: widget(panel, field_border),
            hovered: widget(hover, field_border),
            active: widget(pressed, field_border),
            open: widget(pressed, field_border),
        },
        selection: Selection {
            bg_fill: select.gamma_multiply(SELECTION_OPACITY),
            stroke: Stroke::new(LINE_WIDTH, select),
        },
        hyperlink_color: select,
        faint_bg_color: pane,
        extreme_bg_color: panel,
        text_edit_bg_color: Some(panel),
        code_bg_color: panel,
        warn_fg_color: message_warning.icon,
        error_fg_color: error,
        window_corner_radius: CornerRadius::same(popover::RADIUS),
        window_shadow: popover::SHADOW,
        window_fill: panel,
        window_stroke: Stroke::new(LINE_WIDTH, popover_border),
        menu_corner_radius: CornerRadius::same(popover::RADIUS),
        panel_fill: chrome,
        popup_shadow: popover::SHADOW,
        ..if dark_mode {
            Visuals::dark()
        } else {
            Visuals::light()
        }
    };
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(LINE_WIDTH, ink);
    visuals.weak_text_color = Some(ink_3);
    visuals.text_cursor.stroke = Stroke::new(LINE_WIDTH, ink);
    visuals
}

/// The theme preference an app's chosen theme draws with: `None` follows the system's, which
/// egui reads frame by frame.
#[must_use]
pub fn theme_preference(dark: Option<bool>) -> ThemePreference {
    match dark {
        None => ThemePreference::System,
        Some(false) => ThemePreference::Light,
        Some(true) => ThemePreference::Dark,
    }
}

/// Applies the theme preference of `dark` to `ctx` when it differs: a switch repaints the chrome
/// in the other palette and rebuilds nothing.
pub fn apply_theme(ctx: &Context, dark: Option<bool>) {
    let theme = theme_preference(dark);
    if ctx.options(|o| o.theme_preference) != theme {
        ctx.set_theme(theme);
    }
}
