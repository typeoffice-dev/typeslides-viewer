//! The text field: 26 points high, a `#C8C8C8` border, and when it has the focus the accent
//! border with a ring of the light accent (viewer.md 「위젯」 글자 칸).

use egui::{
    Align2, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Margin, Rect, Response, RichText,
    Role, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Widget, WidgetInfo, pos2,
    vec2,
};
use slideglance_l10n::ScreenText;

use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::tokens::field::*;
use crate::tokens::{ACCENT, ACCENT_SOFT, FIELD_BORDER, INK, INK_3, LINE_WIDTH, PANEL, text};

/// A one-line text field editing `text`, `width` points wide, with an optional icon before the
/// text and a hint shown while it is empty. The find field of the toolbar is one, 240 wide
/// (viewer.md 「창 구성」).
#[derive(Debug)]
pub struct TextField<'a> {
    look: &'a Look,
    text: &'a mut String,
    name: ScreenText,
    hint: Option<ScreenText>,
    icon: Option<Icon>,
    width: f32,
    enabled: bool,
}

impl<'a> TextField<'a> {
    /// A field named `name` (for screen readers) editing `text`, `width` points wide.
    #[must_use]
    pub fn new(look: &'a Look, text: &'a mut String, name: ScreenText, width: f32) -> Self {
        TextField {
            look,
            text,
            name,
            hint: None,
            icon: None,
            width,
            enabled: true,
        }
    }

    /// Shows `hint` while the field is empty.
    #[must_use]
    pub fn hint(mut self, hint: ScreenText) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Draws `icon` before the text.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether the field can be edited.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for TextField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, _) = ui.allocate_exact_size(vec2(self.width, HEIGHT), Sense::hover());
        let frame = ui.painter().add(Shape::Noop);
        let ring = ui.painter().add(Shape::Noop);
        let mut left = rect.left() + PADDING;
        if let Some(icon) = self.icon {
            let side = f32::from(IconSize::S14.points());
            self.look.paint_icon(
                ui,
                icon,
                IconSize::S14,
                pos2(left, rect.center().y - side / 2.0),
                INK_3,
                self.enabled,
            );
            left += side + GAP;
        }
        let inner = Rect::from_min_max(
            pos2(left, rect.top()),
            pos2(rect.right() - PADDING, rect.bottom()),
        );
        let font = FontId::new(text::BODY, FontFamily::Proportional);
        let mut edit = TextEdit::singleline(self.text)
            .frame(Frame::NONE)
            .font(font)
            .text_color(INK)
            .desired_width(inner.width())
            .margin(Margin::ZERO)
            .align(Align2::LEFT_CENTER);
        if let Some(hint) = &self.hint {
            edit = edit.hint_text(RichText::new(hint.as_str()).color(INK_3));
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
        let response = child
            .add_enabled(self.enabled, edit)
            .on_hover_cursor(CursorIcon::Text);
        let focused = response.has_focus();
        let radius = CornerRadius::same(RADIUS);
        let border = if focused { ACCENT } else { FIELD_BORDER };
        ui.painter()
            .set(frame, Shape::rect_filled(rect, radius, PANEL));
        ui.painter().set(
            ring,
            Shape::rect_stroke(
                rect,
                radius,
                Stroke::new(LINE_WIDTH, border),
                StrokeKind::Inside,
            ),
        );
        if focused {
            ui.painter().rect_stroke(
                rect.expand(RING / 2.0),
                CornerRadius::same(RADIUS + 1),
                Stroke::new(RING, ACCENT_SOFT),
                StrokeKind::Middle,
            );
        }
        let name = self.name.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::TextInput, true, name.clone()));
        response
    }
}
