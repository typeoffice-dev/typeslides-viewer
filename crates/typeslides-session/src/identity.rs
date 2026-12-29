//! The product's identity, which the viewer and the editor share: the app data folder they keep
//! one recent list and their settings in, the folder a presentation keeps its lock and history
//! in, the stem of an exported file when the presentation has no name, the files they open, the
//! kinds of entry their recent list records, and the names an export takes. Each app builds its
//! own identity from [`TYPESLIDES`] with its name and bundle identifier.

use typecore_apphost::identity::{AppIdentity, EarlierIdentity};
use typecore_apphost::names::{PDF_EXTENSION, file_stem};
use typecore_apphost::recent::RecentKind;
use typeslides_doc::DECK_FOLDER;

/// The folder inside a presentation folder that holds the write lock, the watch socket and the
/// history, as a literal, for the paths written under it (`concat!(document_dir!(), "/lock")`).
#[macro_export]
macro_rules! document_dir {
    () => {
        ".typeslides"
    };
}

/// A recent entry that is a presentation folder.
pub const FOLDER: RecentKind = RecentKind {
    name: "folder",
    folder: true,
};

/// A recent entry that is a PPTX file.
pub const PPTX: RecentKind = RecentKind {
    name: "pptx",
    folder: false,
};

/// The extensions of the presentation files the apps open: a presentation, a slide show and a
/// template, each as a ZIP package with or without macros (the macros are never run), and each
/// as a binary file (`ppt`, `pps`, `pot`), which is read into the package PowerPoint would save
/// it as.
pub const PPTX_EXTENSIONS: [&str; 9] = [
    "pptx", "pptm", "ppsx", "ppsm", "potx", "potm", "ppt", "pps", "pot",
];

/// Whether `extension` is one of a presentation file ([`PPTX_EXTENSIONS`]), in either case.
#[must_use]
pub fn is_pptx_extension(extension: &str) -> bool {
    PPTX_EXTENSIONS
        .iter()
        .any(|e| extension.eq_ignore_ascii_case(e))
}

/// The file types a browser's file picker offers for a presentation file: [`PPTX_EXTENSIONS`],
/// and the media type of each, since iOS greys out a file that matches neither.
pub const PPTX_TYPES: &str = ".pptx,.pptm,.ppsx,.ppsm,.potx,.potm,.ppt,.pps,.pot,\
    application/vnd.ms-powerpoint,\
    application/vnd.openxmlformats-officedocument.presentationml.presentation,\
    application/vnd.ms-powerpoint.presentation.macroEnabled.12,\
    application/vnd.openxmlformats-officedocument.presentationml.slideshow,\
    application/vnd.ms-powerpoint.slideshow.macroEnabled.12,\
    application/vnd.openxmlformats-officedocument.presentationml.template,\
    application/vnd.ms-powerpoint.template.macroEnabled.12";

/// The extension a PPTX file name ends in.
pub const PPTX_EXTENSION: &str = ".pptx";

/// Where the product kept its data under its earlier name, TypeSlides: read while the product
/// keeps none of its own (the app data documents, the fetched fonts, the browser's documents).
pub const SLIDEGLANCE: EarlierIdentity = EarlierIdentity {
    data_folder: "SlideGlance",
    document_dir: DECK_FOLDER.earlier[0],
};

/// The identity the viewer and the editor share; each app takes it with its own name and
/// bundle identifier (`AppIdentity { name, bundle_id, ..TYPESLIDES }`).
pub const TYPESLIDES: AppIdentity = AppIdentity {
    name: "TypeSlides",
    bundle_id: "dev.typeoffice.typeslides",
    data_folder: "TypeSlides",
    document_dir: document_dir!(),
    default_stem: "deck",
    open_extensions: &PPTX_EXTENSIONS,
    recent_kinds: &[FOLDER, PPTX],
    earlier: &[SLIDEGLANCE],
    log_stem: "typeslides",
    window_document: "typeslides-window.json",
};

/// The name a PDF exported from the presentation named `presentation` takes: the
/// presentation's name ([`file_stem`]) and [`PDF_EXTENSION`], on the desktop and in the browser
/// alike.
#[must_use]
pub fn pdf_file_name(presentation: &str) -> String {
    format!("{}{PDF_EXTENSION}", file_stem(&TYPESLIDES, presentation))
}

/// The name the PPTX package of the presentation named `presentation` takes: the presentation's
/// name ([`file_stem`]) and [`PPTX_EXTENSION`].
#[must_use]
pub fn pptx_file_name(presentation: &str) -> String {
    format!("{}{PPTX_EXTENSION}", file_stem(&TYPESLIDES, presentation))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_keeps_a_name_and_drops_what_a_path_would_need() {
        assert_eq!(pdf_file_name("분기 보고"), "분기 보고.pdf");
        assert_eq!(pptx_file_name("Q3 report"), "Q3 report.pptx");
        assert_eq!(pdf_file_name("a/b"), "a_b.pdf");
        assert_eq!(pdf_file_name(""), "deck.pdf");
        assert_eq!(pptx_file_name("..."), "deck.pptx");
    }

    #[test]
    fn a_browser_is_offered_the_extensions_the_apps_open() {
        let offered: Vec<&str> = PPTX_TYPES
            .split(',')
            .filter_map(|kind| kind.strip_prefix('.'))
            .collect();
        assert_eq!(offered, PPTX_EXTENSIONS);
    }

    #[test]
    fn a_presentation_file_is_known_by_its_extension_in_either_case() {
        assert!(["pptx", "PPTM", "Pot"].into_iter().all(is_pptx_extension));
        assert!(!["docx", "", "pptx2"].into_iter().any(is_pptx_extension));
    }
}
