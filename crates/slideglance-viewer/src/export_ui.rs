//! What the PDF export shows: the dialog, the question when the file exists, and the content
//! of the bar that says where the file went or why there is none, which the window's one bar
//! host shows (`hosts.rs`). Every text is a key of `pdf.ftl`; the state they show is
//! `export.rs`'s.

use std::path::Path;

use egui::{Context, Ui, Widget};
use typecore_commands::CoreCommand;
use typecore_l10n::{Args, Key, Localizer, Message, ScreenText};
use typecore_look::Look;
use typecore_look::tokens::dialog::EXPORT_WIDTH;
use typecore_look::widgets::{
    Button, Checkbox, DialogButton, DialogKind, DialogOutcome, DialogSpec, Label, MessageKind,
    TextField, Tone, WarningLine,
};

use crate::App;
use crate::Viewer;
use crate::commands::{Command, ViewerCommands};
use crate::download::download_spec;
use crate::export::{Form, LeftOut, LeftOutKind, Stage, cause_text};
use crate::fonts_ui::fonts_spec;
use crate::hosts::{ExportDialog, SlidesDialog, ViewerDialog, failure_body, failure_spec};
use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_DIALOG, VIEWER_PDF_DONE, VIEWER_PDF_DONE_PARTLY,
    VIEWER_PDF_EXISTS, VIEWER_PDF_EXISTS__HINT, VIEWER_PDF_EXISTS_TITLE, VIEWER_PDF_FAILURE,
    VIEWER_PDF_FILE_NAME, VIEWER_PDF_HIDDEN, VIEWER_PDF_HINT, VIEWER_PDF_LEFT_OUT_BOTH,
    VIEWER_PDF_LEFT_OUT_SVG, VIEWER_PDF_LEFT_OUT_TEXT, VIEWER_PDF_LOCATION,
    VIEWER_PDF_LOCATION_CHOOSE, VIEWER_PDF_LOCATION_VALUE, VIEWER_PDF_OPEN, VIEWER_PDF_PAGE,
    VIEWER_PDF_REPLACE, VIEWER_PDF_RETRY, VIEWER_PDF_REVEAL, VIEWER_PDF_RUN, VIEWER_PDF_VARIANT,
};
use crate::links::{link_body_ui, link_spec};
use crate::recent::shown_name;
use crate::variants::combination_name;
use slideglance_panels::show::{keep_ink_body, keep_ink_spec};
use slideglance_panels::unlocking::UNLOCKING_TEXTS;
use typecore_panels::unlocking::{
    password_body, password_spec, repair_body, repair_spec, unverified_body, unverified_spec,
};

/// The width of the file name field and the location button: what is left of the export
/// dialog after the labels' column and the body's margins.
const FIELD_WIDTH: f32 = EXPORT_WIDTH - 140.0;

/// The index of the cancel button and of the primary button among a dialog's buttons.
const CANCEL: usize = 0;
const PRIMARY: usize = 1;

/// What a button of the export bar asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportBarAction {
    /// 「Finder에서 보기」: shows the saved file in the file manager.
    Reveal,
    /// 「열기」: opens the saved file in the system's PDF app.
    Open,
    /// 「다시 시도」: exports again with the same settings.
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
        let Some(ViewerDialog::Export(open)) = self.app.hosts.dialogs.current().cloned() else {
            return;
        };
        let (look, l10n) = (&self.app.look, &self.app.l10n);
        let variant = self
            .app
            .shown
            .as_ref()
            .and_then(|s| combination_name(l10n, s.variants(), s.variant()));
        let installed = self.app.font_report.export_warnings(l10n);
        let product = self.slides.dialog.as_ref();
        let mut locate = None;
        let outcome = self.app.hosts.dialogs.show(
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
                ViewerDialog::Product => match product {
                    Some(SlidesDialog::Link(link)) => link_spec(l10n, link),
                    Some(SlidesDialog::KeepInk) | None => keep_ink_spec(l10n),
                },
                ViewerDialog::Failure(_) => failure_spec(l10n),
                ViewerDialog::Fonts(id) => fonts_spec(
                    l10n,
                    Command::from_id(id).is_none_or(|c| c == Command::Core(CoreCommand::ExportPdf)),
                ),
                ViewerDialog::Download(form) => download_spec(l10n, form),
                ViewerDialog::Password(_) => password_spec(l10n),
                ViewerDialog::Unverified(_) => unverified_spec(l10n),
                ViewerDialog::Repair(_) => repair_spec(l10n, &UNLOCKING_TEXTS),
            },
            |dialog, ui| match dialog {
                ViewerDialog::Export(ExportDialog::Form(form)) => {
                    if export_dialog_body(
                        ui,
                        look,
                        l10n,
                        form,
                        (hidden, shown),
                        (variant.as_deref(), &installed),
                    ) {
                        locate = Some(form.clone());
                    }
                }
                ViewerDialog::Export(ExportDialog::Overwrite(form)) => {
                    export_question_body(ui, l10n, form);
                }
                ViewerDialog::Product => match product {
                    Some(SlidesDialog::Link(link)) => link_body_ui(ui, l10n, link),
                    Some(SlidesDialog::KeepInk) | None => keep_ink_body(ui, l10n),
                },
                ViewerDialog::Failure(problem) => failure_body(ui, l10n, problem),
                ViewerDialog::Fonts(_) => {}
                ViewerDialog::Download(_) => {}
                ViewerDialog::Password(form) => {
                    password_body(ui, look, l10n, &UNLOCKING_TEXTS, form)
                }
                ViewerDialog::Unverified(_) => unverified_body(ui, l10n),
                ViewerDialog::Repair(name) => repair_body(ui, l10n, &UNLOCKING_TEXTS, name),
            },
        );
        // The save dialog is the system's: asked for here, shown by the app after the frame.
        if let Some(form) = locate {
            let title = self.app.l10n.text(VIEWER_PDF_DIALOG);
            self.ask_location(ctx, title.as_str(), &form);
        }
        match (outcome, open) {
            (Some(DialogOutcome::Pressed(ViewerDialog::Export(dialog), index)), _) => {
                self.export_dialog_pressed(dialog, index, ctx);
            }
            (Some(DialogOutcome::Dismissed(ViewerDialog::Export(dialog))), _) => {
                if let ExportDialog::Overwrite(form) = dialog {
                    self.app
                        .hosts
                        .dialogs
                        .open(ViewerDialog::Export(ExportDialog::Form(form)));
                }
            }
            (None, ExportDialog::Form(_)) => {
                // Enter runs the export as the primary button does.
                if ctx.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some(ViewerDialog::Export(ExportDialog::Form(form))) =
                        self.app.hosts.dialogs.current().cloned()
                    && self.export_form_ready(&form)
                {
                    self.app.hosts.dialogs.close();
                    self.submit_export(form, ctx);
                }
            }
            (None, ExportDialog::Overwrite(_)) | (Some(_), _) => {}
        }
    }
}

impl App {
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

    /// Closes the bar the export showed once it ended.
    pub(crate) fn close_export_bar(&mut self) {
        if matches!(self.export.stage, Stage::Saved(_) | Stage::Failed(_)) {
            self.export.stage = Stage::Idle;
        }
    }
}

impl Viewer {
    /// Whether the form names a file, a folder and at least one slide.
    fn export_form_ready(&self, form: &Form) -> bool {
        let (hidden, shown) = self.export_counts();
        let pages = if form.hidden { shown + hidden } else { shown };
        form.file_name().is_some() && form.folder.is_some() && pages > 0
    }
}

impl Viewer {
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

    /// Does what a button of the export's bar asks.
    pub(crate) fn export_bar_pressed(&mut self, action: ExportBarAction, ctx: &Context) {
        match action {
            ExportBarAction::Reveal | ExportBarAction::Open => {
                let Stage::Saved(done) = &self.app.export.stage else {
                    return;
                };
                let (path, file) = (done.path.clone(), done.file.clone());
                match action {
                    ExportBarAction::Reveal => self.reveal_export(&path, &file),
                    _ => self.open_export(&path, &file),
                }
            }
            ExportBarAction::Retry => {
                if let Stage::Failed(failed) = std::mem::take(&mut self.app.export.stage) {
                    self.submit_export(failed.form, ctx);
                }
            }
        }
    }
}

/// The name of `folder` as the dialog and the bars say it: its last part.
pub(crate) fn folder_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || shown_name(&folder.display().to_string()),
        |n| shown_name(&n.to_string_lossy()),
    )
}

/// The body of the export dialog: the file name, the location and the hidden slides; whether
/// the location button was pressed.
fn export_dialog_body(
    ui: &mut Ui,
    look: &Look,
    l10n: &Localizer,
    form: &mut Form,
    (hidden, shown): (usize, usize),
    (variant, installed): (Option<&str>, &[ScreenText]),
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
            .dialog()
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
    // A variant viewed is the one exported (viewer.md 「PDF로 내보내기」).
    if let Some(variant) = variant {
        ui.add(
            Label::new(l10n.text_with(VIEWER_PDF_VARIANT, &Args::new().text("names", variant)))
                .tone(Tone::Secondary)
                .wrap(),
        );
    }
    // Slides laid out with a font installed on this computer are said, and still exported.
    for line in installed {
        ui.add(WarningLine::new(look, line.clone()));
    }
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
