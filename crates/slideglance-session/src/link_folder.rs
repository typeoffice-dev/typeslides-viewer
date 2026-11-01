//! The folder a deck's linked pictures are read from.

use std::path::{Path, PathBuf};

/// The folder holding the PPTX file `file`, as an absolute path: a bare file name is anchored at
/// the current directory now, and a path with no folder (a root, an empty path) names none, so
/// its links are refused rather than read from wherever the process happens to stand.
pub(crate) fn of_package(file: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(file).ok()?;
    absolute.parent().map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_no_folder_names_none() {
        assert_eq!(of_package(Path::new("/")), None);
        assert_eq!(of_package(Path::new("")), None);
    }

    #[test]
    fn a_folder_is_absolute() {
        assert_eq!(
            of_package(Path::new("/decks/a.pptx")),
            Some(PathBuf::from("/decks"))
        );
        let bare = of_package(Path::new("a.pptx")).expect("a folder");
        assert!(bare.is_absolute(), "{bare:?}");
        assert_eq!(bare, std::env::current_dir().unwrap());
    }
}
