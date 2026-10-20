//! What the PDF export draws: the dialog, the question when the file exists, and the bar that
//! says where the file went or why there is none. Every text is a key of `export.ftl`; the
//! state they show is `export.rs`'s.

use egui::{
    Align, Button, Context, Frame, Key, Layout, Margin, Modal, Panel, RichText, TextEdit, Ui, vec2,
};
use slideglance_l10n::{Args, Key as L10nKey, ScreenText};

use crate::Viewer;
use crate::export::{Form, Stage, cause_text};
use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_CLOSE, VIEWER_PDF_DIALOG, VIEWER_PDF_DONE,
    VIEWER_PDF_DONE_PARTLY, VIEWER_PDF_EXISTS, VIEWER_PDF_EXISTS__HINT, VIEWER_PDF_EXISTS_TITLE,
    VIEWER_PDF_FAILURE, VIEWER_PDF_FILE_NAME, VIEWER_PDF_HIDDEN, VIEWER_PDF_HINT,
    VIEWER_PDF_LOCATION, VIEWER_PDF_LOCATION_CHOOSE, VIEWER_PDF_OPEN, VIEWER_PDF_REPLACE,
    VIEWER_PDF_RETRY, VIEWER_PDF_REVEAL, VIEWER_PDF_RUN,
};

/// The dialog's width.
pub(crate) const DIALOG_WIDTH: f32 = 500.0;

/// The question's width.
pub(crate) const QUESTION_WIDTH: f32 = 460.0;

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

/// What the bar was asked to do in a frame.
#[derive(Clone, Copy)]
enum BarAnswer {
    Stay,
    Close,
    Reveal,
    Open,
    Retry,
}

/// How a bar reads: what it tells is good, partly good or bad.
#[derive(Clone, Copy)]
enum BarKind {
    Info,
    Warning,
    Error,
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
        let (hidden, shown) = self.export_counts();
        let pages = if form.hidden { shown + hidden } else { shown };
        let ready = form.file_name().is_some() && form.folder.is_some() && pages > 0;
        let mut answer = DialogAnswer::Stay;
        let modal =
            Modal::new(egui::Id::unique("slideglance-viewer-export-dialog")).show(ctx, |ui| {
                ui.set_width(DIALOG_WIDTH);
                ui.label(RichText::from(self.l10n.text(VIEWER_PDF_DIALOG)).heading());
                ui.add_space(8.0);
                egui::Grid::new("slideglance-viewer-export-fields")
                    .num_columns(2)
                    .spacing(vec2(12.0, 8.0))
                    .show(ui, |ui| {
                        let label = ui.label(self.l10n.text(VIEWER_PDF_FILE_NAME));
                        ui.add(
                            TextEdit::singleline(&mut form.name)
                                .desired_width(DIALOG_WIDTH - 120.0),
                        )
                        .labelled_by(label.id);
                        ui.end_row();
                        ui.label(self.l10n.text(VIEWER_PDF_LOCATION));
                        let place = match &form.folder {
                            Some(folder) => folder.file_name().map_or_else(
                                || folder.display().to_string(),
                                |n| n.to_string_lossy().into_owned(),
                            ),
                            None => self.l10n.text(VIEWER_PDF_LOCATION_CHOOSE).to_string(),
                        };
                        if ui.button(place).clicked() {
                            answer = DialogAnswer::Choose;
                        }
                        ui.end_row();
                    });
                ui.add_space(8.0);
                ui.checkbox(
                    &mut form.hidden,
                    self.l10n.text_with(
                        VIEWER_PDF_HIDDEN,
                        &Args::new().number("count", hidden as f64),
                    ),
                );
                ui.label(
                    RichText::from(
                        self.l10n
                            .text_with(VIEWER_PDF_HINT, &Args::new().number("count", pages as f64)),
                    )
                    .weak()
                    .small(),
                );
                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let run = ui.add_enabled(ready, Button::new(self.l10n.text(VIEWER_PDF_RUN)));
                    if run.clicked() || (ready && ui.input(|i| i.key_pressed(Key::Enter))) {
                        answer = DialogAnswer::Run;
                    }
                    if ui.button(self.l10n.text(VIEWER_PDF_CANCEL)).clicked() {
                        answer = DialogAnswer::Cancel;
                    }
                });
            });
        if modal.should_close() {
            answer = DialogAnswer::Cancel;
        }
        answer
    }

    fn export_question(&self, ctx: &Context, form: &Form) -> QuestionAnswer {
        let (Some(file), Some(folder)) = (
            form.file_name(),
            form.folder.as_ref().map(|f| {
                f.file_name().map_or_else(
                    || f.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                )
            }),
        ) else {
            return QuestionAnswer::Back;
        };
        let mut answer = QuestionAnswer::Stay;
        let modal =
            Modal::new(egui::Id::unique("slideglance-viewer-export-question")).show(ctx, |ui| {
                ui.set_width(QUESTION_WIDTH);
                ui.label(RichText::from(self.l10n.text(VIEWER_PDF_EXISTS_TITLE)).heading());
                ui.add_space(8.0);
                ui.label(self.l10n.text_with(
                    VIEWER_PDF_EXISTS,
                    &Args::new().text("file", file).text("folder", folder),
                ));
                ui.label(
                    RichText::from(self.l10n.text(VIEWER_PDF_EXISTS__HINT))
                        .weak()
                        .small(),
                );
                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(self.l10n.text(VIEWER_PDF_REPLACE)).clicked() {
                        answer = QuestionAnswer::Replace;
                    }
                    if ui.button(self.l10n.text(VIEWER_PDF_CANCEL)).clicked() {
                        answer = QuestionAnswer::Back;
                    }
                });
            });
        if modal.should_close() {
            answer = QuestionAnswer::Back;
        }
        answer
    }

    /// Draws the bar of a finished export under the toolbar, and acts on its buttons.
    pub(crate) fn export_bar(&mut self, ui: &mut Ui) {
        let (kind, text, buttons): (BarKind, ScreenText, &[(BarAnswer, L10nKey)]) =
            match &self.export.stage {
                Stage::Saved(done) => {
                    let args = Args::new()
                        .text("file", &done.file)
                        .text("folder", &done.folder)
                        .number("count", done.pages_left_out as f64);
                    let (kind, key) = match done.pages_left_out {
                        0 => (BarKind::Info, VIEWER_PDF_DONE),
                        _ => (BarKind::Warning, VIEWER_PDF_DONE_PARTLY),
                    };
                    (
                        kind,
                        self.l10n.text_with(key, &args),
                        &[
                            (BarAnswer::Reveal, VIEWER_PDF_REVEAL),
                            (BarAnswer::Open, VIEWER_PDF_OPEN),
                        ],
                    )
                }
                Stage::Failed(failed) => (
                    BarKind::Error,
                    self.l10n.text_with(
                        VIEWER_PDF_FAILURE,
                        &Args::new().text("reason", cause_text(&self.l10n, &failed.cause)),
                    ),
                    &[(BarAnswer::Retry, VIEWER_PDF_RETRY)],
                ),
                _ => return,
            };
        let mut answer = BarAnswer::Stay;
        Panel::top("slideglance-viewer-export-bar").show(ui, |ui| {
            let fill = match kind {
                BarKind::Info => ui.visuals().faint_bg_color,
                BarKind::Warning => ui.visuals().warn_fg_color.gamma_multiply(0.18),
                BarKind::Error => ui.visuals().error_fg_color.gamma_multiply(0.18),
            };
            Frame::new()
                .fill(fill)
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(text);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(self.l10n.text(VIEWER_PDF_CLOSE)).clicked() {
                                answer = BarAnswer::Close;
                            }
                            for (action, key) in buttons.iter().rev() {
                                if ui.button(self.l10n.text(*key)).clicked() {
                                    answer = *action;
                                }
                            }
                        });
                    });
                });
        });
        self.act_on_bar(answer, ui.ctx());
    }

    fn act_on_bar(&mut self, answer: BarAnswer, ctx: &Context) {
        match answer {
            BarAnswer::Stay => {}
            BarAnswer::Close => self.export.stage = Stage::Idle,
            BarAnswer::Reveal | BarAnswer::Open => {
                let Stage::Saved(done) = &self.export.stage else {
                    return;
                };
                let (path, file) = (done.path.clone(), done.file.clone());
                match answer {
                    BarAnswer::Reveal => self.reveal_export(&path, &file),
                    _ => self.open_export(&path, &file),
                }
            }
            BarAnswer::Retry => {
                if let Stage::Failed(failed) = std::mem::take(&mut self.export.stage) {
                    self.submit_export(failed.form, ctx);
                }
            }
        }
    }
}
