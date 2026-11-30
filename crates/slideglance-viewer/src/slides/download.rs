//! The presentation's part of `download`.

use crate::download::DOWNLOAD_NAME;
use crate::download::DownloadForm;
use crate::download::download_body;
use crate::download::download_spec;
use crate::hosts::ViewerDialog;
use crate::variants::combination_name;
use crate::{Viewer, shown_in_show};
use egui::Context;
use typecore_look::widgets::DialogOutcome;

impl Viewer {
    /// Opens the download dialog, its name the presentation's and its hidden slides as the
    /// settings say.
    pub(crate) fn begin_download(&mut self) {
        if self.slide_count() == 0 || self.app.hosts.dialogs.current().is_some() {
            return;
        }
        let name = self.pdf_name().unwrap_or_else(|| DOWNLOAD_NAME.to_string());
        self.app
            .hosts
            .dialogs
            .open(ViewerDialog::Download(DownloadForm {
                name,
                hidden: self.slides.settings.pdf_hidden,
            }));
    }

    /// The download dialog while it is open; 「내보내기」 makes the PDF.
    pub(crate) fn show_download_dialog(&mut self, ctx: &Context) {
        let Some(ViewerDialog::Download(_)) = self.app.hosts.dialogs.current() else {
            return;
        };
        let counts = self.slide_counts();
        let variant = self
            .app
            .shown
            .as_ref()
            .and_then(|s| combination_name(&self.app.l10n, s.variants(), s.variant()));
        let (look, l10n) = (&self.app.look, &self.app.l10n);
        let outcome = self.app.hosts.dialogs.show(
            ctx,
            look,
            |dialog| match dialog {
                ViewerDialog::Download(form) => download_spec(l10n, form),
                _ => download_spec(l10n, &DownloadForm::default()),
            },
            |dialog, ui| {
                if let ViewerDialog::Download(form) = dialog {
                    download_body(ui, look, l10n, form, counts, variant.as_deref());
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
