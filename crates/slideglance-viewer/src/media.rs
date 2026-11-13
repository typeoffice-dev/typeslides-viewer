//! The media host (viewer.md 「미디어」, decision D4): what plays the show's video and sound.
//! The desktop app plays them in the system's player and the web app in HTML media elements over
//! the canvas; the viewer hands either one the commands of the media clock with the media's
//! file, and where on the screen each video, online video and camera feed stands.
//!
//! A media file of the deck is handed over as its bytes; a linked file only once it passes the
//! checks a file link passes (`crate::link_target`) and is a sound or a video, which plays
//! without asking as PowerPoint plays linked media; an online video by its `http` or `https`
//! address, parsed and written out again (`crate::web_address`). A source that passes none of these is not played, and the status line says so.

use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Context, Id, Pos2, Rect, ViewportCommand};
use slideglance_canvas::SlideTransform;
use slideglance_draw::Rect as SlideRect;
use slideglance_l10n::{Args, Message};
use slideglance_look::tokens::show;
use slideglance_model::deck::Deck;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_playback::Cues;
use slideglance_playback::{CaptionTrack, MediaSource, PlayerCommand, SlideTimeline};
pub use slideglance_playback::{MediaKind, MediaState, PlayerId};

pub use crate::web_address::{WebAddress, WebAddressError};

use crate::Viewer;
use crate::commands::Command;
#[cfg(not(target_arch = "wasm32"))]
use crate::components::CaptionLine;
use crate::components::{MediaBar, MediaBarNames, MediaBarPress};
use crate::keys;
use crate::links::file_name;
use slideglance_panels::Shown;

#[cfg(not(target_arch = "wasm32"))]
use crate::link_target::{confirmed_of, lexical_of};
#[cfg(not(target_arch = "wasm32"))]
use crate::recent::RecentKind;

/// A media file as the host receives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaFile {
    /// A file of the deck: its name (the last part of its deck path) and its bytes.
    Bytes { name: String, bytes: Arc<[u8]> },
    /// A linked file on this computer, checked.
    #[cfg(not(target_arch = "wasm32"))]
    Path(PathBuf),
    /// An address on the web (`http`, `https`): an online video, checked and written out again.
    Web(WebAddress),
}

/// A caption track as the host receives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caption {
    pub label: String,
    pub lang: Option<String>,
    pub file: MediaFile,
}

/// What the media host is asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum HostCommand {
    /// Play `file` from `from` ms at `gain` (0 to 1).
    Start {
        id: PlayerId,
        file: MediaFile,
        kind: MediaKind,
        from: f64,
        gain: f64,
        looped: bool,
        full_screen: bool,
        captions: Vec<Caption>,
    },
    Pause {
        id: PlayerId,
        at: f64,
    },
    Resume {
        id: PlayerId,
        from: f64,
    },
    Seek {
        id: PlayerId,
        to: f64,
    },
    Gain {
        id: PlayerId,
        gain: f64,
    },
    Stop {
        id: PlayerId,
    },
    /// Where the video `id` stands in the window's content, in points; `None` while it is not
    /// drawn (another slide, a transition, a blank screen). `origin` is where the window's
    /// content stands on the screen, when the system says.
    Place {
        id: PlayerId,
        rect: Option<Rect>,
        origin: Option<Pos2>,
    },
    /// Show the presenter's camera at `rect` for the cameo shape `spid` of slide `slide`;
    /// `None` takes the feed away.
    Camera {
        slide: usize,
        spid: String,
        rect: Option<Rect>,
        origin: Option<Pos2>,
    },
}

/// What plays the show's media. The desktop app and the web app implement it.
pub trait MediaHost: Send + Sync {
    /// Carries out `command`.
    fn command(&self, command: HostCommand);

    /// The players that reached the end of their file since the last call.
    fn ended(&self) -> Vec<PlayerId>;

    /// The players whose document the person closed in the system's player since the last call:
    /// the show stops that media as if its stop was pressed, which sends `onStopAudio` and ends a
    /// media that repeats too, and the window takes the keyboard back.
    fn closed(&self) -> Vec<PlayerId> {
        Vec::new()
    }

    /// The lengths of the files the players opened since the last call, in ms: what no play
    /// command of the deck states (a video's), which the media clock trims and fades by.
    fn lengths(&self) -> Vec<(PlayerId, f64)> {
        Vec::new()
    }

    /// Whether the window should take the keyboard back from the player since the last call:
    /// a system player that came to the front for a sound, or for a video that ended or stopped.
    fn wants_focus(&self) -> bool {
        false
    }
}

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
            let path = lexical_of(link, opened, kinds).map_err(|_| refused())?;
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

/// Where the shape `spid` of a slide drawn through `transform` stands on the screen, from the
/// box it rests in (`timeline`'s targets).
pub(crate) fn shape_rect(
    timeline: &SlideTimeline,
    transform: &SlideTransform,
    spid: &str,
) -> Option<Rect> {
    let rest = timeline.targets().get(spid)?.rest;
    if rest.w <= 0.0 || rest.h <= 0.0 {
        return None;
    }
    let r = SlideRect::new(
        rest.cx - rest.w / 2.0,
        rest.cy - rest.h / 2.0,
        rest.w,
        rest.h,
    );
    Some(transform.rect_to_screen(r))
}

/// The time a media bar shows: the point played less the trim, `m:ss.cc`.
pub(crate) fn media_time(at: f64, start: f64) -> String {
    let cs = ((at - start).max(0.0) / 10.0).round() as u64;
    format!("{}:{:02}.{:02}", cs / 6000, (cs / 100) % 60, cs % 100)
}

impl Viewer {
    /// Sets what plays the show's video and sound.
    pub fn set_media_host(&mut self, host: Arc<dyn MediaHost>) {
        self.media_host = Some(host);
    }

    /// Hands the media host what the show's media clock answered since the last frame, tells
    /// the clock what the host finished, places each video and camera feed where its shape
    /// stands, and draws the media controls and, where the host draws no captions, the captions.
    pub(crate) fn show_media_frame(&mut self, ctx: &Context, drawn: bool) {
        let Some(built) = self.shown.as_ref().and_then(Shown::built) else {
            return;
        };
        let deck = Arc::clone(&built.deck);
        #[cfg(not(target_arch = "wasm32"))]
        let opened = self.opened().map(|(p, k)| (p.to_path_buf(), k));
        let host = self.media_host.clone();
        let Some(show) = &mut self.show else {
            return;
        };
        if let Some(host) = &host {
            let ended = host.ended();
            if !ended.is_empty() {
                show.playback.media_ended(&deck, &ended);
            }
            for id in host.closed() {
                show.playback.media_stop(&deck, &id);
            }
            let lengths = host.lengths();
            if !lengths.is_empty() {
                show.playback.media_lengths(&lengths);
            }
            if host.wants_focus() {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
        let mut unplayable = None;
        for command in show.playback.media_commands() {
            let Some(host) = &host else {
                continue;
            };
            let command = match command {
                PlayerCommand::Start {
                    id,
                    source,
                    kind,
                    from,
                    gain,
                    looped,
                    full_screen,
                    captions: tracks,
                } => {
                    #[cfg(not(target_arch = "wasm32"))]
                    let at = opened.as_ref().map(|(p, k)| (p.as_path(), *k));
                    match media_file(
                        &deck,
                        &source,
                        #[cfg(not(target_arch = "wasm32"))]
                        at,
                    ) {
                        Ok(file) => HostCommand::Start {
                            id,
                            file,
                            kind,
                            from,
                            gain,
                            looped,
                            full_screen,
                            captions: captions(
                                &deck,
                                &tracks,
                                #[cfg(not(target_arch = "wasm32"))]
                                at,
                            ),
                        },
                        Err(why) => {
                            unplayable = Some(why);
                            continue;
                        }
                    }
                }
                PlayerCommand::Pause { id, at } => HostCommand::Pause { id, at },
                PlayerCommand::Resume { id, from } => HostCommand::Resume { id, from },
                PlayerCommand::Seek { id, to } => HostCommand::Seek { id, to },
                PlayerCommand::Gain { id, gain } => HostCommand::Gain { id, gain },
                PlayerCommand::Stop { id } => {
                    show.media_placed.remove(&id);
                    HostCommand::Stop { id }
                }
            };
            host.command(command);
        }
        // Each video and camera feed stands where its shape does on the slide drawn, and
        // nowhere while the slide is not drawn.
        let slide = show.playback.slide();
        let states = show.playback.media_states();
        let origin = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min);
        let mut placed = BTreeMap::new();
        for state in &states {
            if state.kind != MediaKind::Video {
                continue;
            }
            let PlayerId::Media { slide: s, spid } = &state.id else {
                continue;
            };
            let rect = (drawn && Some(*s) == slide)
                .then(|| show.media_rects.get(spid).copied())
                .flatten();
            placed.insert(state.id.clone(), rect);
        }
        if let Some(host) = &host {
            for (id, rect) in &placed {
                if show.media_placed.get(id) != Some(rect) {
                    host.command(HostCommand::Place {
                        id: id.clone(),
                        rect: *rect,
                        origin,
                    });
                }
            }
            let cameos: Vec<String> = show
                .playback
                .sound()
                .map(|s| s.cameos.clone())
                .unwrap_or_default();
            let mut cameras = BTreeMap::new();
            if let (Some(slide), true) = (slide, drawn) {
                for spid in cameos {
                    if let Some(rect) = show.media_rects.get(&spid) {
                        cameras.insert((slide, spid), *rect);
                    }
                }
            }
            for (s, spid) in show.cameras.keys() {
                if !cameras.contains_key(&(*s, spid.clone())) {
                    host.command(HostCommand::Camera {
                        slide: *s,
                        spid: spid.clone(),
                        rect: None,
                        origin,
                    });
                }
            }
            for ((s, spid), rect) in &cameras {
                if show.cameras.get(&(*s, spid.clone())) != Some(rect) {
                    host.command(HostCommand::Camera {
                        slide: *s,
                        spid: spid.clone(),
                        rect: Some(*rect),
                        origin,
                    });
                }
            }
            show.cameras = cameras;
        }
        show.media_placed = placed;
        if let Some(why) = unplayable {
            self.notify(unplayable_message(&why));
        }
        if drawn {
            self.media_controls(ctx, &states);
            #[cfg(not(target_arch = "wasm32"))]
            self.media_captions(ctx, &deck, &states);
        }
    }

    /// The media controls of the media under the pointer, or whose bar the pointer stands on.
    fn media_controls(&mut self, ctx: &Context, states: &[MediaState]) {
        let screen = ctx.content_rect();
        let pointer = ctx.pointer_hover_pos();
        let names = self.media_bar_names();
        let Some(show) = &mut self.show else {
            return;
        };
        if !show.media_controls {
            return;
        }
        let mut press = None;
        for state in states {
            let PlayerId::Media { spid, .. } = &state.id else {
                continue;
            };
            let Some(rect) = show.media_rects.get(spid).copied() else {
                continue;
            };
            let bar = MediaBar::place(rect, screen);
            let over = pointer.is_some_and(|p| rect.contains(p) || bar.contains(p));
            if !over && show.media_bar.as_ref() != Some(&state.id) {
                continue;
            }
            let bookmarks = show.playback.media_bookmarks(&state.id);
            let (pressed, hovered) = MediaBar::new(
                &self.look,
                Id::unique(("slideglance-media-bar", spid.as_str())),
                rect,
                screen,
                &names,
            )
            .state(
                !state.paused,
                state.mute,
                state.at,
                state.span,
                bookmarks,
                media_time(state.at, state.span.0),
            )
            .show(ctx);
            show.media_bar = (hovered || over).then(|| state.id.clone());
            if let Some(p) = pressed {
                press = Some((state.clone(), p));
            }
            if !state.paused {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let Some((state, press)) = press else {
            return;
        };
        let id = &state.id;
        match press {
            MediaBarPress::PlayPause => show.playback.media_paused(id, !state.paused),
            MediaBarPress::Back => show.playback.media_seek(id, state.at - show::MEDIA_STEP_MS),
            MediaBarPress::Forward => show.playback.media_seek(id, state.at + show::MEDIA_STEP_MS),
            MediaBarPress::Seek(to) => show.playback.media_seek(id, to),
            MediaBarPress::Mute => show.playback.media_mute(id, !state.mute),
        }
        ctx.request_repaint();
    }

    /// The media of the show playing or paused, with where each stands; empty with no show.
    #[must_use]
    pub fn show_media(&self) -> Vec<MediaState> {
        self.show
            .as_ref()
            .map(|s| s.playback.media_states())
            .unwrap_or_default()
    }

    /// Whether media of the slide shown plays or is paused.
    pub(crate) fn has_media(&self) -> bool {
        self.show
            .as_ref()
            .is_some_and(|s| !s.playback.media_states().is_empty())
    }

    /// Runs a media command on the media of the slide shown whose controls the pointer stands
    /// on, else on the one started last; whether it ran.
    pub(crate) fn media_command(&mut self, command: Command) -> bool {
        let Some(built) = self.shown.as_ref().and_then(Shown::built) else {
            return false;
        };
        let deck = Arc::clone(&built.deck);
        let Some(show) = &mut self.show else {
            return false;
        };
        let states = show.playback.media_states();
        let state = show
            .media_bar
            .as_ref()
            .and_then(|id| states.iter().find(|s| &s.id == id))
            .or_else(|| states.last());
        let Some(state) = state.cloned() else {
            return false;
        };
        let id = &state.id;
        let p = &mut show.playback;
        match command {
            Command::MediaPlayPause => p.media_paused(id, !state.paused),
            Command::MediaStop => p.media_stop(&deck, id),
            Command::MediaSeekForward => p.media_seek(id, state.at + show::MEDIA_SEEK_MS),
            Command::MediaSeekBack => p.media_seek(id, state.at - show::MEDIA_SEEK_MS),
            Command::MediaNextBookmark | Command::MediaPreviousBookmark => {
                let marks = p.media_bookmarks(id);
                let next = command == Command::MediaNextBookmark;
                // A bookmark within a tenth of a second of the point is the one standing there.
                let to = match next {
                    true => marks.iter().copied().find(|&b| b > state.at + 100.0),
                    false => marks.iter().rev().copied().find(|&b| b < state.at - 100.0),
                };
                let Some(to) = to else {
                    return false;
                };
                p.media_seek(id, to);
            }
            Command::MediaVolumeUp => {
                p.media_volume(id, (state.volume + show::MEDIA_VOLUME_STEP).min(1.0));
            }
            Command::MediaVolumeDown => {
                p.media_volume(id, (state.volume - show::MEDIA_VOLUME_STEP).max(0.0));
            }
            Command::MediaMute => p.media_mute(id, !state.mute),
            _ => return false,
        }
        true
    }

    /// The names of the media controls, in the UI language.
    fn media_bar_names(&self) -> MediaBarNames {
        let t = |k| self.l10n.text(k);
        MediaBarNames {
            play: t(keys::VIEWER_MEDIA_PLAY),
            pause: t(keys::VIEWER_MEDIA_PAUSE),
            back: t(keys::VIEWER_MEDIA_BACK),
            forward: t(keys::VIEWER_MEDIA_FORWARD),
            mute: t(keys::VIEWER_MEDIA_MUTE),
            unmute: t(keys::VIEWER_MEDIA_UNMUTE),
            progress: t(keys::VIEWER_MEDIA_PROGRESS),
        }
    }

    /// The caption of each playing video with a caption track, which the system player does
    /// not draw: the cue its point shows, at its lower edge.
    #[cfg(not(target_arch = "wasm32"))]
    fn media_captions(&mut self, ctx: &Context, deck: &Deck, states: &[MediaState]) {
        let Some(show) = &mut self.show else {
            return;
        };
        let tracks: Vec<(String, Option<CaptionTrack>)> = show
            .playback
            .sound()
            .map(|s| {
                s.media
                    .values()
                    .map(|m| (m.spid.clone(), m.captions.first().cloned()))
                    .collect()
            })
            .unwrap_or_default();
        for state in states {
            let PlayerId::Media { spid, .. } = &state.id else {
                continue;
            };
            let Some(Some(track)) = tracks.iter().find(|(s, _)| s == spid).map(|(_, t)| t) else {
                continue;
            };
            let MediaSource::Embedded(path) = &track.source else {
                continue;
            };
            let cues = show.cues.entry(path.clone()).or_insert_with(|| {
                deck.assets
                    .load(path)
                    .ok()
                    .and_then(|b| String::from_utf8(b.to_vec()).ok())
                    .map(|t| Cues::parse(&t))
                    .unwrap_or_default()
            });
            let (Some(text), Some(rect)) = (cues.at(state.at), show.media_rects.get(spid)) else {
                continue;
            };
            CaptionLine::new(*rect, text)
                .show(ctx, Id::unique(("slideglance-caption", spid.as_str())));
        }
    }
}

/// What the status line says of media that does not play.
fn unplayable_message(why: &Unplayable) -> Message {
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
        let dir = std::env::temp_dir().join(format!("sg-media-links-{}", std::process::id()));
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
        let read = captions(&deck, &[track(&cues), track(&clip)], None);
        assert_eq!(read.len(), 1, "only the WebVTT file is a caption track");
        assert_eq!(read[0].file, MediaFile::Path(cues));
        std::fs::remove_dir_all(&dir).expect("removed");
    }
}
