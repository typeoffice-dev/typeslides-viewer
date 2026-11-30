//! 「PDF로 내보내기」 where the browser saves the file (viewer.md 「휴대폰의 제약」, mockup
//! 「뷰어 태블릿 · PDF로 내보내기」, 「뷰어 휴대폰 · PDF로 내보내기」): the dialog asks for the
//! file name and whether the hidden slides go in, and has no location, since the browser's
//! downloads decide where the file goes, and no warning of installed fonts, which the web never
//! reads. 「내보내기」 makes the PDF of the build shown (the variant viewed) and hands it to the
//! app under the name typed ([`Viewer::take_pdf`], [`App::pdf_name`]).
//!
//! The viewer shows it whenever no app took the export's system part
//! ([`App::set_export_host`]): the web page.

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
