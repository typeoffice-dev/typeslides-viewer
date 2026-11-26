//! The names the apps show and write: a file or folder name as the screen shows it, and the
//! file name a presentation's export or download takes.

use std::ffi::OsStr;

use unicode_normalization::UnicodeNormalization;

use crate::identity::SLIDEGLANCE;

/// The extension a PDF file name ends in.
pub const PDF_EXTENSION: &str = ".pdf";

/// The extension a PPTX file name ends in.
pub const PPTX_EXTENSION: &str = ".pptx";

/// The most characters of a presentation's name a file name keeps.
const FILE_STEM_LIMIT: usize = 120;

/// `name` as the start of a file name: each character a file name cannot hold on a common file
/// system (a path separator, a reserved character, a control character) becomes `_`, the dots
/// and spaces around it are dropped, and it is cut to [`FILE_STEM_LIMIT`] characters; `deck` when
/// nothing is left. A name the person typed or a host gave can hold a path, and a download or a
/// save must not write elsewhere than the folder it was asked for.
#[must_use]
pub fn file_stem(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(FILE_STEM_LIMIT)
        .collect();
    let kept = replaced.trim_matches(|c: char| c == '.' || c.is_whitespace());
    match kept.is_empty() {
        true => SLIDEGLANCE.default_stem.to_string(),
        false => kept.to_string(),
    }
}

/// The name a PDF exported from the presentation named `presentation` takes: the
/// presentation's name ([`file_stem`]) and [`PDF_EXTENSION`], on the desktop and in the browser
/// alike.
#[must_use]
pub fn pdf_file_name(presentation: &str) -> String {
    format!("{}{PDF_EXTENSION}", file_stem(presentation))
}

/// The name the PPTX package of the presentation named `presentation` takes: the presentation's
/// name ([`file_stem`]) and [`PPTX_EXTENSION`].
#[must_use]
pub fn pptx_file_name(presentation: &str) -> String {
    format!("{}{PPTX_EXTENSION}", file_stem(presentation))
}

/// `name` as the screen shows it: composed (NFC). macOS hands file names over decomposed
/// (NFD), which would draw Hangul as separate jamo; the path itself is kept as given for
/// reading the files.
#[must_use]
pub fn shown_name(name: &str) -> String {
    name.nfc().collect()
}

/// A file or folder name as the screen shows it, through [`shown_name`], so a name reads,
/// compares and is found as typed.
#[must_use]
pub fn shown(name: &OsStr) -> String {
    shown_name(&name.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_keeps_a_name_and_drops_what_a_path_would_need() {
        assert_eq!(pdf_file_name("분기 보고"), "분기 보고.pdf");
        assert_eq!(pptx_file_name("Q3 report"), "Q3 report.pptx");
        for (name, stem) in [
            ("a/b", "a_b"),
            ("..\\..\\x", "_.._x"),
            ("../..", "_"),
            ("  .hidden. ", "hidden"),
            ("a:b*c?d\"e<f>g|h", "a_b_c_d_e_f_g_h"),
            ("tab\there", "tab_here"),
            ("", "deck"),
            ("...", "deck"),
        ] {
            assert_eq!(file_stem(name), stem, "{name:?}");
        }
        assert_eq!(
            file_stem(&"가".repeat(500)).chars().count(),
            FILE_STEM_LIMIT
        );
    }
}
