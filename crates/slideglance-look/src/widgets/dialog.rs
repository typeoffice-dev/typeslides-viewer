//! The dialog frame: a white box over a dark backdrop, with a heading, a body and a row of
//! buttons at the bottom right, the primary one at the right end (viewer.md 「위젯」 대화상자 틀).

use egui::{
    Align, Context, CornerRadius, Frame, Id, Layout, Margin, Modal, RichText, Stroke, Ui, Widget,
};
use slideglance_l10n::ScreenText;

use super::Button;
use crate::Look;
use crate::fonts::bold;
use crate::palette::{colors, colors_of};
use crate::tokens::dialog::*;
use crate::tokens::{LINE_WIDTH, text};

/// One button of a dialog's button row.
#[derive(Clone, Debug)]
pub struct DialogButton {
    /// Its text.
    pub text: ScreenText,
    /// Whether it is the primary button, drawn at the row's right end in the accent colour.
    pub primary: bool,
    /// Whether it can be pressed.
    pub enabled: bool,
}

impl DialogButton {
    /// The primary button `text`.
    #[must_use]
    pub fn primary(text: ScreenText) -> Self {
        DialogButton {
            text,
            primary: true,
            enabled: true,
        }
    }

    /// A secondary button `text`.
    #[must_use]
    pub fn secondary(text: ScreenText) -> Self {
        DialogButton {
            text,
            primary: false,
            enabled: true,
        }
    }
}

/// What a dialog's user did this frame.
#[derive(Debug)]
pub struct DialogResponse<R> {
    /// What the body returned.
    pub inner: R,
    /// The button pressed, by its index among the buttons given.
    pub pressed: Option<usize>,
    /// Whether the user asked to close it (Esc, or a press on the backdrop).
    pub dismissed: bool,
}

/// What a dialog is, which sets its width (viewer.md 「PDF로 내보내기」, mockup `.dlg`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogKind {
    /// A dialog of its own: [`DIALOG_WIDTH`].
    #[default]
    Standard,
    /// 「PDF로 내보내기」: [`EXPORT_WIDTH`].
    Export,
    /// A question before an action, as 「같은 이름의 파일이 있습니다」: [`QUESTION_WIDTH`].
    Question,
}

impl DialogKind {
    /// The width of a dialog of this kind.
    #[must_use]
    pub fn width(self) -> f32 {
        match self {
            DialogKind::Standard => DIALOG_WIDTH,
            DialogKind::Export => EXPORT_WIDTH,
            DialogKind::Question => QUESTION_WIDTH,
        }
    }
}

/// A modal dialog titled `title`, as wide as its [`DialogKind`] makes it.
#[derive(Debug)]
pub struct Dialog<'a> {
    look: &'a Look,
    id: Id,
    title: ScreenText,
    kind: DialogKind,
    buttons: Vec<DialogButton>,
}

impl<'a> Dialog<'a> {
    /// The dialog `id` titled `title`, with no buttons yet.
    #[must_use]
    pub fn new(look: &'a Look, id: Id, title: ScreenText) -> Self {
        Dialog {
            look,
            id,
            title,
            kind: DialogKind::Standard,
            buttons: Vec::new(),
        }
    }

    /// Makes the dialog one of `kind`, as wide as that kind is.
    #[must_use]
    pub fn kind(mut self, kind: DialogKind) -> Self {
        self.kind = kind;
        self
    }

    /// Adds `button`; the buttons stand in the order added, so the primary one is added last.
    #[must_use]
    pub fn button(mut self, button: DialogButton) -> Self {
        self.buttons.push(button);
        self
    }

    /// Draws the dialog over everything in `ctx`, its body drawn by `body`.
    pub fn show<R>(self, ctx: &Context, body: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        let p = colors_of(ctx);
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(CornerRadius::same(RADIUS))
            .shadow(SHADOW)
            .inner_margin(Margin::ZERO);
        let mut pressed = None;
        let modal = Modal::new(self.id)
            .backdrop_color(BACKDROP)
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(self.kind.width());
                ui.spacing_mut().item_spacing.y = 0.0;
                Frame::new().inner_margin(HEADING_MARGIN).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(self.title.as_str())
                            .size(text::DIALOG_TITLE)
                            .family(bold())
                            .color(p.ink),
                    );
                });
                separator(ui);
                let inner = Frame::new()
                    .inner_margin(BODY_MARGIN)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = BODY_GAP;
                        body(ui)
                    })
                    .inner;
                separator(ui);
                Frame::new().inner_margin(FOOTER_MARGIN).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.with_layout(
                        Layout::right_to_left(Align::Center).with_main_wrap(true),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = BUTTON_GAP;
                            for (index, b) in self.buttons.iter().enumerate().rev() {
                                let widget = if b.primary {
                                    Button::primary(self.look, b.text.clone())
                                } else {
                                    Button::secondary(self.look, b.text.clone())
                                };
                                if widget.enabled(b.enabled).ui(ui).clicked() {
                                    pressed = Some(index);
                                }
                            }
                        },
                    );
                });
                inner
            });
        DialogResponse {
            dismissed: modal.should_close(),
            inner: modal.inner,
            pressed,
        }
    }
}

fn separator(ui: &mut Ui) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(LINE_WIDTH, colors(ui).line_soft),
    );
    ui.add_space(1.0);
}
