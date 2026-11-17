//! Which links play a presentation as a show of its own (viewer.md 「연결된 프레젠테이션」): the
//! kinds of file played ([`PLAYED`]), the slide a link names after `#` ([`slide_named`]) and, in a
//! browser, the file of the presentation folder a link names ([`in_folder`]).

use std::path::Path;

#[cfg(any(target_arch = "wasm32", test))]
use crate::links::percent_decoded;

/// The kinds of file a link plays as a show of its own, by lowercase extension: the presentation
/// package PowerPoint 16.114 opened as a slide show of its own when a file link to it was pressed
/// in a show (`testing/powerpoint-probes/linked-show`).
pub(crate) const PLAYED: [&str; 2] = ["pptx", "ppsx"];

/// Whether `path` is of a kind a link plays as a show of its own ([`PLAYED`]).
pub(crate) fn plays(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| PLAYED.contains(&e.as_str()))
}

/// The presentation and the slide `link` names when it names a presentation the show plays
/// followed by `#` and a slide: `other.pptx#-1,3,` is the third slide of `other.pptx`, as
/// PowerPoint 16.114 played it. The fragment holds a slide's identifier, its number from 1 and its
/// title, separated by commas, as PowerPoint writes a link to a slide of another presentation; a
/// number that does not read as one names no slide. `None` when the text before `#` names no
/// presentation the show plays.
pub(crate) fn slide_named(link: &str) -> Option<(&str, Option<u32>)> {
    let (file, fragment) = link.split_once('#')?;
    if !plays(Path::new(file.trim_end())) {
        return None;
    }
    let slide = fragment
        .split(',')
        .nth(1)
        .and_then(|n| n.trim().parse::<u32>().ok())
        .filter(|n| *n > 0);
    Some((file, slide))
}

/// The path below the presentation folder a link names, as the folder's files are keyed: `%XX`
/// escapes decoded, `.` dropped and `..` taken back. `None` for a link that names no file of the
/// folder: a scheme, an absolute or a drive path, a network path, or a path that climbs out of
/// the folder. A browser holds only the files of the folder the person picked, so a link reaches
/// no other.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn in_folder(link: &str) -> Option<String> {
    let decoded = percent_decoded(link.trim());
    if decoded.starts_with(['/', '\\']) || decoded.contains(':') || decoded.contains('\0') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in decoded.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A presentation named with a slide after `#` is that presentation, at the slide the
    /// fragment's second field numbers.
    #[test]
    fn a_fragment_names_the_slide_of_a_presentation() {
        assert_eq!(
            slide_named("other.pptx#-1,3,"),
            Some(("other.pptx", Some(3)))
        );
        assert_eq!(
            slide_named("sub/Other.PPTX#256,2,Results"),
            Some(("sub/Other.PPTX", Some(2)))
        );
        assert_eq!(slide_named("other.pptx#"), Some(("other.pptx", None)));
        assert_eq!(slide_named("other.pptx#a,b,c"), Some(("other.pptx", None)));
        assert_eq!(slide_named("other.pptx#-1,0,"), Some(("other.pptx", None)));
        assert_eq!(slide_named("other.pptx"), None);
        assert_eq!(slide_named("report.pdf#page=2"), None);
        assert_eq!(slide_named("macro.pptm#-1,2,"), None);
    }

    /// A link names a file of the picked folder only by a path inside it.
    #[test]
    fn a_link_names_a_file_of_the_folder_only_inside_it() {
        assert_eq!(in_folder("other.pptx").as_deref(), Some("other.pptx"));
        assert_eq!(
            in_folder("./decks/../talks/My%20Deck.pptx").as_deref(),
            Some("talks/My Deck.pptx")
        );
        assert_eq!(
            in_folder("sub\\other.pptx").as_deref(),
            Some("sub/other.pptx")
        );
        for link in [
            "../other.pptx",
            "/Users/a/other.pptx",
            "C:\\decks\\other.pptx",
            "file:///a/other.pptx",
            "https://a.com/other.pptx",
            "//server/other.pptx",
            "",
            ".",
        ] {
            assert_eq!(in_folder(link), None, "{link}");
        }
    }
}
