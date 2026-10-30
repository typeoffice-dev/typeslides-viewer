//! The message bar laid over the top of the slide area: information, a warning or an error,
//! one at a time (viewer.md 「창 구성」 메시지 막대, 「색」).

use egui::{
    CornerRadius, FontFamily, FontId, Rect, Response, Role, Sense, Stroke, Ui, Vec2, pos2, vec2,
};
use slideglance_l10n::{Localizer, ScreenText};

use super::{Button, name};
use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::keys;
use crate::palette::{MessageColors, Palette, colors};
use crate::tokens::message::{self, *};
use crate::tokens::{LINE_WIDTH, text};

/// What a message bar says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
    /// Information, with `info`.
    Info,
    /// A warning, with `warning`.
    Warning,
    /// An error, with `error_circle`.
    Error,
}

impl MessageKind {
    /// Its colours.
    #[must_use]
    pub fn colors(self, p: &Palette) -> MessageColors {
        match self {
            MessageKind::Info => p.message_info,
            MessageKind::Warning => p.message_warning,
            MessageKind::Error => p.message_error,
        }
    }

    /// Its icon.
    #[must_use]
    pub fn icon(self) -> Icon {
        match self {
            MessageKind::Info => Icon::Info,
            MessageKind::Warning => Icon::Warning,
            MessageKind::Error => Icon::ErrorCircle,
        }
    }
}

/// What a message bar's user did this frame.
#[derive(Debug)]
pub struct MessageBarResponse {
    /// The whole bar.
    pub response: Response,
    /// The button pressed, by its index among the bar's buttons.
    pub action: Option<usize>,
    /// Whether the close button was pressed.
    pub closed: bool,
}

/// A message bar as wide as the place it is drawn in: a 16 point icon, its text in 12.5
/// points, its buttons and, when it can be closed, a close button.
#[derive(Debug)]
pub struct MessageBar<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    kind: MessageKind,
    text: ScreenText,
    actions: Vec<(ScreenText, bool)>,
    closable: bool,
    icon: Option<Icon>,
    progress: Option<f32>,
}

impl<'a> MessageBar<'a> {
    /// The bar of `kind` saying `text`; `l10n` names its close button.
    #[must_use]
    pub fn new(look: &'a Look, l10n: &'a Localizer, kind: MessageKind, text: ScreenText) -> Self {
        MessageBar {
            look,
            l10n,
            kind,
            text,
            actions: Vec::new(),
            closable: false,
            icon: None,
            progress: None,
        }
    }

    /// Draws `icon` in place of the kind's, as 「글꼴 받기 확인」 draws `text_font` (viewer.md
    /// 「글꼴」).
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Draws a progress bar after the text, filled to `done` (0 to 1) of its width, as
    /// 「글꼴 받는 중」 does ([`message::PROGRESS_WIDTH`]).
    #[must_use]
    pub fn progress(mut self, done: f32) -> Self {
        self.progress = Some(done.clamp(0.0, 1.0));
        self
    }

    /// Adds the secondary button `text` after the ones added before.
    #[must_use]
    pub fn action(mut self, text: ScreenText) -> Self {
        self.actions.push((text, false));
        self
    }

    /// Adds the primary button `text` after the ones added before, as 「받기」 is (viewer.md
    /// 「글꼴」).
    #[must_use]
    pub fn primary_action(mut self, text: ScreenText) -> Self {
        self.actions.push((text, true));
        self
    }

    /// Gives the bar a close button.
    #[must_use]
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// Draws the bar at the top of `ui`'s space, as wide as it.
    pub fn show(self, ui: &mut Ui) -> MessageBarResponse {
        let palette = colors(ui);
        let colors = self.kind.colors(palette);
        let font = FontId::new(text::BODY, FontFamily::Proportional);
        let icon_side = f32::from(IconSize::S16.points());
        let close_side = f32::from(IconSize::S12.points());
        let top = ui.cursor().min;
        let width = ui.available_width();
        let buttons: Vec<Button<'_>> = self
            .actions
            .iter()
            .map(|(t, primary)| {
                if *primary {
                    Button::primary(self.look, t.clone())
                } else {
                    Button::secondary(self.look, t.clone())
                }
            })
            .collect();
        let sizes: Vec<Vec2> = buttons.iter().map(|b| b.size(ui)).collect();
        // The buttons and the close button stand at the right end; the text takes what is left.
        let mut right_width: f32 = sizes.iter().map(|s| s.x + GAP).sum();
        if self.closable {
            right_width += close_side + GAP;
        }
        let text_left = PADDING.0 + icon_side + GAP;
        let progress_width = match self.progress {
            Some(_) => message::PROGRESS_GAP + message::PROGRESS_WIDTH,
            None => 0.0,
        };
        let text_width = (width - PADDING.0 - right_width - text_left - progress_width).max(0.0);
        let galley =
            ui.painter()
                .layout(self.text.as_str().to_owned(), font, colors.text, text_width);
        let tallest = sizes.iter().map(|s| s.y).fold(galley.size().y, f32::max);
        let bar = Rect::from_min_size(top, vec2(width, tallest.max(icon_side) + PADDING.1 * 2.0));
        let response = ui.allocate_rect(bar, Sense::hover());
        ui.painter().rect_filled(bar, 0.0, colors.fill);
        ui.painter().hline(
            bar.x_range(),
            bar.bottom() - 0.5,
            Stroke::new(LINE_WIDTH, colors.border),
        );
        let middle = bar.center().y;
        self.look.paint_icon(
            ui,
            self.icon.unwrap_or_else(|| self.kind.icon()),
            IconSize::S16,
            pos2(bar.left() + PADDING.0, middle - icon_side / 2.0),
            colors.icon,
            true,
        );
        let text_right = bar.left() + text_left + galley.size().x;
        ui.painter().galley(
            pos2(bar.left() + text_left, middle - galley.size().y / 2.0),
            galley,
            colors.text,
        );
        if let Some(done) = self.progress {
            let track = Rect::from_min_size(
                pos2(
                    text_right + message::PROGRESS_GAP,
                    middle - message::PROGRESS_HEIGHT / 2.0,
                ),
                vec2(message::PROGRESS_WIDTH, message::PROGRESS_HEIGHT),
            );
            let radius = CornerRadius::same(message::PROGRESS_RADIUS);
            ui.painter()
                .rect_filled(track, radius, palette.progress_track);
            let filled = Rect::from_min_size(track.min, vec2(track.width() * done, track.height()));
            ui.painter().rect_filled(filled, radius, palette.select);
        }
        let mut x = bar.right() - PADDING.0 - right_width + GAP;
        let mut action = None;
        for (index, (button, size)) in buttons.into_iter().zip(sizes).enumerate() {
            let rect = Rect::from_min_size(pos2(x, middle - size.y / 2.0), size);
            if ui.put(rect, button).clicked() {
                action = Some(index);
            }
            x += size.x + GAP;
        }
        let mut closed = false;
        if self.closable {
            let rect = Rect::from_min_size(
                pos2(x, middle - close_side / 2.0),
                vec2(close_side, close_side),
            );
            let close_name = self.l10n.text(keys::LOOK_MESSAGE_CLOSE);
            let close = ui
                .interact(rect, response.id.with("close"), Sense::click())
                .on_hover_text(close_name.as_str());
            self.look.paint_icon(
                ui,
                Icon::Dismiss,
                IconSize::S12,
                rect.min,
                colors.text,
                true,
            );
            name(&close, Role::Button, true, &close_name);
            closed = close.clicked();
        }
        name(&response, Role::Label, true, &self.text);
        MessageBarResponse {
            response,
            action,
            closed,
        }
    }
}
