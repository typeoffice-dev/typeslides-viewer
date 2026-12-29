//! The presentation's part of `export_ui`.

use crate::Viewer;
use crate::export_form::{ExportFields, Exported, export_form, export_spec, hint};
use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_DIALOG, VIEWER_PDF_EXISTS, VIEWER_PDF_EXISTS__HINT,
    VIEWER_PDF_EXISTS_TITLE, VIEWER_PDF_LOCATION_CHOOSE, VIEWER_PDF_LOCATION_VALUE,
    VIEWER_PDF_REPLACE,
};
use egui::{Context, Key, Ui};
use typecore_app::export::Form;
use typecore_app::export::Stage;
use typecore_app::export_ui::ExportBarAction;
use typecore_app::export_ui::folder_name;
use typecore_app::hosts::ExportDialog;
use typecore_app::hosts::ViewerDialog;
use typecore_l10n::{Args, Localizer, ScreenText};
use typecore_look::widgets::{DialogButton, DialogKind, DialogOutcome, DialogSpec, Label};

impl Viewer {
    /// Draws the export's dialog or question while one is open, and acts on what the user did.
    pub(crate) fn show_export_dialogs(&mut self, ctx: &Context) {
        let Some(ViewerDialog::Export(open)) = self.app.hosts().dialogs.current().cloned() else {
            return;
        };
        let exported = self.exported();
        let (dialogs, look, l10n) = self.app.dialogs_with_look();
        let mut locate = None;
        let outcome = dialogs.show(
            ctx,
            look,
            |_| match &open {
                ExportDialog::Form(form) => export_spec(l10n, ready(form, &exported)),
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
                    let fields = ExportFields {
                        place: Some(place(l10n, form)),
                        name: &mut form.name,
                        hidden: &mut form.hidden,
                    };
                    if export_form(ui, look, l10n, fields, &exported) {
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
                if ctx.input(|i| i.key_pressed(Key::Enter))
                    && let Some(ViewerDialog::Export(ExportDialog::Form(form))) =
                        self.app.hosts().dialogs.current().cloned()
                    && ready(&form, &exported)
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

/// Whether `form` names a file, a folder and at least one slide of `exported`.
fn ready(form: &Form, exported: &Exported) -> bool {
    form.file_name().is_some() && form.folder.is_some() && exported.pages(form.hidden) > 0
}

/// What the folder's button says: the folder the file is saved in, or that one is to be chosen.
fn place(l10n: &Localizer, form: &Form) -> ScreenText {
    match &form.folder {
        Some(folder) => l10n.text_with(
            VIEWER_PDF_LOCATION_VALUE,
            &Args::new().text("folder", folder_name(folder)),
        ),
        None => l10n.text(VIEWER_PDF_LOCATION_CHOOSE),
    }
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

/// The index of the cancel button and of the primary button among a dialog's buttons.
const CANCEL: usize = 0;
const PRIMARY: usize = 1;
