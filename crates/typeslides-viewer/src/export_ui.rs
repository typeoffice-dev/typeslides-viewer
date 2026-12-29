//! The presentation's part of `export_ui`.

use crate::Viewer;
use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_DIALOG, VIEWER_PDF_EXISTS, VIEWER_PDF_EXISTS__HINT,
    VIEWER_PDF_EXISTS_TITLE, VIEWER_PDF_FILE_NAME, VIEWER_PDF_HIDDEN, VIEWER_PDF_HINT,
    VIEWER_PDF_LOCATION, VIEWER_PDF_LOCATION_CHOOSE, VIEWER_PDF_LOCATION_VALUE, VIEWER_PDF_REPLACE,
    VIEWER_PDF_RUN, VIEWER_PDF_VARIANT,
};
use egui::{Context, Grid, Ui, Widget, vec2};
use typecore_app::export::Form;
use typecore_app::export::Stage;
use typecore_app::export_ui::ExportBarAction;
use typecore_app::export_ui::folder_name;
use typecore_app::hosts::ExportDialog;
use typecore_app::hosts::ViewerDialog;
use typecore_app::variants::combination_name;
use typecore_l10n::{Args, Localizer, ScreenText};
use typecore_look::Look;
use typecore_look::icons::Icon;
use typecore_look::tokens::dialog::{COLUMN_GAP, HINT_TEXT, LABEL_WIDTH, ROW_GAP};
use typecore_look::widgets::{
    Button, Checkbox, DialogButton, DialogKind, DialogOutcome, DialogSpec, Label, TextField, Tone,
    WarningLine, describe,
};

impl Viewer {
    /// Draws the export's dialog or question while one is open, and acts on what the user did.
    pub(crate) fn show_export_dialogs(&mut self, ctx: &Context) {
        let (hidden, shown) = self.export_counts();
        let Some(ViewerDialog::Export(open)) = self.app.hosts().dialogs.current().cloned() else {
            return;
        };
        let variant = self
            .app
            .shown()
            .and_then(|s| combination_name(self.app.l10n(), s.variants(), s.variant()));
        let installed = self
            .app
            .font_report()
            .export_warnings(self.app.l10n(), &crate::SLIDES_TEXTS);
        let (dialogs, look, l10n) = self.app.dialogs_with_look();
        let mut locate = None;
        let outcome = dialogs.show(
            ctx,
            look,
            |_| match &open {
                ExportDialog::Form(form) => {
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
                ExportDialog::Overwrite(_) => DialogSpec {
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
                _ => {}
            },
        );
        // The save dialog is the system's: asked for here, shown by the app after the frame.
        if let Some(form) = locate {
            let title = self.app.l10n().text(VIEWER_PDF_DIALOG);
            self.ask_location(ctx, title.as_str(), &form);
        }
        match (outcome, open) {
            (Some(DialogOutcome::Pressed(ViewerDialog::Export(dialog), index)), _) => {
                self.export_dialog_pressed(dialog, index, ctx);
            }
            (Some(DialogOutcome::Dismissed(ViewerDialog::Export(dialog))), _) => {
                if let ExportDialog::Overwrite(form) = dialog {
                    self.app
                        .hosts_mut()
                        .dialogs
                        .open(ViewerDialog::Export(ExportDialog::Form(form)));
                }
            }
            (None, ExportDialog::Form(_)) => {
                // Enter runs the export as the primary button does.
                if ctx.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some(ViewerDialog::Export(ExportDialog::Form(form))) =
                        self.app.hosts().dialogs.current().cloned()
                    && self.export_form_ready(&form)
                {
                    self.app.hosts_mut().dialogs.close();
                    self.submit_export(form, ctx);
                }
            }
            (None, ExportDialog::Overwrite(_)) | (Some(_), _) => {}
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
                .hosts_mut()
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
                let Stage::Saved(done) = &self.app.export().stage else {
                    return;
                };
                let (path, file) = (done.path.clone(), done.file.clone());
                match action {
                    ExportBarAction::Reveal => self.reveal_export(&path, &file),
                    _ => self.open_export(&path, &file),
                }
            }
            ExportBarAction::Retry => {
                if let Stage::Failed(failed) = std::mem::take(&mut self.app.export_mut().stage) {
                    self.submit_export(failed.form, ctx);
                }
            }
        }
    }
}

/// The body of the export dialog: the file name, the folder it is saved in and the hidden slides;
/// whether the folder was pressed, which asks for another in the system's window.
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
    Grid::new("typeslides-viewer-export-fields")
        .num_columns(2)
        .min_col_width(LABEL_WIDTH)
        .spacing(vec2(COLUMN_GAP, ROW_GAP))
        .show(ui, |ui| {
            ui.add(Label::new(l10n.text(VIEWER_PDF_FILE_NAME)));
            let width = ui.available_width();
            TextField::new(look, &mut form.name, l10n.text(VIEWER_PDF_FILE_NAME), width)
                .dialog()
                .ui(ui);
            ui.end_row();
            ui.add(Label::new(l10n.text(VIEWER_PDF_LOCATION)));
            choose = Button::secondary(look, place)
                .icon(Icon::Folder)
                .as_field(l10n.text(VIEWER_PDF_LOCATION), width)
                .ui(ui)
                .clicked();
            ui.end_row();
        });
    let check = Checkbox::new(
        look,
        &mut form.hidden,
        l10n.text_with(
            VIEWER_PDF_HIDDEN,
            &Args::new().number("count", hidden as f64),
        ),
    )
    .ui(ui);
    let taken = l10n.text_with(VIEWER_PDF_HINT, &Args::new().number("count", pages as f64));
    describe(&check, &taken);
    ui.add(hint(taken));
    // A variant viewed is the one exported (viewer.md 「PDF로 내보내기」).
    if let Some(variant) = variant {
        ui.add(hint(l10n.text_with(
            VIEWER_PDF_VARIANT,
            &Args::new().text("names", variant),
        )));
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
    ui.add(hint(l10n.text(VIEWER_PDF_EXISTS__HINT)));
}

/// A sentence that explains what the dialog asks.
fn hint(text: ScreenText) -> Label {
    Label::new(text)
        .tone(Tone::Secondary)
        .size(HINT_TEXT)
        .wrap()
}

/// The index of the cancel button and of the primary button among a dialog's buttons.
const CANCEL: usize = 0;
const PRIMARY: usize = 1;
