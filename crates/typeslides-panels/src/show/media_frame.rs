//! The show's media on the screen (viewer.md 「미디어」, decision D4): what the media host plays
//! the show's video and sound with. The desktop app plays them in the system's player and the web
//! app in HTML media elements over the canvas; the show hands either one the commands of the
//! media clock with the media's file, which the app resolves ([`super::ShowHost::media_file`]),
//! and where on the screen each video, online video and camera feed stands; it draws the media
//! controls and, where the host draws none, a video's captions.
//!
//! A deck comes from anyone, so nothing at an address it names is opened or fetched before a
//! person presses the medium. The media clock keeps such a medium waiting and the show draws a
//! mark on it ([`MediaMark`]); the press plays it in a frame of the host where the host's page
//! admits the address ([`MediaHost::plays_online`]), and is a press on a hyperlink with that
//! address everywhere else ([`ShowAnswer::Link`]). A caption track at an address is not read.
//!
//! Live editing: the show's media follow the slide shown; an edit to it reads its sound and media
//! calls again in the playback, and what plays plays on.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::tokens::show;
use egui::{Context, Id, Pos2, Rect, ViewportCommand};
use typecore_canvas::PageTransform;
use typecore_draw::{Link, Rect as PageRect};
use typecore_l10n::{Args, Message};
use typecore_panels::web_address::WebAddress;
use typeslides_model::deck::Deck;
use typeslides_playback::{Cues, MediaSource, PlayerCommand, SlideTimeline};
pub use typeslides_playback::{MediaKind, MediaState, PlayerId};

use super::answers::{FramelessEvent, ShowAnswer};
use super::cx::ShowCx;
use super::hidden_frames::ask_hidden_frame;
use super::platform::HOST_DRAWS_CAPTIONS;
pub use super::platform::MediaFile;
use crate::keys;
use crate::widgets::{CaptionLine, MediaBar, MediaBarNames, MediaBarPress, MediaMark};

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
        /// The display the audience sees the show on, by its place in the display list, while the
        /// show stands on a display of its own; `None` with the show in its window's place.
        display: Option<usize>,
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
    /// The audience sees the show on the display at the place `display` of the list from now on:
    /// the displays were swapped while the video `id` played.
    Display {
        id: PlayerId,
        display: usize,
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

/// A command of the media keys, on the media of the slide shown whose controls the pointer
/// stands on, else on the one started last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKey {
    PlayPause,
    Stop,
    SeekForward,
    SeekBack,
    NextBookmark,
    PreviousBookmark,
    VolumeUp,
    VolumeDown,
    Mute,
}

/// What plays the show's media. The desktop app and the web app implement it.
pub trait MediaHost: Send + Sync {
    /// Carries out `command`.
    fn command(&self, command: HostCommand);

    /// Whether the host plays the medium at `address` itself, over the slide, once a person
    /// pressed it. One it does not is followed as a hyperlink with that address.
    fn plays_online(&self, _address: &WebAddress) -> bool {
        false
    }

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

    /// Whether a video this host plays over the show's own display hides the show's window, as the
    /// window of another app does. The system asks a hidden window for no frame, so the show asks for
    /// its frames itself while such a video plays, and the app gives them
    /// ([`super::give_hidden_frames`]).
    fn hides_show(&self) -> bool {
        false
    }

    /// Whether the host says when a player plays ([`MediaHost::began`]). A player takes up to seconds
    /// to open a file or to start its sound, for which the show's clock stands.
    fn tells_begin(&self) -> bool {
        false
    }

    /// The players the show waits for no longer since the last call, one word for each command that
    /// plays one: a started one plays ([`HostCommand::Start`]), a video plays on over another display
    /// ([`HostCommand::Display`]), one plays on after a pause ([`HostCommand::Resume`]) or from another
    /// point ([`HostCommand::Seek`]), or one starts only once the person acts, for which the show goes
    /// on. One that failed to start is [`MediaHost::closed`].
    fn began(&self) -> Vec<PlayerId> {
        Vec::new()
    }

    /// Whether the window should take the keyboard back from the player since the last call: a system
    /// player that was the app in front as it started a sound or as its video ended or stopped. An
    /// app the person went to meanwhile keeps the front.
    fn wants_focus(&self) -> bool {
        false
    }

    /// Whether the host is yet to close a player it was told to stop, or to have its question for the
    /// keyboard ([`MediaHost::wants_focus`]) taken: the show goes on asking it until then.
    fn closing(&self) -> bool {
        false
    }
}

/// Where the shape `spid` of a slide drawn through `transform` stands on the screen, from the
/// box it rests in (`timeline`'s targets).
#[must_use]
pub fn shape_rect(timeline: &SlideTimeline, transform: &PageTransform, spid: &str) -> Option<Rect> {
    let rest = timeline.targets().get(spid)?.rest;
    if rest.w <= 0.0 || rest.h <= 0.0 {
        return None;
    }
    let r = PageRect::new(
        rest.cx - rest.w / 2.0,
        rest.cy - rest.h / 2.0,
        rest.w,
        rest.h,
    );
    Some(transform.rect_to_screen(r))
}

/// How long the show waits before it asks the host again whether a player that opens its file plays,
/// or whether one it stopped is closed.
const HOST_ASKED: Duration = Duration::from_millis(100);

/// The time a media bar shows: the point played less the trim, `m:ss.cc`.
pub(crate) fn media_time(at: f64, start: f64) -> String {
    let cs = ((at - start).max(0.0) / 10.0).round() as u64;
    format!("{}:{:02}.{:02}", cs / 6000, (cs / 100) % 60, cs % 100)
}

impl<R: Copy + PartialEq> ShowCx<'_, R> {
    /// Hands the media host what the show's media clock answered since the last frame, tells
    /// the clock what the host finished, places each video and camera feed where its shape
    /// stands, and draws the media controls and, where the host draws no captions, the captions.
    pub(crate) fn show_media_frame(&mut self, ctx: &Context, drawn: bool) {
        let Some(deck) = self.deck_arc() else {
            return;
        };
        let host = self.media;
        let Some(show) = self.show.as_mut() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        if let Some(host) = &host {
            show.playback.media_began(&host.began(), now);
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
        let display = show.presenting.screens.map(|s| s.audience);
        let commands = show.playback.media_commands();
        let moved = show.playback.media_moved();
        let way_given = show.playback.media_way_given();
        if show.media_display != display {
            show.media_display = display;
            // What starts in this frame is told its display as it starts.
            let starts = |id: &PlayerId| {
                commands
                    .iter()
                    .any(|c| matches!(c, PlayerCommand::Start { id: s, .. } if s == id))
            };
            if let (Some(host), Some(display)) = (&host, display) {
                for state in show.playback.media_states() {
                    if state.kind == MediaKind::Video && !starts(&state.id) {
                        if host.tells_begin() {
                            show.playback.media_opens(&state.id, now);
                        }
                        host.command(HostCommand::Display {
                            id: state.id,
                            display,
                        });
                    }
                }
            }
        }
        for command in commands {
            // A medium at a web address, which the person pressed, that no host here plays.
            if let PlayerCommand::Start { id, source, .. } = &command
                && source.online()
                && let Ok(MediaFile::Web(address)) = self.host.media_file(&deck, source)
                && !host.is_some_and(|h| h.plays_online(&address))
            {
                show.playback.media_stop(&deck, id);
                let link = Link::Url(address.as_str().into());
                self.answers.push(ShowAnswer::Link(link));
                continue;
            }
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
                } => match self.host.media_file(&deck, &source) {
                    Ok(file) => {
                        if host.tells_begin() {
                            show.playback.media_opens(&id, now);
                        }
                        HostCommand::Start {
                            id,
                            file,
                            kind,
                            from,
                            gain,
                            looped,
                            full_screen,
                            captions: self
                                .host
                                .captions(&deck, &tracks)
                                .into_iter()
                                .filter(|c| !matches!(c.file, MediaFile::Web(_)))
                                .collect(),
                            display,
                        }
                    }
                    Err(why) => {
                        unplayable = Some(why);
                        continue;
                    }
                },
                PlayerCommand::Pause { id, at } => HostCommand::Pause { id, at },
                PlayerCommand::Resume { id, from } => {
                    if host.tells_begin() {
                        show.playback.media_opens(&id, now);
                    }
                    HostCommand::Resume { id, from }
                }
                PlayerCommand::Seek { id, to } => {
                    if host.tells_begin() && moved.contains(&id) {
                        show.playback.media_opens(&id, now);
                    }
                    HostCommand::Seek { id, to }
                }
                PlayerCommand::Gain { id, gain } => HostCommand::Gain { id, gain },
                PlayerCommand::Stop { id } => {
                    show.media_placed.remove(&id);
                    HostCommand::Stop { id }
                }
            };
            host.command(command);
        }
        // Each video and camera feed stands where its shape does on the slide drawn, and
        // nowhere while the slide is not drawn. A video on the audience's display has no place in
        // this window.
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
            let rect = (drawn && display.is_none() && Some(*s) == slide)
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
        // A video over the only display hides this window, which draws no frame of itself then. The
        // show runs its frames all the same: its time goes on and what became of the video reaches it.
        // It runs them on when the video is over, until the host has closed its file and said whether
        // the window takes the keyboard back, which brings it in sight again. A window that is behind
        // an app the person went to stays there and draws no more.
        let hides = display.is_none()
            && host.is_some_and(|h| h.hides_show())
            && states.iter().any(|s| s.kind == MediaKind::Video);
        let closing = host.is_some_and(|h| h.closing());
        let in_sight = ctx.input(|i| i.viewport().visible()) != Some(false);
        if hides || (closing && !in_sight) {
            ask_hidden_frame(ctx);
        }
        if closing || show.playback.media_opening() {
            ctx.request_repaint_after(HOST_ASKED);
        }
        if let Some(why) = unplayable {
            self.answers.push(ShowAnswer::Notice(why));
        }
        if let Some(slide) = way_given {
            let number = Args::new().number("number", slide as f64 + 1.0);
            let told = Message::new(keys::VIEWER_MEDIA_TOO_MANY, number);
            self.answers.push(ShowAnswer::Notice(told));
        }
        if drawn {
            self.media_marks(ctx, &deck);
            self.media_controls(ctx, &states);
            if !HOST_DRAWS_CAPTIONS {
                self.media_captions(ctx, &deck, &states);
            }
        }
    }

    /// The mark on each medium of the slide shown that waits for a person's press; a press on one
    /// plays its medium.
    fn media_marks(&mut self, ctx: &Context, deck: &Deck) {
        let takes = !self.tool_takes_presses();
        let Some(show) = self.show.as_mut() else {
            return;
        };
        let mut pressed = None;
        for medium in show.playback.media_waiting() {
            let Some(rect) = show.media_rects.get(&medium.spid).copied() else {
                continue;
            };
            // An icon put off the slide shows no mark, and an address that fails the check plays
            // for no press.
            let on_slide = show
                .fitted
                .get(&ctx.viewport_id())
                .is_none_or(|f| f.contains(rect.center()));
            if !on_slide
                || !matches!(
                    self.host.media_file(deck, &medium.source),
                    Ok(MediaFile::Web(_))
                )
            {
                continue;
            }
            let id = Id::unique(("typeslides-media-mark", medium.spid.as_str()));
            let name = self.l10n.text(keys::VIEWER_MEDIA_ONLINE);
            if MediaMark::new(self.look, id, rect, name)
                .takes_presses(takes)
                .show(ctx)
            {
                pressed = Some(medium.spid.clone());
            }
        }
        let Some(spid) = pressed else {
            return;
        };
        let key = show.playback.media_asked(deck, &spid);
        if self.opts.frameless {
            self.answers
                .push(ShowAnswer::Frameless(FramelessEvent::Clicked {
                    action: "media",
                    key,
                }));
        }
        ctx.request_repaint();
    }

    /// The media controls of the media under the pointer, or whose bar the pointer stands on.
    fn media_controls(&mut self, ctx: &Context, states: &[MediaState]) {
        let screen = ctx.content_rect();
        let pointer = ctx.pointer_hover_pos();
        let names = self.media_bar_names();
        let Some(show) = self.show.as_mut() else {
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
                self.look,
                Id::unique(("typeslides-media-bar", spid.as_str())),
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
                ctx.request_repaint_after(Duration::from_millis(100));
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
    #[must_use]
    pub fn has_media(&self) -> bool {
        self.show
            .as_ref()
            .is_some_and(|s| !s.playback.media_states().is_empty())
    }

    /// Runs a media command on the media of the slide shown whose controls the pointer stands
    /// on, else on the one started last; whether it ran.
    pub fn media_command(&mut self, command: MediaKey) -> bool {
        let Some(deck) = self.deck_arc() else {
            return false;
        };
        let Some(show) = self.show.as_mut() else {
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
            MediaKey::PlayPause => p.media_paused(id, !state.paused),
            MediaKey::Stop => p.media_stop(&deck, id),
            MediaKey::SeekForward => p.media_seek(id, state.at + show::MEDIA_SEEK_MS),
            MediaKey::SeekBack => p.media_seek(id, state.at - show::MEDIA_SEEK_MS),
            MediaKey::NextBookmark | MediaKey::PreviousBookmark => {
                let marks = p.media_bookmarks(id);
                let next = command == MediaKey::NextBookmark;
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
            MediaKey::VolumeUp => {
                p.media_volume(id, (state.volume + show::MEDIA_VOLUME_STEP).min(1.0));
            }
            MediaKey::VolumeDown => {
                p.media_volume(id, (state.volume - show::MEDIA_VOLUME_STEP).max(0.0));
            }
            MediaKey::Mute => p.media_mute(id, !state.mute),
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
    fn media_captions(&mut self, ctx: &Context, deck: &Deck, states: &[MediaState]) {
        let Some(show) = self.show.as_mut() else {
            return;
        };
        for state in states {
            let PlayerId::Media { spid, .. } = &state.id else {
                continue;
            };
            let sound = show.playback.sound();
            let Some(media) = sound.and_then(|s| s.media.get(spid)).cloned() else {
                continue;
            };
            let Some(track) = media.captions.first() else {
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
                .show(ctx, Id::unique(("typeslides-caption", spid.as_str())));
        }
    }
}
