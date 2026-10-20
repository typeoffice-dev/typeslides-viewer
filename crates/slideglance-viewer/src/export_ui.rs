//! What the PDF export draws: the dialog, the question when the file exists, and the bar that
//! says where the file went or why there is none. Every text is a key of `export.ftl`; the
//! state they show is `export.rs`'s.

use egui::{Context, Frame, Id, Panel, Ui, Widget};
use slideglance_l10n::{Args, Key, Message};
use slideglance_look::widgets::{
    Button, Checkbox, Dialog, DialogButton, MessageBar, MessageKind, TextField,
};

use crate::Viewer;
use crate::export::{Form, LeftOut, LeftOutKind, Stage, cause_text};
use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_DIALOG, VIEWER_PDF_DONE, VIEWER_PDF_DONE_PARTLY,
    VIEWER_PDF_EXISTS, VIEWER_PDF_EXISTS__HINT, VIEWER_PDF_EXISTS_TITLE, VIEWER_PDF_FAILURE,
    VIEWER_PDF_FILE_NAME, VIEWER_PDF_HIDDEN, VIEWER_PDF_HINT, VIEWER_PDF_LEFT_OUT_SVG,
    VIEWER_PDF_LEFT_OUT_TEXT, VIEWER_PDF_LOCATION, VIEWER_PDF_LOCATION_CHOOSE,
    VIEWER_PDF_LOCATION_VALUE, VIEWER_PDF_OPEN, VIEWER_PDF_PAGE, VIEWER_PDF_REPLACE,
    VIEWER_PDF_RETRY, VIEWER_PDF_REVEAL, VIEWER_PDF_RUN,
};

/// The dialog's width (viewer.md 「PDF로 내보내기」).
pub(crate) const DIALOG_WIDTH: f32 = 500.0;

/// The question's width.
pub(crate) const QUESTION_WIDTH: f32 = 460.0;

/// The width of the file name field and the location button: what is left of the dialog
/// after the labels' column and the body's margins.
const FIELD_WIDTH: f32 = DIALOG_WIDTH - 140.0;

/// What the dialog was asked to do in a frame.
enum DialogAnswer {
    Stay,
    Cancel,
    Choose,
    Run,
}

/// What the question was asked to do in a frame.
enum QuestionAnswer {
    Stay,
    Back,
    Replace,
}

/// What a button of the export bar asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExportBarAction {
    Reveal,
    Open,
    Retry,
}

/// The bar the export shows once it ended: how it reads, what it says, its buttons.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ExportBar {
    pub kind: MessageKind,
    pub message: Message,
    pub actions: Vec<(Key, ExportBarAction)>,
}

impl Viewer {
    /// Draws the dialog or the question while one is open, and acts on what the user did.
    pub(crate) fn export_dialogs(&mut self, ctx: &Context) {
        match std::mem::take(&mut self.export.stage) {
            Stage::Dialog(mut form) => match self.export_dialog(ctx, &mut form) {
                DialogAnswer::Stay => self.export.stage = Stage::Dialog(form),
                DialogAnswer::Cancel => {}
                DialogAnswer::Choose => {
                    self.choose_export_location(&mut form);
                    self.export.stage = Stage::Dialog(form);
                }
                DialogAnswer::Run => self.submit_export(form, ctx),
            },
            Stage::Overwrite(mut form) => match self.export_question(ctx, &form) {
                QuestionAnswer::Stay => self.export.stage = Stage::Overwrite(form),
                QuestionAnswer::Back => self.export.stage = Stage::Dialog(form),
                QuestionAnswer::Replace => {
                    form.replace = true;
                    self.submit_export(form, ctx);
                }
            },
            other => self.export.stage = other,
        }
    }

    fn export_dialog(&self, ctx: &Context, form: &mut Form) -> DialogAnswer {
        let (look, l10n) = (&self.look, &self.l10n);
        let (hidden, shown) = self.export_counts();
        let pages = if form.hidden { shown + hidden } else { shown };
        let ready = form.file_name().is_some() && form.folder.is_some() && pages > 0;
        let mut answer = DialogAnswer::Stay;
        let place = match &form.folder {
            Some(folder) => l10n.text_with(
                VIEWER_PDF_LOCATION_VALUE,
                &Args::new().text("folder", folder_name(folder)),
            ),
            None => l10n.text(VIEWER_PDF_LOCATION_CHOOSE),
        };
        let response = Dialog::new(
            look,
            Id::unique("slideglance-viewer-export-dialog"),
            l10n.text(VIEWER_PDF_DIALOG),
        )
        .width(DIALOG_WIDTH)
        .button(DialogButton::secondary(l10n.text(VIEWER_PDF_CANCEL)))
        .button(DialogButton {
            enabled: ready,
            ..DialogButton::primary(l10n.text(VIEWER_PDF_RUN))
        })
        .show(ctx, |ui| {
            egui::Grid::new("slideglance-viewer-export-fields")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(l10n.text(VIEWER_PDF_FILE_NAME));
                    TextField::new(
                        look,
                        &mut form.name,
                        l10n.text(VIEWER_PDF_FILE_NAME),
                        FIELD_WIDTH,
                    )
                    .ui(ui);
                    ui.end_row();
                    ui.label(l10n.text(VIEWER_PDF_LOCATION));
                    if Button::secondary(look, place).ui(ui).clicked() {
                        answer = DialogAnswer::Choose;
                    }
                    ui.end_row();
                });
            Checkbox::new(
                look,
                &mut form.hidden,
                l10n.text_with(
                    VIEWER_PDF_HIDDEN,
                    &Args::new().number("count", hidden as f64),
                ),
            )
            .description(
                l10n.text_with(VIEWER_PDF_HINT, &Args::new().number("count", pages as f64)),
            )
            .ui(ui);
        });
        match response.pressed {
            Some(0) => DialogAnswer::Cancel,
            Some(_) => DialogAnswer::Run,
            None if response.dismissed => DialogAnswer::Cancel,
            None if ready && ctx.input(|i| i.key_pressed(egui::Key::Enter)) => DialogAnswer::Run,
            None => answer,
        }
    }

    fn export_question(&self, ctx: &Context, form: &Form) -> QuestionAnswer {
        let (look, l10n) = (&self.look, &self.l10n);
        let (Some(file), Some(folder)) =
            (form.file_name(), form.folder.as_deref().map(folder_name))
        else {
            return QuestionAnswer::Back;
        };
        let response = Dialog::new(
            look,
            Id::unique("slideglance-viewer-export-question"),
            l10n.text(VIEWER_PDF_EXISTS_TITLE),
        )
        .width(QUESTION_WIDTH)
        .button(DialogButton::secondary(l10n.text(VIEWER_PDF_CANCEL)))
        .button(DialogButton::primary(l10n.text(VIEWER_PDF_REPLACE)))
        .show(ctx, |ui| {
            ui.label(l10n.text_with(
                VIEWER_PDF_EXISTS,
                &Args::new().text("file", file).text("folder", folder),
            ));
            ui.label(egui::RichText::new(l10n.text(VIEWER_PDF_EXISTS__HINT).as_str()).weak());
        });
        match response.pressed {
            Some(0) => QuestionAnswer::Back,
            Some(_) => QuestionAnswer::Replace,
            None if response.dismissed => QuestionAnswer::Back,
            None => QuestionAnswer::Stay,
        }
    }

    /// The bar the export shows once it ended, if it did.
    pub(crate) fn export_bar(&self) -> Option<ExportBar> {
        match &self.export.stage {
            Stage::Saved(done) => {
                let args = Args::new()
                    .text("file", &done.file)
                    .text("folder", &done.folder);
                let (kind, message) = if done.left_out.is_empty() {
                    (MessageKind::Info, Message::new(VIEWER_PDF_DONE, args))
                } else {
                    let left_out = self.left_out_text(&done.left_out);
                    (
                        MessageKind::Warning,
                        Message::new(VIEWER_PDF_DONE_PARTLY, args.text("left_out", left_out)),
                    )
                };
                Some(ExportBar {
                    kind,
                    message,
                    actions: vec![
                        (VIEWER_PDF_REVEAL, ExportBarAction::Reveal),
                        (VIEWER_PDF_OPEN, ExportBarAction::Open),
                    ],
                })
            }
            Stage::Failed(failed) => Some(ExportBar {
                kind: MessageKind::Error,
                message: Message::new(
                    VIEWER_PDF_FAILURE,
                    Args::new().text("reason", cause_text(&self.l10n, &failed.cause)),
                ),
                actions: vec![(VIEWER_PDF_RETRY, ExportBarAction::Retry)],
            }),
            _ => None,
        }
    }

    /// One sentence for each kind of content the document left out, naming its pages.
    fn left_out_text(&self, left_out: &[LeftOut]) -> String {
        let sentences: Vec<String> = left_out
            .iter()
            .map(|item| {
                let pages: Vec<String> = item
                    .pages
                    .iter()
                    .map(|number| {
                        self.l10n
                            .text_with(
                                VIEWER_PDF_PAGE,
                                &Args::new().number("number", *number as f64),
                            )
                            .to_string()
                    })
                    .collect();
                let key = match item.kind {
                    LeftOutKind::Text => VIEWER_PDF_LEFT_OUT_TEXT,
                    LeftOutKind::SvgPicture => VIEWER_PDF_LEFT_OUT_SVG,
                };
                self.l10n
                    .text_with(key, &Args::new().text("pages", pages.join(" · ")))
                    .to_string()
            })
            .collect();
        sentences.join(" ")
    }

    /// Draws the export's bar under the toolbar, and acts on its buttons.
    pub(crate) fn show_export_bar(&mut self, ui: &mut Ui) {
        let Some(bar) = self.export_bar() else {
            return;
        };
        let mut pressed = None;
        let mut closed = false;
        Panel::top("slideglance-viewer-export-bar")
            .frame(Frame::NONE)
            .show(ui, |ui| {
                let mut widget = MessageBar::new(
                    &self.look,
                    &self.l10n,
                    bar.kind,
                    self.l10n.message(&bar.message),
                )
                .closable();
                for (text, _) in &bar.actions {
                    widget = widget.action(self.l10n.text(*text));
                }
                let drawn = widget.show(ui);
                pressed = drawn.action.map(|i| bar.actions[i].1);
                closed = drawn.closed;
            });
        if closed {
            self.export.stage = Stage::Idle;
        } else if let Some(action) = pressed {
            self.export_bar_pressed(action, ui.ctx());
        }
    }

    fn export_bar_pressed(&mut self, action: ExportBarAction, ctx: &Context) {
        match action {
            ExportBarAction::Reveal | ExportBarAction::Open => {
                let Stage::Saved(done) = &self.export.stage else {
                    return;
                };
                let (path, file) = (done.path.clone(), done.file.clone());
                match action {
                    ExportBarAction::Reveal => self.reveal_export(&path, &file),
                    _ => self.open_export(&path, &file),
                }
            }
            ExportBarAction::Retry => {
                if let Stage::Failed(failed) = std::mem::take(&mut self.export.stage) {
                    self.submit_export(failed.form, ctx);
                }
            }
        }
    }
}

/// The name of `folder` as the dialog and the bars say it: its last part.
pub(crate) fn folder_name(folder: &std::path::Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}
