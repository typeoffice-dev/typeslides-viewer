//! The names the apps show and write: a file or folder name as the screen shows it, and the
//! start of the file name a document's export or download takes.

use std::ffi::OsStr;

use unicode_normalization::UnicodeNormalization;

use crate::identity::AppIdentity;

/// The extension a PDF file name ends in.
pub const PDF_EXTENSION: &str = ".pdf";

/// The most characters of a document's name a file name keeps.
const FILE_STEM_LIMIT: usize = 120;

/// `name` as the start of a file name: each character a file name cannot hold on a common file
/// system (a path separator, a reserved character, a control character) becomes `_`, the dots
/// and spaces around it are dropped, and it is cut to [`FILE_STEM_LIMIT`] characters; the
/// default stem of `identity`'s app when nothing is left. A name the person typed or a host gave can hold a path, and a download or a
/// save must not write elsewhere than the folder it was asked for.
#[must_use]
pub fn file_stem(identity: &AppIdentity, name: &str) -> String {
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
        true => identity.default_stem.to_string(),
        false => kept.to_string(),
    }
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
    use crate::test_app::TEST_APP;

    #[test]
    fn a_file_name_keeps_a_name_and_drops_what_a_path_would_need() {
        for (name, stem) in [
            ("a/b", "a_b"),
            ("..\\..\\x", "_.._x"),
            ("../..", "_"),
            ("  .hidden. ", "hidden"),
            ("a:b*c?d\"e<f>g|h", "a_b_c_d_e_f_g_h"),
            ("tab\there", "tab_here"),
            ("", "document"),
            ("...", "document"),
        ] {
            assert_eq!(file_stem(&TEST_APP, name), stem, "{name:?}");
        }
        assert_eq!(
            file_stem(&TEST_APP, &"가".repeat(500)).chars().count(),
            FILE_STEM_LIMIT
        );
    }
}
