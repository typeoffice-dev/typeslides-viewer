//! The status bar: its frame, and the segments and indicators in it.

use egui::{Align, CornerRadius, Frame, Layout, Response, Role, Sense, Ui, Widget, pos2, vec2};
use slideglance_l10n::ScreenText;

use super::menu::why_disabled;
use super::{line_within, name};
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::{Palette, colors};
use crate::tokens::status::*;
use crate::tokens::text;

/// The status bar row: its colour and the space at its ends (mockup `.status`).
pub fn status_bar_frame(p: &Palette) -> Frame {
    Frame::new().fill(p.status).inner_margin(MARGIN)
}

/// Segments side by side with no space between them, as one segment of the bar (mockup
/// `.status .seg` holding its `.vb`s): the view buttons. The row is a segment high, so it stands
/// on the bar's centre line with the segments around it.
pub fn status_group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), Metrics::of(ui).status_segment);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |row| {
        row.spacing_mut().item_spacing.x = 0.0;
        add(row)
    })
    .inner
}

/// How a status segment stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusState {
    /// Secondary text, as most of the bar is.
    #[default]
    Plain,
    /// The accent colour, as 「편집기에서 고치는 중」 is (viewer.md 「바깥 변경」).
    Accent,
    /// The 「켜짐」 grey behind it, as a pane that is open or the view shown.
    On,
}

/// A status bar segment or indicator: an optional 15 point icon and its name (viewer.md
/// 「위젯」 상태 표시줄 칸과 상태 표시). A segment with no name shows the icon alone (a view
/// button) and names it to screen readers and in its tooltip.
#[derive(Debug)]
pub struct StatusSegment<'a> {
    look: &'a Look,
    icon: Option<Icon>,
    text: ScreenText,
    show_text: bool,
    state: StatusState,
    enabled: bool,
    clickable: bool,
    reason: Option<ScreenText>,
}

impl<'a> StatusSegment<'a> {
    /// A segment showing `text`, with no icon.
    #[must_use]
    pub fn new(look: &'a Look, text: ScreenText) -> Self {
        StatusSegment {
            look,
            icon: None,
            text,
            show_text: true,
            state: StatusState::Plain,
            enabled: true,
            clickable: false,
            reason: None,
        }
    }

    /// An indicator: `icon` and `text`.
    #[must_use]
    pub fn indicator(look: &'a Look, icon: Icon, text: ScreenText) -> Self {
        StatusSegment {
            icon: Some(icon),
            ..StatusSegment::new(look, text)
        }
    }

    /// A button showing `icon` alone, named `text`.
    #[must_use]
    pub fn icon_button(look: &'a Look, icon: Icon, text: ScreenText) -> Self {
        StatusSegment {
            icon: Some(icon),
            show_text: false,
            clickable: true,
            ..StatusSegment::new(look, text)
        }
    }

    /// Shows the icon alone, its name the tooltip and the accessible name, as the narrow
    /// class's indicators do (viewer.md 「너비 등급과 터치 배치」 상태 표시줄).
    #[must_use]
    pub fn icon_only(mut self) -> Self {
        if self.icon.is_some() {
            self.show_text = false;
        }
        self
    }

    /// How it stands out.
    #[must_use]
    pub fn state(mut self, state: StatusState) -> Self {
        self.state = state;
        self
    }

    /// Whether it answers a press, as 「노트」 and 「메모」 do.
    #[must_use]
    pub fn clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }

    /// Whether it can be pressed; a disabled segment draws faint.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Why a disabled segment cannot be pressed, shown under the pointer in place of its
    /// text's tip.
    #[must_use]
    pub fn reason(mut self, reason: Option<ScreenText>) -> Self {
        self.reason = reason;
        self
    }
}

impl Widget for StatusSegment<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let color = match (self.enabled, self.state) {
            (false, _) => colors(ui).ink_3,
            (true, StatusState::Accent) => colors(ui).accent,
            (true, StatusState::On) => colors(ui).on_ink,
            (true, _) => colors(ui).ink_2,
        };
        let icon_side = self.icon.map_or(0.0, |_| f32::from(IconSize::S15.points()));
        // A segment wider than the room left in its row ends in an ellipsis, its whole text the
        // tooltip (viewer.md 「창 구성」 좁은 창).
        let m = Metrics::of(ui);
        let room = ui.available_width()
            - if self.clickable {
                m.status_padding * 2.0
            } else {
                0.0
            }
            - icon_side
            - if self.icon.is_some() { GAP } else { 0.0 }
            - if self.state == StatusState::On {
                ON_PADDING * 2.0
            } else {
                0.0
            };
        let galley = self
            .show_text
            .then(|| line_within(ui, self.text.as_str(), text::STATUS, color, room.max(0.0)));
        let cut = galley.as_ref().is_some_and(|g| g.elided);
        let mut width = icon_side;
        if let Some(g) = &galley {
            width += g.size().x + if self.icon.is_some() { GAP } else { 0.0 };
        }
        let padding = match self.state {
            // An icon alone is as wide as its target, at the touch sizes 44.
            StatusState::On if self.icon.is_some() && galley.is_none() => {
                ON_PADDING.max((m.status_icon - icon_side) / 2.0)
            }
            StatusState::On => ON_PADDING.max(m.status_padding),
            _ if self.icon.is_some() && galley.is_none() => (m.status_icon - icon_side) / 2.0,
            // Only what a press reaches is widened to its target; a sentence stands as written.
            _ if self.clickable => m.status_padding,
            _ => 0.0,
        };
        let size = vec2(width + padding * 2.0, m.status_segment);
        let sense = if self.clickable && self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(size, sense);
        if ui.is_rect_visible(rect) {
            let fill = match self.state {
                StatusState::On => Some(colors(ui).on),
                _ if self.clickable && self.enabled && response.hovered() => Some(colors(ui).hover),
                _ => None,
            };
            if let Some(fill) = fill {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(RADIUS), fill);
            }
            let mut x = rect.left() + padding;
            if let Some(icon) = self.icon {
                let at = pos2(x, rect.center().y - icon_side / 2.0);
                self.look
                    .paint_icon(ui, icon, IconSize::S15, at, color, self.enabled);
                x += icon_side + GAP;
            }
            if let Some(galley) = galley {
                let at = pos2(x, rect.center().y - galley.size().y / 2.0);
                ui.painter().galley(at, galley, color);
            }
        }
        match self.reason.filter(|_| !self.enabled) {
            Some(reason) => response = why_disabled(response, reason),
            None if !self.show_text || cut => {
                response = response.on_hover_text(self.text.as_str());
            }
            None => {}
        }
        let kind = if self.clickable {
            Role::Button
        } else {
            Role::Label
        };
        name(&response, kind, self.enabled, &self.text);
        response
    }
}
