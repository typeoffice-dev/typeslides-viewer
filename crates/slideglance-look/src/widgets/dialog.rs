//! The dialog frame: a white box over a dark backdrop, with a heading, a body and a row of
//! buttons at the bottom right, the primary one at the right end (viewer.md 「위젯」 대화상자 틀).

use egui::{
    Align, Align2, Context, CornerRadius, Frame, Id, Layout, Margin, Modal, Rect, RichText, Sense,
    Stroke, Ui, Vec2, Widget, accesskit, vec2,
};
use slideglance_l10n::ScreenText;

use super::Button;
use crate::Look;
use crate::fonts::bold;
use crate::form::Form;
use crate::palette::{colors, colors_of};
use crate::tokens::dialog::*;
use crate::tokens::{LINE_WIDTH, text, touch};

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

    /// Draws the dialog over everything in `ctx`, its body drawn by `body`. Its width is its
    /// kind's or the window's less [`touch::MARGIN`] on each side, whichever is smaller; in the
    /// narrow layout its buttons stand across it one under another, the primary one on top;
    /// on a phone it is a sheet along the window's bottom, as wide as the window, which a
    /// question closes by its buttons alone (viewer.md 「너비 등급과 터치 배치」 대화상자,
    /// 「휴대폰 등급」 대화상자).
    pub fn show<R>(self, ctx: &Context, body: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        let p = colors_of(ctx);
        let form = Form::get(ctx);
        let screen = ctx.content_rect();
        let sheet = form.phone;
        let width = match sheet {
            true => screen.width(),
            false => self.kind.width().min(screen.width() - 2.0 * touch::MARGIN),
        };
        let radius = match sheet {
            true => CornerRadius {
                nw: touch::SHEET_RADIUS,
                ne: touch::SHEET_RADIUS,
                sw: 0,
                se: 0,
            },
            false => CornerRadius::same(RADIUS),
        };
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(radius)
            .shadow(SHADOW)
            .inner_margin(Margin::ZERO);
        // Screen readers and the accessibility tree read the box as a dialog named by its title,
        // holding its heading, its body and its buttons.
        let mut area = Modal::default_area(self.id).accessible_name(self.title.as_str());
        if sheet {
            area = area.anchor(Align2::CENTER_BOTTOM, Vec2::ZERO);
        }
        let modal = Modal::new(self.id)
            .area(area)
            .backdrop_color(BACKDROP)
            .frame(frame);
        let mut pressed = None;
        let stacked = form.narrow();
        let modal = modal.show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            if sheet {
                let (rect, _) = ui
                    .allocate_exact_size(vec2(width, touch::SHEET_HANDLE.y * 3.0), Sense::hover());
                ui.painter().rect_filled(
                    Rect::from_center_size(rect.center(), touch::SHEET_HANDLE),
                    CornerRadius::same((touch::SHEET_HANDLE.y / 2.0) as u8),
                    p.ink_3,
                );
            }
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
                let mut add = |ui: &mut Ui, index: usize, b: &DialogButton| {
                    let widget = if b.primary {
                        Button::primary(self.look, b.text.clone())
                    } else {
                        Button::secondary(self.look, b.text.clone())
                    };
                    if widget.enabled(b.enabled).ui(ui).clicked() {
                        pressed = Some(index);
                    }
                };
                match stacked {
                    // One under another across the dialog, the primary (added last) on top.
                    true => {
                        ui.with_layout(Layout::top_down_justified(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.y = BUTTON_GAP;
                            for (index, b) in self.buttons.iter().enumerate().rev() {
                                add(ui, index, b);
                            }
                        });
                    }
                    false => {
                        ui.with_layout(
                            Layout::right_to_left(Align::Center).with_main_wrap(true),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = BUTTON_GAP;
                                for (index, b) in self.buttons.iter().enumerate().rev() {
                                    add(ui, index, b);
                                }
                            },
                        );
                    }
                }
            });
            inner
        });
        // The dialog's node is the modal area's (its id is the dialog's); the area gives it no
        // extent of its own, so it takes the box's.
        let rect = modal.response.rect;
        ctx.accesskit_node_builder(self.id, |node| {
            node.set_bounds(accesskit::Rect {
                x0: rect.min.x.into(),
                y0: rect.min.y.into(),
                x1: rect.max.x.into(),
                y1: rect.max.y.into(),
            });
        });
        // On a touch screen a question closes by its buttons alone, as a dialog or as a sheet
        // (mockup 「뷰어 태블릿 · 대화상자 · 좁은 폭」, 「뷰어 휴대폰 · 대화상자 시트」).
        let asks = form.touch() && self.kind == DialogKind::Question;
        DialogResponse {
            dismissed: modal.should_close() && !(asks && modal.backdrop_response.clicked()),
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
