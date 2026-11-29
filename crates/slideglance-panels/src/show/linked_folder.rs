//! Which presentation of a folder a link plays in a show when the presentation shown was given
//! as a folder of files rather than opened from a path on the disk (viewer.md 「연결된
//! 프레젠테이션」): a browser page's folder, or a folder of files an app holds in memory. Such an
//! app holds only the files it was given, so a link plays a presentation only when it names a
//! `pptx` or `ppsx` among the files of the folder shown, by a path inside that folder
//! ([`typecore_panels::link_target::in_folder`]), read beside the linked presentation that holds the link.
//! The app reads that file's bytes from the presentation's own files and builds it with the
//! session's reader (`slideglance_session::LinkedFolder`) between its frames
//! ([`typecore_panels::stepping`]).
//!
//! Bound: nothing is kept; each call reads the link.

use std::path::Path;

use typecore_panels::link_target::in_folder;

use super::LinkRequest;
use super::link_target::{plays, slide_named};

/// The folder below the folder shown that a path below it stands in.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The file below the folder shown and the slide (from 1) `request` names, a link read beside
/// the presentation at `base` (a path below the folder, empty for the presentation shown), when it
/// names a presentation the show plays.
#[must_use]
pub fn named_in_folder(request: &LinkRequest, base: &str) -> Option<(String, Option<u32>)> {
    let (link, slide) = match request {
        LinkRequest::File { file } => (file.as_str(), None),
        LinkRequest::Presentation { file, slide } => (file.as_str(), *slide),
        _ => return None,
    };
    let (file, slide) = match slide_named(link) {
        Some((file, named)) => (file, named.or(slide)),
        None => (link, slide),
    };
    let joined = match folder_of(base) {
        "" => file.to_owned(),
        folder => format!("{folder}/{file}"),
    };
    let path = in_folder(&joined)?;
    plays(Path::new(&path)).then_some((path, slide))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link of the folder shown names a presentation of the folder by a path inside it, read
    /// beside the linked presentation that holds it; a slide after `#` or by `slideindex` is kept.
    #[test]
    fn a_link_names_a_presentation_of_the_folder_by_a_path_inside_it() {
        let file = |f: &str| LinkRequest::File { file: f.to_owned() };
        assert_eq!(
            named_in_folder(&file("talks/other.pptx"), ""),
            Some(("talks/other.pptx".to_owned(), None))
        );
        assert_eq!(
            named_in_folder(&file("third.pptx#-1,2,"), "talks/other.pptx"),
            Some(("talks/third.pptx".to_owned(), Some(2)))
        );
        assert_eq!(
            named_in_folder(&file("../outside.pptx"), ""),
            None,
            "outside the folder"
        );
        assert_eq!(named_in_folder(&file("/abs/other.pptx"), ""), None);
        assert_eq!(
            named_in_folder(&file("notes.txt"), ""),
            None,
            "no presentation"
        );
        assert_eq!(
            named_in_folder(
                &LinkRequest::Presentation {
                    file: "other.ppsx".to_owned(),
                    slide: Some(3)
                },
                ""
            ),
            Some(("other.ppsx".to_owned(), Some(3)))
        );
    }
}
