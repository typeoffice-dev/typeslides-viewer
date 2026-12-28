//! A show's media (`docs/design/playback.md`, 「미디어 시계」, 「뷰어가 하는 일」): the playback
//! tells the media clock when the show enters a slide and what it does there
//! ([`MediaCue`]), on the show clock; the clock answers the commands the media host carries out
//! (the system player on the desktop, HTML media over the canvas in a browser, decision D4) and
//! the media events (a bookmark, the start and the end of a media node) the playback fires on
//! the slide shown. A sound or a video at an address on the web plays only for a person's press on
//! it, which the show tells the clock ([`ShowMedia::pressed`], [`ShowMedia::press`],
//! [`ShowMedia::play`]); until then it waits ([`ShowMedia::waiting`]).
//!
//! Live editing: an edit to the slide shown reads its sound and media calls again
//! ([`ShowMedia::edited`]); what plays plays on. Nothing of another slide is read.
//!
//! Bound: the sound of the slide shown and the media playing, which the clock lets go when
//! its slides are over; the commands wait in the outbox until the show's next frame takes
//! them, the media events until the show next follows its media.

use std::mem;

use typeslides_model::deck::Deck;
use typeslides_playback::{
    Fired, MediaClock, MediaCue, MediaEvent, MediaObject, MediaState, PlayerCommand, PlayerId,
    Position, SlideSound, SlideTimeline, TimedCall,
};

/// The media of one show.
#[derive(Clone, Debug, Default)]
pub struct ShowMedia {
    clock: MediaClock,
    /// The slide the clock was told the show entered.
    slide: Option<usize>,
    /// The sound of the slide shown.
    sound: Option<SlideSound>,
    /// When the show entered the slide shown, on the show clock.
    entered: u64,
    /// The commands for the media host, in order.
    outbox: Vec<PlayerCommand>,
    /// The media events on the slide shown the playback has not taken, in order.
    fired: Vec<Fired>,
    /// Whether players gave way since the show entered the slide shown, and whether that has
    /// been told.
    way_given: Option<Told>,
}

/// Whether the person was told of something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    NotYet,
    Yes,
}

impl ShowMedia {
    /// The media of a show that plays narrations when `narrations` is on.
    pub fn new(narrations: bool) -> Self {
        Self {
            clock: MediaClock::new(narrations),
            ..Self::default()
        }
    }

    /// When the show entered the slide shown, on the show clock.
    pub fn entered(&self) -> u64 {
        self.entered
    }

    /// The sound of the slide shown.
    pub fn sound(&self) -> Option<&SlideSound> {
        self.sound.as_ref()
    }

    /// The media playing or paused at `now`.
    pub fn states(&self, now: u64) -> Vec<MediaState> {
        self.clock.states(now)
    }

    /// When the clock has something to answer next, in ms after `now`.
    pub fn wait(&self, now: u64) -> Option<u32> {
        if !self.fired.is_empty() {
            return Some(0);
        }
        self.clock
            .next_change(now)
            .map(|t| u32::try_from(t.saturating_sub(now)).unwrap_or(u32::MAX))
    }

    /// The commands for the media host since the last call.
    pub fn take_commands(&mut self) -> Vec<PlayerCommand> {
        mem::take(&mut self.outbox)
    }

    /// The slide shown, once each time the show enters it, when more sounds or videos played on it
    /// than may at a time, so the first ones stopped.
    pub fn take_way_given(&mut self) -> Option<usize> {
        let slide = self.slide?;
        (self.way_given == Some(Told::NotYet)).then(|| {
            self.way_given = Some(Told::Yes);
            slide
        })
    }

    /// Tells the clock where the show stands at `now`, a slide entered, and what it did there
    /// since it was told last (`cues`, each with how long before `now` it happened); answers the
    /// media events due on the slide shown.
    pub fn follow(
        &mut self,
        deck: &Deck,
        position: &Position,
        mut cues: Vec<(MediaCue, u32)>,
        timeline: Option<&SlideTimeline>,
        recorded: &[TimedCall],
        now: u64,
    ) -> Vec<Fired> {
        // The slide, how long it has been shown and the step it stands in.
        let (slide, shown, standing) = match *position {
            Position::Transition { slide, t, .. } => (slide, t, None),
            Position::Step {
                slide,
                step,
                t,
                shown,
            } => (slide, shown, Some((MediaCue::Stands(step), t))),
            Position::End => {
                if self.slide.take().is_some() {
                    let events = self.clock.stop_all(now);
                    self.take(events);
                }
                self.sound = None;
                self.fired.clear();
                return Vec::new();
            }
        };
        if self.slide != Some(slide) {
            let since = now.saturating_sub(u64::from(shown));
            let sound = SlideSound::read(deck, slide);
            let calls = slide_calls(timeline, recorded);
            self.clock.enter(slide, sound.clone(), calls, since);
            self.entered = since;
            self.sound = Some(sound);
            self.slide = Some(slide);
            self.fired.clear();
            self.way_given = None;
            // A clock begun anew on a slide the show stands on already is told the step it
            // stands in.
            let told =
                |(cue, _): &(MediaCue, u32)| matches!(cue, MediaCue::Step(_) | MediaCue::Stands(_));
            if !cues.iter().any(told) {
                cues.extend(standing);
            }
        }
        for (cue, ago) in cues {
            self.clock.cue(cue, ago, now);
        }
        let events = self.clock.advance(now);
        self.take(events);
        mem::take(&mut self.fired)
    }

    /// Plays the slides' narrations from now on when `narrations` is on, leaves them unplayed
    /// otherwise: what plays stops at `now`, and the slide shown is followed again from the
    /// show's next reading.
    pub fn set_narrations(&mut self, narrations: bool, now: u64) {
        self.end(now);
        let outbox = mem::take(&mut self.outbox);
        *self = ShowMedia::new(narrations);
        self.outbox = outbox;
    }

    /// The show ends at `now`: what plays stops.
    pub fn end(&mut self, now: u64) {
        let events = self.clock.stop_all(now);
        self.take(events);
        self.slide = None;
        self.fired.clear();
    }

    /// The slide `slide` was edited: its sound and media calls are read again.
    pub fn edited(
        &mut self,
        deck: &Deck,
        slide: usize,
        timeline: Option<&SlideTimeline>,
        recorded: &[TimedCall],
    ) {
        if self.slide != Some(slide) {
            return;
        }
        let sound = SlideSound::read(deck, slide);
        let calls = slide_calls(timeline, recorded);
        self.clock.update(slide, sound.clone(), calls);
        self.sound = Some(sound);
    }

    /// The media at web addresses of the slide shown that wait for a person's press.
    pub fn waiting(&self) -> impl Iterator<Item = &MediaObject> {
        let media = self.sound.as_ref().map(|s| &s.media);
        self.clock
            .waiting()
            .filter_map(move |spid| media.and_then(|m| m.get(spid)).map(AsRef::as_ref))
    }

    /// A person pressed the shape `spid` of the slide shown and a trigger sequence takes the press:
    /// what the sequence plays of the medium the shape shows is asked for. Told before the show
    /// follows its media ([`ShowMedia::follow`]).
    pub fn pressed(&mut self, spid: &str) {
        self.clock.pressed(spid);
    }

    /// A person asks at `now` for the medium `spid`, which waits for it; whether it did.
    pub fn play(&mut self, spid: &str, now: u64) -> bool {
        if !self.clock.waits(spid) {
            return false;
        }
        self.clock.toggle(spid, now);
        let events = self.clock.advance(now);
        self.take(events);
        true
    }

    /// The shape `spid` of the slide shown is pressed at `now` with no trigger sequence taking
    /// the press: its hyperlink's sound plays and, on a media object whose hyperlink plays it
    /// (`ppaction://media`) or that waits for a press, the media plays or pauses. `true` when the
    /// press did something.
    pub fn press(&mut self, spid: &str, now: u64) -> bool {
        let Some(sound) = &self.sound else {
            return false;
        };
        let feedback = sound.clicks.get(spid);
        let sounds = feedback.is_some_and(|f| f.sound.is_some() || f.stops_sound);
        let plays = feedback.is_some_and(|f| f.media) && sound.media.contains_key(spid);
        let mut did = false;
        if sounds {
            self.clock.link(spid, false, now);
            did = true;
        }
        if plays || self.clock.waits(spid) {
            self.clock.toggle(spid, now);
            did = true;
        }
        let events = self.clock.advance(now);
        self.take(events);
        did
    }

    /// The pointer moved onto the shape `spid` at `now`: its hover sound plays.
    pub fn hover(&mut self, spid: &str, now: u64) {
        let plays = self
            .sound
            .as_ref()
            .and_then(|s| s.hovers.get(spid))
            .is_some_and(|f| f.sound.is_some() || f.stops_sound);
        if plays {
            self.clock.link(spid, true, now);
            let events = self.clock.advance(now);
            self.take(events);
        }
    }

    /// The media host reports that `ended` reached the end of their files at `now`.
    pub fn ended(&mut self, ended: &[PlayerId], now: u64) {
        for id in ended {
            self.clock.ended(id, now);
        }
        let events = self.clock.advance(now);
        self.take(events);
    }

    /// The player reports the lengths of the files it opened.
    pub fn lengths(&mut self, lengths: &[(PlayerId, f64)]) {
        for (id, length) in lengths {
            self.clock.set_length(id, *length);
        }
    }

    /// The controls pause or play `id` at `now`.
    pub fn set_paused(&mut self, id: &PlayerId, paused: bool, now: u64) {
        self.clock.set_paused(id, paused, now);
        let events = self.clock.advance(now);
        self.take(events);
    }

    /// The controls move `id` to `to` ms into its file at `now`.
    pub fn seek(&mut self, id: &PlayerId, to: f64, now: u64) {
        self.clock.seek(id, to, now);
        let events = self.clock.advance(now);
        self.take(events);
    }

    /// The controls stop `id` at `now`.
    pub fn stop(&mut self, id: &PlayerId, now: u64) {
        self.clock.stop_media(id, now);
        let events = self.clock.advance(now);
        self.take(events);
    }

    /// The controls set the volume of `id`.
    pub fn set_volume(&mut self, id: &PlayerId, volume: f64, now: u64) {
        self.clock.set_volume(id, volume, now);
        let events = self.clock.advance(now);
        self.take(events);
    }

    /// The controls mute `id` or sound it again.
    pub fn set_mute(&mut self, id: &PlayerId, mute: bool, now: u64) {
        self.clock.set_mute(id, mute, now);
        let events = self.clock.advance(now);
        self.take(events);
    }

    /// The bookmarks of the media `id` plays, by their time in the file in ms.
    pub fn bookmark_times(&self, id: &PlayerId) -> Vec<f64> {
        self.clock.bookmarks(id).iter().map(|b| b.at).collect()
    }

    /// The commands of `events` go to the outbox; the media events on the slide shown are kept
    /// for the playback, and that players gave way for the person.
    fn take(&mut self, events: Vec<MediaEvent>) {
        for event in events {
            match event {
                MediaEvent::Player(command) => self.outbox.push(command),
                MediaEvent::Fired { slide, fired } if Some(slide) == self.slide => {
                    self.fired.push(fired);
                }
                MediaEvent::Fired { .. } => {}
                MediaEvent::GaveWay => {
                    self.way_given.get_or_insert(Told::NotYet);
                }
            }
        }
    }
}

/// The media calls of a slide: its timeline's, then the ones its recorded event list holds.
fn slide_calls(timeline: Option<&SlideTimeline>, recorded: &[TimedCall]) -> Vec<TimedCall> {
    let mut calls = timeline.map(SlideTimeline::media_calls).unwrap_or_default();
    calls.extend_from_slice(recorded);
    calls
}
