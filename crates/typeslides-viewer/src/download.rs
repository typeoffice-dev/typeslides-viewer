//! The presentation's part of `download`.

use crate::export_form::{ExportFields, export_form, export_spec};
use crate::{Viewer, shown_in_show};
use egui::Context;
use typecore_app::download::DownloadForm;
use typecore_app::hosts::ViewerDialog;
use typecore_look::widgets::DialogOutcome;

impl Viewer {
    /// Opens the download dialog, its name the presentation's and its hidden slides as the
    /// settings say.
    pub(crate) fn begin_download(&mut self) {
        if self.slide_count() == 0 || self.app.hosts().dialogs.current().is_some() {
            return;
        }
        let name = self.pdf_name().unwrap_or_else(|| DOWNLOAD_NAME.to_string());
        self.app
            .hosts_mut()
            .dialogs
            .open(ViewerDialog::Download(DownloadForm {
                name,
                hidden: self.slides.settings.pdf_hidden,
            }));
    }

    /// The download dialog while it is open; 「내보내기」 makes the PDF.
    pub(crate) fn show_download_dialog(&mut self, ctx: &Context) {
        let Some(ViewerDialog::Download(_)) = self.app.hosts().dialogs.current() else {
            return;
        };
        let exported = self.exported();
        let (dialogs, look, l10n) = self.app.dialogs_with_look();
        let outcome = dialogs.show(
            ctx,
            look,
            // 「내보내기」 waits for a file name.
            |dialog| {
                let named = match dialog {
                    ViewerDialog::Download(form) => form.file_name().is_some(),
                    _ => false,
                };
                export_spec(l10n, named)
            },
            |dialog, ui| {
                if let ViewerDialog::Download(form) = dialog {
                    let fields = ExportFields {
                        name: &mut form.name,
                        place: None,
                        hidden: &mut form.hidden,
                    };
                    export_form(ui, look, l10n, fields, &exported);
                }
            },
        );
        if let Some(DialogOutcome::Pressed(ViewerDialog::Download(form), 1)) = outcome
            && let Some(name) = form.file_name()
        {
            self.slides.download_name = Some(name);
            self.slides.pdf = Some(self.export_pdf(form.hidden));
        }
    }
}

impl Viewer {
    /// How many slides the presentation hides and shows.
    pub(crate) fn slide_counts(&self) -> (usize, usize) {
        let Some(deck) = self.deck() else {
            return (0, 0);
        };
        let shown = (0..deck.slides.len())
            .filter(|i| shown_in_show(deck, *i))
            .count();
        (deck.slides.len() - shown, shown)
    }
}

/// The name the PDF is saved under when the presentation came from no named file or folder.
pub const DOWNLOAD_NAME: &str = "deck.pdf";
