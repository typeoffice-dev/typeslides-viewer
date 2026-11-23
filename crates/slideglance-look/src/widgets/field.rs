//! The text field: 26 points high (a field of several lines one line more for each further
//! line), a `#C8C8C8` border, and when it has the focus the accent
//! border with a ring of the light accent (viewer.md 「위젯」 글자 칸). It is the one input
//! widget of both apps: an input method's composition in it follows the canvas's rules
//! (`field_compose`), so the owner's value changes only when a composition is committed.

use std::sync::Arc;

use egui::response::Flags;
use egui::{
    Align2, AsIdSalt, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Galley, IdSalt, Margin,
    Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Widget,
    WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::field_compose::FieldComposition;
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::field::*;
use crate::tokens::{LINE_WIDTH, text};

/// A one-line text field editing `text`, `width` points wide, with an optional icon before the
/// text and a hint shown while it is empty. The find field of the toolbar is one, 240 wide
/// (viewer.md 「창 구성」). A field of several lines ([`TextField::multiline`]) wraps its
/// words and takes Return as a new line, as the description field of 「대체 텍스트」 does; its
/// composition follows the same rules. A masked field ([`TextField::masked`]) draws a bullet for each
/// character, as the password field of 「열기 암호」 does: what is typed is never drawn, never
/// copied and never published to screen readers, which read the field as a password field.
#[derive(Debug)]
pub struct TextField<'a> {
    look: &'a Look,
    text: &'a mut String,
    name: ScreenText,
    hint: Option<ScreenText>,
    shortcut: Option<ScreenText>,
    icon: Option<Icon>,
    width: f32,
    enabled: bool,
    masked: bool,
    /// The lines the field shows: one for a one-line field.
    rows: usize,
    /// What tells this field apart from the other fields of its parent: its name unless given.
    id_salt: Option<IdSalt>,
    /// Drawn on the ground it stands on, with no fill and no border (the title bar's command
    /// search, viewer.md 「색」 제목 표시줄 검색).
    bare: bool,
    /// A dialog's field: 25.5 high where the others are 24 (viewer.md 「위젯」 대화상자 글자 칸).
    dialog: bool,
    /// The room kept at its right end for what the owner draws inside it (a size field's arrows).
    inset_right: f32,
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
            shortcut: None,
            icon: None,
            width,
            enabled: true,
            masked: false,
            rows: 1,
            id_salt: None,
            bare: false,
            dialog: false,
            inset_right: 0.0,
        }
    }

    /// Draws the field on the ground it stands on: no fill, no border, its icon, hint and
    /// shortcut in the title bar search's colour (PowerPoint 16.114's title bar search,
    /// measured). The focus ring stays.
    #[must_use]
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    /// Draws the field as a dialog's: 25.5 high (viewer.md 「위젯」 대화상자 글자 칸).
    #[must_use]
    pub fn dialog(mut self) -> Self {
        self.dialog = true;
        self
    }

    /// Keeps `width` points at the field's right end free of its text, for what the owner draws
    /// inside the field there (a size field's arrows, PowerPoint 16.114's, measured).
    #[must_use]
    pub fn inset_right(mut self, width: f32) -> Self {
        self.inset_right = width;
        self
    }

    /// Tells this field apart from another field of the same name in the same parent. A field's
    /// identity (its focus, its cursor and the composition an input method stands in it) is its
    /// parent's stable id and its name, so a field that appears or disappears beside it does not
    /// move that state to another field; two fields of one name in one parent each give a salt
    /// (egui's id clash check marks the pair otherwise).
    #[must_use]
    pub fn id_salt(mut self, salt: impl AsIdSalt) -> Self {
        self.id_salt = Some(IdSalt::new(salt));
        self
    }

    /// Masks what is typed: a password field.
    #[must_use]
    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// A field of `rows` lines (at least one) that wraps its words and takes Return as a new
    /// line.
    #[must_use]
    pub fn multiline(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Shows `hint` while the field is empty.
    #[must_use]
    pub fn hint(mut self, hint: ScreenText) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Shows `shortcut` at the field's end while it is empty and has no focus, in the hint's
    /// colour and the small size (the find field's 「⌘F」).
    #[must_use]
    pub fn shortcut(mut self, shortcut: ScreenText) -> Self {
        self.shortcut = Some(shortcut);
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
        let font = FontId::new(text::BODY, FontFamily::Proportional);
        let multiline = self.rows > 1;
        // A field of several lines is a one-line field's height and a line more for each
        // further line, its first line where a one-line field's stands.
        let line = ui.ctx().fonts_mut(|f| f.row_height(&font));
        let extra = (self.rows - 1) as f32 * line;
        let base = match self.dialog {
            true => DIALOG_HEIGHT,
            false => HEIGHT,
        };
        let height = (base + extra).max(Metrics::of(ui).min_target);
        let salt = self
            .id_salt
            .unwrap_or_else(|| IdSalt::new(self.name.as_str()));
        let edit_id = ui
            .scope_id()
            .with("slideglance_look::TextField")
            .with_salt(salt);
        let (rect, _) = ui.allocate_exact_size(vec2(self.width, height), Sense::hover());
        let frame = ui.painter().add(Shape::Noop);
        let ring = ui.painter().add(Shape::Noop);
        // The icon, the hint and the shortcut: faint, or the title bar search's colour.
        let quiet = match self.bare {
            true => colors(ui).search_ink,
            false => colors(ui).ink_3,
        };
        let mut left = rect.left() + PADDING;
        if let Some(icon) = self.icon {
            let side = f32::from(IconSize::S14.points());
            self.look.paint_icon(
                ui,
                icon,
                IconSize::S14,
                pos2(left, rect.center().y - side / 2.0),
                quiet,
                self.enabled,
            );
            left += side + GAP;
        }
        let mut right = rect.right() - PADDING - self.inset_right;
        let shortcut = self.shortcut.as_ref().map(|s| {
            let galley = shortcut_galley(ui, s);
            right -= galley.size().x + GAP;
            galley
        });
        let inset = match multiline {
            true => ((base - line) / 2.0).max(0.0),
            false => 0.0,
        };
        let inner = Rect::from_min_max(
            pos2(left, rect.top() + inset),
            pos2(right, rect.bottom() - inset),
        );
        let mut composing = FieldComposition::load(ui, edit_id);
        composing.before(ui, edit_id, inner, self.text);
        // The hint gives way to a composition as it does to a value.
        let empty = self.text.is_empty() && !composing.composing();
        let edit = match multiline {
            true => TextEdit::multiline(composing.shown()).desired_rows(self.rows),
            false => TextEdit::singleline(composing.shown()),
        };
        let edit = edit
            .id(edit_id)
            .password(self.masked)
            .frame(Frame::NONE)
            .font(font)
            .text_color(colors(ui).ink)
            .desired_width(inner.width())
            .margin(Margin::ZERO)
            .align(match multiline {
                true => Align2::LEFT_TOP,
                false => Align2::LEFT_CENTER,
            });
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
        let output = child.add_enabled_ui(self.enabled, |ui| edit.show(ui)).inner;
        let mut response = output.response.response.on_hover_cursor(CursorIcon::Text);
        let focused = response.has_focus();
        let value = composing.after(ui, edit_id, focused, output.cursor_range);
        // Changed only when the value the owner holds changes: a composing key changes what
        // the field shows, not its value.
        let changed = value != *self.text;
        response.flags.set(Flags::CHANGED, changed);
        if changed {
            *self.text = value;
        }
        composing.store(ui, edit_id);
        // The hint is drawn here rather than by the text edit, which would shorten it: the
        // toolbar widens the field to its hint instead (viewer.md 「위젯」: widgets never cut
        // the app's words).
        if let Some(hint) = &self.hint
            && empty
        {
            let galley = ui.painter().layout_no_wrap(
                hint.as_str().to_owned(),
                FontId::new(text::BODY, FontFamily::Proportional),
                quiet,
            );
            let top = match multiline {
                true => inner.top(),
                false => rect.center().y - galley.size().y / 2.0,
            };
            ui.painter().galley(pos2(inner.left(), top), galley, quiet);
        }
        if let Some(galley) = shortcut
            && empty
            && !focused
        {
            let at = pos2(
                rect.right() - PADDING - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, quiet);
        }
        let radius = CornerRadius::same(RADIUS);
        let border = match (focused, self.enabled) {
            (true, _) => colors(ui).accent,
            (false, true) => colors(ui).field_border,
            (false, false) => colors(ui).field_border_off,
        };
        // A bare field draws its border only while it has the keyboard.
        if !self.bare {
            ui.painter()
                .set(frame, Shape::rect_filled(rect, radius, colors(ui).panel));
        }
        if !self.bare || focused {
            ui.painter().set(
                ring,
                Shape::rect_stroke(
                    rect,
                    radius,
                    Stroke::new(LINE_WIDTH, border),
                    StrokeKind::Inside,
                ),
            );
        }
        if focused {
            ui.painter().rect_stroke(
                rect.expand(RING / 2.0),
                CornerRadius::same(RADIUS + 1),
                Stroke::new(RING, colors(ui).accent_soft),
                StrokeKind::Middle,
            );
        }
        let name = self.name.as_str().to_owned();
        // The text edit refines its node to a password field; the name given here keeps that.
        let role = match (self.masked, multiline) {
            (true, _) => Role::PasswordInput,
            (false, true) => Role::MultilineTextInput,
            (false, false) => Role::TextInput,
        };
        response.widget_info(move || WidgetInfo::labeled(role, true, name.clone()));
        response
    }
}

/// A field's shortcut text as it is drawn at the field's end.
pub(crate) fn shortcut_galley(ui: &Ui, shortcut: &ScreenText) -> Arc<Galley> {
    ui.painter().layout_no_wrap(
        shortcut.as_str().to_owned(),
        FontId::new(text::SMALL, FontFamily::Proportional),
        colors(ui).ink_3,
    )
}
