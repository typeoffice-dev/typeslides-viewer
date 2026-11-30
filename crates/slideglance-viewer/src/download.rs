//! 「PDF로 내보내기」 where the browser saves the file (viewer.md 「휴대폰의 제약」, mockup
//! 「뷰어 태블릿 · PDF로 내보내기」, 「뷰어 휴대폰 · PDF로 내보내기」): the dialog asks for the
//! file name and whether the hidden slides go in, and has no location, since the browser's
//! downloads decide where the file goes, and no warning of installed fonts, which the web never
//! reads. 「내보내기」 makes the PDF of the build shown (the variant viewed) and hands it to the
//! app under the name typed ([`Viewer::take_pdf`], [`App::pdf_name`]).
//!
//! The viewer shows it whenever no app took the export's system part
//! ([`App::set_export_host`]): the web page.

use egui::Ui;
use typecore_l10n::{Args, Localizer};
use typecore_look::Look;
use typecore_look::widgets::{
    Checkbox, DialogButton, DialogKind, DialogSpec, Label, TextField, Tone,
};

use crate::keys::{
    VIEWER_PDF_CANCEL, VIEWER_PDF_DIALOG, VIEWER_PDF_FILE_NAME, VIEWER_PDF_HIDDEN, VIEWER_PDF_HINT,
    VIEWER_PDF_RUN, VIEWER_PDF_VARIANT,
};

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
    pub(crate) fn file_name(&self) -> Option<String> {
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
