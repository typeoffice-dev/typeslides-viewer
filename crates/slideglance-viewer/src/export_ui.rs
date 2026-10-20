//! What the PDF export draws: the dialog, the question when the file exists, and the bar that
//! says where the file went or why there is none. Every text is a key of `export.ftl`; the
//! state they show is `export.rs`'s.

use egui::{Context, Ui, Widget};
use slideglance_l10n::{Args, Key, Localizer, Message};
use slideglance_look::Look;
use slideglance_look::tokens::dialog::EXPORT_WIDTH;
use slideglance_look::widgets::{
    Bar, BarOutcome, Button, Checkbox, DialogButton, DialogKind, DialogOutcome, DialogSpec, Label,
    MessageKind, TextField, Tone,
};

use crate::Viewer;
use crate::export::{Form, LeftOut, LeftOutKind, Stage, cause_text, choose_location};
use crate::hosts::{ExportDialog, ViewerBarAction, ViewerDialog};
use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_DIALOG, VIEWER_PDF_DONE, VIEWER_PDF_DONE_PARTLY,
    VIEWER_PDF_EXISTS, VIEWER_PDF_EXISTS__HINT, VIEWER_PDF_EXISTS_TITLE, VIEWER_PDF_FAILURE,
    VIEWER_PDF_FILE_NAME, VIEWER_PDF_HIDDEN, VIEWER_PDF_HINT, VIEWER_PDF_LEFT_OUT_BOTH,
    VIEWER_PDF_LEFT_OUT_SVG, VIEWER_PDF_LEFT_OUT_TEXT, VIEWER_PDF_LOCATION,
    VIEWER_PDF_LOCATION_CHOOSE, VIEWER_PDF_LOCATION_VALUE, VIEWER_PDF_OPEN, VIEWER_PDF_PAGE,
    VIEWER_PDF_REPLACE, VIEWER_PDF_RETRY, VIEWER_PDF_REVEAL, VIEWER_PDF_RUN,
};

/// The width of the file name field and the location button: what is left of the export
/// dialog after the labels' column and the body's margins.
const FIELD_WIDTH: f32 = EXPORT_WIDTH - 140.0;

/// The index of the cancel button and of the primary button among a dialog's buttons.
const CANCEL: usize = 0;
const PRIMARY: usize = 1;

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
    /// Draws the export's dialog or question while one is open, and acts on what the user did.
    pub(crate) fn show_export_dialogs(&mut self, ctx: &Context) {
        let (hidden, shown) = self.export_counts();
        let Some(ViewerDialog::Export(open)) = self.hosts.dialogs.current().cloned() else {
            return;
        };
        let (look, l10n) = (&self.look, &self.l10n);
        let export_host = self.export.host.clone();
        let save_title = l10n.text(VIEWER_PDF_DIALOG);
        let outcome = self.hosts.dialogs.show(
            ctx,
            look,
            |dialog| match dialog {
                ViewerDialog::Export(ExportDialog::Form(form)) => {
                    let pages = if form.hidden { shown + hidden } else { shown };
                    let ready = form.file_name().is_some() && form.folder.is_some() && pages > 0;
                    DialogSpec {
                        title: l10n.text(VIEWER_PDF_DIALOG),
                        kind: DialogKind::Export,
                        buttons: vec![
                            DialogButton::secondary(l10n.text(VIEWER_PDF_CANCEL)),
                            DialogButton {
                                enabled: ready,
                                ..DialogButton::primary(l10n.text(VIEWER_PDF_RUN))
                            },
                        ],
                    }
                }
                ViewerDialog::Export(ExportDialog::Overwrite(_)) => DialogSpec {
                    title: l10n.text(VIEWER_PDF_EXISTS_TITLE),
                    kind: DialogKind::Question,
                    buttons: vec![
                        DialogButton::secondary(l10n.text(VIEWER_PDF_CANCEL)),
                        DialogButton::primary(l10n.text(VIEWER_PDF_REPLACE)),
                    ],
                },
            },
            |dialog, ui| match dialog {
                ViewerDialog::Export(ExportDialog::Form(form)) => {
                    let choose = export_dialog_body(ui, look, l10n, form, hidden, shown);
                    if let (true, Some(host)) = (choose, &export_host) {
                        choose_location(host.as_ref(), save_title.as_str(), form);
                    }
                }
                ViewerDialog::Export(ExportDialog::Overwrite(form)) => {
                    export_question_body(ui, l10n, form);
                }
            },
        );
        match (outcome, open) {
            (Some(DialogOutcome::Pressed(ViewerDialog::Export(dialog), index)), _) => {
                self.export_dialog_pressed(dialog, index, ctx);
            }
            (Some(DialogOutcome::Dismissed(ViewerDialog::Export(dialog))), _) => {
                if let ExportDialog::Overwrite(form) = dialog {
                    self.hosts
                        .dialogs
                        .open(ViewerDialog::Export(ExportDialog::Form(form)));
                }
            }
            (None, ExportDialog::Form(_)) => {
                // Enter runs the export as the primary button does.
                if ctx.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some(ViewerDialog::Export(ExportDialog::Form(form))) =
                        self.hosts.dialogs.current().cloned()
                    && self.export_form_ready(&form)
                {
                    self.hosts.dialogs.close();
                    self.submit_export(form, ctx);
                }
            }
            (None, ExportDialog::Overwrite(_)) => {}
        }
    }

    /// Whether the form names a file, a folder and at least one slide.
    fn export_form_ready(&self, form: &Form) -> bool {
        let (hidden, shown) = self.export_counts();
        let pages = if form.hidden { shown + hidden } else { shown };
        form.file_name().is_some() && form.folder.is_some() && pages > 0
    }

    fn export_dialog_pressed(&mut self, dialog: ExportDialog, index: usize, ctx: &Context) {
        match (dialog, index) {
            (ExportDialog::Form(_), CANCEL) => {}
            (ExportDialog::Form(form), PRIMARY) => self.submit_export(form, ctx),
            (ExportDialog::Overwrite(form), CANCEL) => self
                .hosts
                .dialogs
                .open(ViewerDialog::Export(ExportDialog::Form(form))),
            (ExportDialog::Overwrite(mut form), PRIMARY) => {
                form.replace = true;
                self.submit_export(form, ctx);
            }
            _ => {}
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
                    (
                        MessageKind::Warning,
                        Message::new(
                            VIEWER_PDF_DONE_PARTLY,
                            args.message("reason", self.left_out_message(&done.left_out)),
                        ),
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

    /// The message that says, for each kind of content the document left out, which pages
    /// it concerns.
    fn left_out_message(&self, left_out: &[LeftOut]) -> Message {
        let pages = |kind: LeftOutKind| {
            left_out.iter().find(|l| l.kind == kind).map(|l| {
                l.pages
                    .iter()
                    .map(|number| {
                        self.l10n
                            .text_with(
                                VIEWER_PDF_PAGE,
                                &Args::new().number("number", *number as f64),
                            )
                            .to_string()
                    })
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ")
            })
        };
        match (pages(LeftOutKind::Text), pages(LeftOutKind::SvgPicture)) {
            (Some(text), Some(svg)) => Message::new(
                VIEWER_PDF_LEFT_OUT_BOTH,
                Args::new().text("text_pages", text).text("svg_pages", svg),
            ),
            (Some(text), None) => {
                Message::new(VIEWER_PDF_LEFT_OUT_TEXT, Args::new().text("pages", text))
            }
            (None, Some(svg)) => {
                Message::new(VIEWER_PDF_LEFT_OUT_SVG, Args::new().text("pages", svg))
            }
            (None, None) => Message::new(VIEWER_PDF_DONE, Args::new()),
        }
    }

    /// Posts the export's bar to the message host while the export has one to show, draws
    /// the host's bar over `ui`'s area, and acts on what the user did with it.
    pub(crate) fn show_export_bar(&mut self, ui: &mut Ui) {
        match self.export_bar() {
            Some(bar) => {
                let mut posted: Bar<ViewerBarAction> = Bar::new(bar.kind, bar.message).closable();
                for (text, action) in bar.actions {
                    posted = posted.action(text, ViewerBarAction::Export(action));
                }
                if self.hosts.bars.shown() != Some(&posted) {
                    self.hosts.bars.post(posted);
                }
            }
            None => {
                if matches!(
                    self.hosts.bars.shown().and_then(|b| b.actions.first()),
                    Some(a) if matches!(a.action, ViewerBarAction::Export(_))
                ) {
                    self.hosts.bars.clear();
                }
            }
        }
        match self.hosts.bars.show(ui, &self.look, &self.l10n) {
            Some(BarOutcome::Action(ViewerBarAction::Export(action))) => {
                self.export_bar_pressed(action, ui.ctx());
            }
            Some(BarOutcome::Closed) => {
                if matches!(self.export.stage, Stage::Saved(_) | Stage::Failed(_)) {
                    self.export.stage = Stage::Idle;
                }
            }
            None => {}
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

/// The body of the export dialog: the file name, the location and the hidden slides; whether
/// the location button was pressed.
fn export_dialog_body(
    ui: &mut Ui,
    look: &Look,
    l10n: &Localizer,
    form: &mut Form,
    hidden: usize,
    shown: usize,
) -> bool {
    let pages = if form.hidden { shown + hidden } else { shown };
    let place = match &form.folder {
        Some(folder) => l10n.text_with(
            VIEWER_PDF_LOCATION_VALUE,
            &Args::new().text("folder", folder_name(folder)),
        ),
        None => l10n.text(VIEWER_PDF_LOCATION_CHOOSE),
    };
    let mut choose = false;
    egui::Grid::new("slideglance-viewer-export-fields")
        .num_columns(2)
        .show(ui, |ui| {
            ui.add(Label::new(l10n.text(VIEWER_PDF_FILE_NAME)).tone(Tone::Secondary));
            TextField::new(
                look,
                &mut form.name,
                l10n.text(VIEWER_PDF_FILE_NAME),
                FIELD_WIDTH,
            )
            .ui(ui);
            ui.end_row();
            ui.add(Label::new(l10n.text(VIEWER_PDF_LOCATION)).tone(Tone::Secondary));
            choose = Button::secondary(look, place).ui(ui).clicked();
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
    .description(l10n.text_with(VIEWER_PDF_HINT, &Args::new().number("count", pages as f64)))
    .ui(ui);
    choose
}

/// The body of the question about replacing the file `form` names.
fn export_question_body(ui: &mut Ui, l10n: &Localizer, form: &Form) {
    let (Some(file), Some(folder)) = (form.file_name(), form.folder.as_deref().map(folder_name))
    else {
        return;
    };
    ui.add(
        Label::new(l10n.text_with(
            VIEWER_PDF_EXISTS,
            &Args::new().text("file", file).text("folder", folder),
        ))
        .wrap(),
    );
    ui.add(
        Label::new(l10n.text(VIEWER_PDF_EXISTS__HINT))
            .tone(Tone::Secondary)
            .wrap(),
    );
}
