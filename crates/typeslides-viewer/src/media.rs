//! The media host (viewer.md 「미디어」, decision D4): what plays the show's video and sound.
//! The desktop app plays them in the system's player and the web app in HTML media elements over
//! the canvas; the shared show (`typeslides_panels::show`) hands either one the commands of the
//! media clock with the media's file, which the viewer resolves here
//! ([`crate::Viewer`]'s show host), and where on the screen each video, online video and camera
//! feed stands.
//!
//! A media file of the deck is handed over as its bytes; a linked file only once it passes the
//! checks a file link passes (`typeslides_panels::show::link_target`) and is a sound or a video, which plays
//! without asking as PowerPoint plays linked media, so its path is followed one name at a time and
//! never off this computer's own disks (`typecore_doc::resolve_local`); an online sound or video by
//! its `http` or `https` address, parsed and written out again (`crate::web_address`), once a person
//! pressed it. A source that passes none of these is not played, and the status line says so.

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use typecore_l10n::{Args, Message};
use typeslides_model::deck::Deck;
pub use typeslides_panels::show::{
    Caption, HostCommand, MediaFile, MediaHost, MediaKind, MediaState, PlayerId,
};
use typeslides_playback::{CaptionTrack, MediaSource};

pub use crate::web_address::{WebAddress, WebAddressError};

use typecore_panels::link_target::file_name;

use crate::keys;

#[cfg(not(target_arch = "wasm32"))]
use typecore_doc::resolve_local;
#[cfg(not(target_arch = "wasm32"))]
use typecore_panels::link_target::{confirmed_of, lexical_of};

#[cfg(not(target_arch = "wasm32"))]
use crate::links::link_folder;
#[cfg(not(target_arch = "wasm32"))]
use typecore_apphost::recent::RecentKind;

/// Why a media source is not played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unplayable {
    /// A file of the deck the deck does not hold.
    Missing(String),
    /// A linked file that is not on this computer, not a sound or video, or not there; any
    /// linked file in a browser; or an online address that fails [`WebAddress::parse`].
    Linked(String),
}

/// The kinds a linked file plays as, by lowercase extension.
#[cfg(not(target_arch = "wasm32"))]
const PLAYABLE: &[&str] = &[
    "mp3", "m4a", "wav", "aac", "aiff", "mp4", "m4v", "mov", "avi", "wmv",
];

/// The kinds a linked caption track is read as, by lowercase extension.
#[cfg(not(target_arch = "wasm32"))]
const CAPTION_KINDS: &[&str] = &["vtt"];

/// The media file `source` names in `deck`, opened at `opened`.
pub(crate) fn media_file(
    deck: &Deck,
    source: &MediaSource,
    #[cfg(not(target_arch = "wasm32"))] opened: Option<(&Path, RecentKind)>,
) -> Result<MediaFile, Unplayable> {
    source_file(
        deck,
        source,
        #[cfg(not(target_arch = "wasm32"))]
        (PLAYABLE, opened),
    )
}

/// The file `source` names in `deck`: a deck file's bytes, an online address, or a linked file
/// whose kind is one of `kinds`, both as the link names it and as the file it resolves to (a
/// link to a sound whose target is another kind of file is not played).
fn source_file(
    deck: &Deck,
    source: &MediaSource,
    #[cfg(not(target_arch = "wasm32"))] (kinds, opened): (&[&str], Option<(&Path, RecentKind)>),
) -> Result<MediaFile, Unplayable> {
    match source {
        MediaSource::Embedded(path) => {
            let bytes = deck
                .assets
                .load(path)
                .map_err(|_| Unplayable::Missing(path.clone()))?;
            let name = path.rsplit('/').next().unwrap_or(path).to_owned();
            Ok(MediaFile::Bytes { name, bytes })
        }
        MediaSource::Linked(url) if source.online() => WebAddress::parse(url)
            .map(MediaFile::Web)
            .map_err(|_| Unplayable::Linked(url.clone())),
        #[cfg(not(target_arch = "wasm32"))]
        MediaSource::Linked(link) => {
            let refused = || Unplayable::Linked(link.clone());
            let folder = link_folder(opened);
            let path = lexical_of(link, folder.as_deref(), kinds).map_err(|_| refused())?;
            let path = resolve_local(&path).ok_or_else(refused)?;
            // The file the link resolves to, symbolic links followed, is of the kind too.
            let target = confirmed_of(&path, kinds).map_err(|_| refused())?;
            Ok(MediaFile::Path(target))
        }
        #[cfg(target_arch = "wasm32")]
        MediaSource::Linked(link) => Err(Unplayable::Linked(link.clone())),
    }
}

/// The caption tracks of `tracks` the host can load, in order.
pub(crate) fn captions(
    deck: &Deck,
    tracks: &[CaptionTrack],
    #[cfg(not(target_arch = "wasm32"))] opened: Option<(&Path, RecentKind)>,
) -> Vec<Caption> {
    tracks
        .iter()
        .filter_map(|t| {
            let file = source_file(
                deck,
                &t.source,
                #[cfg(not(target_arch = "wasm32"))]
                (CAPTION_KINDS, opened),
            )
            .ok()?;
            Some(Caption {
                label: t.label.clone(),
                lang: t.lang.clone(),
                file,
            })
        })
        .collect()
}

/// What the status line says of media that does not play.
pub(crate) fn unplayable_message(why: &Unplayable) -> Message {
    match why {
        Unplayable::Missing(path) => Message::new(
            keys::VIEWER_MEDIA_MISSING,
            Args::new().text("name", path.rsplit('/').next().unwrap_or(path)),
        ),
        Unplayable::Linked(link) => Message::new(
            keys::VIEWER_MEDIA_LINKED,
            Args::new().text("name", file_name(link)),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_online_video_is_handed_over_by_its_address_and_nothing_else_is() {
        let deck = Deck::default();
        let file = |link: &str| {
            media_file(
                &deck,
                &MediaSource::Linked(link.to_owned()),
                #[cfg(not(target_arch = "wasm32"))]
                None,
            )
        };
        let web = |url: &str| MediaFile::Web(WebAddress::parse(url).expect("a web address"));
        assert_eq!(
            file("https://www.youtube.com/embed/x"),
            Ok(web("https://www.youtube.com/embed/x"))
        );
        // The host is handed the address written out again, not the deck's spelling.
        assert_eq!(
            file("HTTP://Example.com/a.mp4"),
            Ok(web("http://example.com/a.mp4"))
        );
        // A script address or a file that is not a sound or a video is not played.
        assert!(file("javascript:alert(1)").is_err());
        assert!(file("file:///etc/passwd").is_err());
        // A web address that fails the check is reported as a linked file that does not play.
        for url in [
            "https://user:pw@a.com/x",
            "https:///nohost",
            "https://a.com/\\ x",
        ] {
            assert_eq!(file(url), Err(Unplayable::Linked(url.into())), "{url}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_plays_only_when_it_and_its_target_are_of_the_kind() {
        let dir =
            std::env::temp_dir().join(format!("typeslides-media-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("made");
        let dir = std::fs::canonicalize(&dir).expect("resolves");
        let write = |name: &str| {
            let path = dir.join(name);
            std::fs::write(&path, b"bytes").expect("written");
            path
        };
        let clip = write("clip.mp4");
        let payload = write("payload.txt");
        let cues = write("cues.vtt");
        // A link named as a video whose file is a text file.
        let disguised = dir.join("disguised.mp4");
        std::os::unix::fs::symlink(&payload, &disguised).expect("linked");
        let deck = Deck::default();
        let linked = |path: &Path| MediaSource::Linked(path.to_string_lossy().into_owned());
        assert_eq!(
            media_file(&deck, &linked(&clip), None),
            Ok(MediaFile::Path(clip.clone()))
        );
        assert!(
            media_file(&deck, &linked(&disguised), None).is_err(),
            "a link to a video whose target is a text file"
        );
        assert!(
            media_file(&deck, &linked(&cues), None).is_err(),
            "a caption track does not play"
        );
        let track = |path: &Path| CaptionTrack {
            label: "English".into(),
            lang: None,
            source: linked(path),
        };
        // A link on the way that names a share leads off this computer.
        let share = write(r"\\host\share\clip.mp4");
        let away = dir.join("away.mp4");
        std::os::unix::fs::symlink(share.file_name().expect("a name"), &away).expect("linked");
        assert!(media_file(&deck, &linked(&away), None).is_err());
        let read = captions(&deck, &[track(&cues), track(&clip)], None);
        assert_eq!(read.len(), 1, "only the WebVTT file is a caption track");
        assert_eq!(read[0].file, MediaFile::Path(cues));
        std::fs::remove_dir_all(&dir).expect("removed");
    }
}
