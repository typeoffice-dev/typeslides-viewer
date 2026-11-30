//! 「PDF로 내보내기」 where the browser saves the file (viewer.md 「휴대폰의 제약」, mockup
//! 「뷰어 태블릿 · PDF로 내보내기」, 「뷰어 휴대폰 · PDF로 내보내기」): the dialog asks for the
//! file name and whether the hidden slides go in, and has no location, since the browser's
//! downloads decide where the file goes, and no warning of installed fonts, which the web never
//! reads. 「내보내기」 makes the PDF of the build shown (the variant viewed) and hands it to the
//! app under the name typed ([`Viewer::take_pdf`], [`App::pdf_name`]).
//!
//! The viewer shows it whenever no app took the export's system part
//! ([`App::set_export_host`]): the web page.

use egui::{Context, Ui};
use typecore_l10n::{Args, Localizer};
use typecore_look::Look;
use typecore_look::widgets::{
    Checkbox, DialogButton, DialogKind, DialogOutcome, DialogSpec, Label, TextField, Tone,
};

use crate::App;
use crate::hosts::ViewerDialog;
use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_DIALOG, VIEWER_PDF_FILE_NAME, VIEWER_PDF_HIDDEN, VIEWER_PDF_HINT,
    VIEWER_PDF_RUN, VIEWER_PDF_VARIANT,
};
use crate::variants::combination_name;
use crate::{Viewer, shown_in_show};

/// The name the PDF is saved under when the presentation came from no named file or folder.
pub const DOWNLOAD_NAME: &str = "deck.pdf";

/// The width of the file name field.
const FIELD_WIDTH: f32 = 300.0;

/// The download dialog's values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DownloadForm {
    /// The file name as typed.
    pub name: String,
    /// Whether the slides the presentation hides go in too.
    pub hidden: bool,
}

impl DownloadForm {
    /// The file name to save under: what was typed, with `.pdf` when it lacks it; `None` while
    /// nothing is typed.
    fn file_name(&self) -> Option<String> {
        let typed = self.name.trim();
        if typed.is_empty() {
            return None;
        }
        Some(match typed.to_ascii_lowercase().ends_with(".pdf") {
            true => typed.to_string(),
            false => format!("{typed}.pdf"),
        })
    }
}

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
            self.app.download_name = Some(name);
            self.slides.pdf = Some(self.export_pdf(form.hidden));
        }
    }
}

impl App {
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
