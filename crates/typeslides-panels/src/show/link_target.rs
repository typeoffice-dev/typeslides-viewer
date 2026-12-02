//! The file links a presentation's show treats as its own: a linked presentation it plays as a
//! show of its own, the slide a link to another presentation names, and the kinds PowerPoint opens
//! from a show without asking. The checks every file link passes are
//! [`typecore_panels::link_target`].

use std::path::Path;

/// The kinds of file a link plays as a show of its own, by lowercase extension: the presentation
/// package PowerPoint 16.114 opened as a slide show of its own when a file link to it was pressed
/// in a show (`testing/powerpoint-probes/linked-show`).
pub const PLAYED: [&str; 2] = ["pptx", "ppsx"];

/// Whether `path` is of a kind a link plays as a show of its own ([`PLAYED`]).
pub fn plays(path: &Path) -> bool {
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
pub fn slide_named(link: &str) -> Option<(&str, Option<u32>)> {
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

/// The kinds a link opens in another program without asking, by lowercase extension: those
/// PowerPoint 16.114 opens without its security prompt (`bmp`, `wri`, `txt`, `htm`, `html`,
/// `gif`, `jpg`, `jpeg`) that are also in [`typecore_panels::link_target::OPENED`] and that
/// only show what they hold in the program the system opens them with. A linked presentation is
/// no such kind: the viewer plays it itself (`the app's linked show`).
#[cfg(not(target_arch = "wasm32"))]
pub const UNASKED: [&str; 5] = ["txt", "bmp", "gif", "jpg", "jpeg"];

/// Whether `path` is of a kind a link opens without asking ([`UNASKED`]).
#[cfg(not(target_arch = "wasm32"))]
pub fn unasked(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| UNASKED.contains(&e.as_str()))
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
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod desktop_tests {
    use super::*;

    #[test]
    fn only_the_kinds_powerpoint_also_opens_unasked_skip_the_question() {
        for name in ["a.txt", "a.BMP", "a.gif", "a.jpg", "a.JPEG"] {
            assert!(unasked(Path::new(name)), "{name}");
        }
        // A linked presentation is played by the viewer itself, not handed to another program.
        for name in [
            "a.pptx", "a.pdf", "a.png", "a.rtf", "a.html", "a.htm", "a.wri", "a.docx", "a",
        ] {
            assert!(!unasked(Path::new(name)), "{name}");
        }
        for name in ["a.pptx", "a.PPTX", "a.ppsx"] {
            assert!(plays(Path::new(name)), "{name}");
        }
        for name in ["a.pptm", "a.ppsm", "a.potx", "a.ppt", "a.pps", "a.pdf", "a"] {
            assert!(!plays(Path::new(name)), "{name}");
        }
    }
}
