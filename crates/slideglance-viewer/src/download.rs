//! The presentation's part of `download`.

use crate::keys::VIEWER_PDF_CANCEL;
use crate::keys::VIEWER_PDF_DIALOG;
use crate::keys::VIEWER_PDF_FILE_NAME;
use crate::keys::VIEWER_PDF_HIDDEN;
use crate::keys::VIEWER_PDF_HINT;
use crate::keys::VIEWER_PDF_RUN;
use crate::keys::VIEWER_PDF_VARIANT;
use crate::{Viewer, shown_in_show};
use egui::Context;
use egui::Ui;
use typecore_app::download::DownloadForm;
use typecore_app::hosts::ViewerDialog;
use typecore_app::variants::combination_name;
use typecore_l10n::Args;
use typecore_l10n::Localizer;
use typecore_look::Look;
use typecore_look::widgets::Checkbox;
use typecore_look::widgets::DialogButton;
use typecore_look::widgets::DialogKind;
use typecore_look::widgets::DialogOutcome;
use typecore_look::widgets::DialogSpec;
use typecore_look::widgets::Label;
use typecore_look::widgets::TextField;
use typecore_look::widgets::Tone;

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
        let counts = self.slide_counts();
        let variant = self
            .app
            .shown()
            .and_then(|s| combination_name(self.app.l10n(), s.variants(), s.variant()));
        let (dialogs, look, l10n) = self.app.dialogs_with_look();
        let outcome = dialogs.show(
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

/// The name the PDF is saved under when the presentation came from no named file or folder.
pub const DOWNLOAD_NAME: &str = "deck.pdf";

/// The width of the file name field.
const FIELD_WIDTH: f32 = 300.0;

/// The download dialog's title, width and buttons; 「내보내기」 waits for a file name.
pub(crate) fn download_spec(l10n: &Localizer, form: &DownloadForm) -> DialogSpec {
    DialogSpec {
        title: l10n.text(VIEWER_PDF_DIALOG),
        kind: DialogKind::Export,
        buttons: vec![
            DialogButton::secondary(l10n.text(VIEWER_PDF_CANCEL)),
            DialogButton {
                enabled: form.file_name().is_some(),
                ..DialogButton::primary(l10n.text(VIEWER_PDF_RUN))
            },
        ],
    }
}

/// The download dialog's body: the file name, the hidden slides with how many pages go out,
/// and the variant viewed; `counts` are the slides the presentation hides and shows.
pub(crate) fn download_body(
    ui: &mut Ui,
    look: &Look,
    l10n: &Localizer,
    form: &mut DownloadForm,
    (hidden, shown): (usize, usize),
    variant: Option<&str>,
) {
    let pages = if form.hidden { shown + hidden } else { shown };
    ui.add(Label::new(l10n.text(VIEWER_PDF_FILE_NAME)).tone(Tone::Secondary));
    ui.add(
        TextField::new(
            look,
            &mut form.name,
            l10n.text(VIEWER_PDF_FILE_NAME),
            FIELD_WIDTH,
        )
        .dialog(),
    );
    ui.add(
        Checkbox::new(
            look,
            &mut form.hidden,
            l10n.text_with(
                VIEWER_PDF_HIDDEN,
                &Args::new().number("count", hidden as f64),
            ),
        )
        .description(l10n.text_with(VIEWER_PDF_HINT, &Args::new().number("count", pages as f64))),
    );
    if let Some(variant) = variant {
        ui.add(
            Label::new(l10n.text_with(VIEWER_PDF_VARIANT, &Args::new().text("names", variant)))
                .tone(Tone::Secondary)
                .wrap(),
        );
    }
}
