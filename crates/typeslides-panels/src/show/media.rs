//! A show's media (`docs/design/playback.md`, 「미디어 시계」, 「뷰어가 하는 일」): the playback
//! tells the media clock when the show enters a slide and when a step or a trigger click
//! starts, on the show clock; the clock answers the commands the media host carries out (the
//! system player on the desktop, HTML media over the canvas in a browser, decision D4) and the
//! media events (`onMediaBookmark`, `onStopAudio`) the playback fires on the slide shown.
//!
//! Live editing: an edit to the slide shown reads its sound and media calls again
//! ([`ShowMedia::edited`]); what plays plays on. Nothing of another slide is read.
//!
//! Bound: the sound of the slide shown and the media playing, which the clock lets go when
//! its slides are over; the commands wait in the outbox until the show's next frame takes
//! them.

use typeslides_model::deck::Deck;
use typeslides_playback::{
    Fired, MediaClock, MediaEvent, MediaState, PlayerCommand, PlayerId, Position, SlideSound,
    SlideTimeline, TimedCall, TriggerAt,
};

/// The media of one show.
#[derive(Clone, Debug, Default)]
pub struct ShowMedia {
    clock: MediaClock,
    /// The slide the clock was told the show entered.
    slide: Option<usize>,
    /// The main sequence step the clock was told started.
    step: Option<usize>,
    /// The trigger clicks the clock was told started, as (sequence, click).
    triggers: Vec<(usize, usize)>,
    /// The sound of the slide shown.
    sound: Option<SlideSound>,
    /// When the show entered the slide shown, on the show clock.
    entered: u64,
    /// The commands for the media host, in order.
    outbox: Vec<PlayerCommand>,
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
        self.clock
            .next_change(now)
            .map(|t| u32::try_from(t.saturating_sub(now)).unwrap_or(u32::MAX))
    }

    /// The commands for the media host since the last call.
    pub fn take_commands(&mut self) -> Vec<PlayerCommand> {
        std::mem::take(&mut self.outbox)
    }

    /// Tells the clock where the show stands at `now`: a slide entered, a step or a trigger
    /// click started (each at `now` less the time into it); answers the media events due on
    /// the slide shown.
    pub fn follow(
        &mut self,
        deck: &Deck,
        position: &Position,
        triggers: &[TriggerAt],
        timeline: Option<&SlideTimeline>,
        recorded: &[TimedCall],
        now: u64,
    ) -> Vec<Fired> {
        let (slide, step, t) = match *position {
            Position::Transition { slide, t, .. } => (Some(slide), None, t),
            Position::Step { slide, step, t, .. } => (Some(slide), Some(step), t),
            Position::End => (None, None, 0),
        };
        let since = now.saturating_sub(u64::from(t));
        match slide {
            None => {
                if self.slide.take().is_some() {
                    let events = self.clock.stop_all(now);
                    self.take(events);
                }
                self.step = None;
                self.sound = None;
                self.triggers.clear();
                return Vec::new();
            }
            Some(slide) if self.slide != Some(slide) => {
                let sound = SlideSound::read(deck, slide);
                let calls = slide_calls(timeline, recorded);
                self.clock.enter(slide, sound.clone(), calls, since);
                self.entered = since;
                self.sound = Some(sound);
                self.slide = Some(slide);
                self.step = None;
                self.triggers.clear();
            }
            Some(_) => {}
        }
        if let Some(step) = step
            && self.step != Some(step)
        {
            self.clock.step(step, since);
            self.step = Some(step);
        }
        let started: Vec<&TriggerAt> = triggers
            .iter()
            .filter(|t| !self.triggers.contains(&(t.sequence, t.click)))
            .collect();
        for trigger in started {
            self.clock.trigger(
                trigger.sequence,
                trigger.click,
                now.saturating_sub(u64::from(trigger.t)),
            );
        }
        self.triggers = triggers.iter().map(|t| (t.sequence, t.click)).collect();
        let events = self.clock.advance(now);
        self.take(events)
    }

    /// Plays the slides' narrations from now on when `narrations` is on, leaves them unplayed
    /// otherwise: what plays stops at `now`, and the slide shown is followed again from the
    /// show's next reading.
    pub fn set_narrations(&mut self, narrations: bool, now: u64) {
        self.end(now);
        let outbox = std::mem::take(&mut self.outbox);
        *self = ShowMedia::new(narrations);
        self.outbox = outbox;
    }

    /// The show ends at `now`: what plays stops.
    pub fn end(&mut self, now: u64) {
        let events = self.clock.stop_all(now);
        self.take(events);
        self.slide = None;
    }

    /// Click `click` of trigger sequence `sequence`, which plays no new click, is pressed again
    /// at `now`: its media commands play again.
    pub fn replay(&mut self, sequence: usize, click: usize, now: u64) {
        self.clock.trigger(sequence, click, now);
        let events = self.clock.advance(now);
        self.take(events);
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

    /// The shape `spid` of the slide shown is pressed at `now` with no trigger sequence taking
    /// the press: its hyperlink's sound plays and, on a media object whose hyperlink plays it
    /// (`ppaction://media`), the media plays or pauses. `true` when the press did something.
    pub fn press(&mut self, spid: &str, now: u64) -> bool {
        let Some(sound) = &self.sound else {
            return false;
        };
        let feedback = sound.clicks.get(spid).cloned();
        let media = sound.media.contains_key(spid);
        let mut did = false;
        if let Some(feedback) = &feedback {
            if feedback.sound.is_some() || feedback.stops_sound {
                self.clock.link(spid, false, now);
                did = true;
            }
            if feedback.media && media {
                self.clock.toggle(spid, now);
                did = true;
            }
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

    /// The media host reports that `ended` reached the end of their files at `now`; answers
    /// the media events that follow.
    pub fn ended(&mut self, ended: &[PlayerId], now: u64) -> Vec<Fired> {
        for id in ended {
            self.clock.ended(id, now);
        }
        let events = self.clock.advance(now);
        self.take(events)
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

    /// The controls stop `id` at `now`; answers the media events that follow.
    pub fn stop(&mut self, id: &PlayerId, now: u64) -> Vec<Fired> {
        self.clock.stop_media(id, now);
        let events = self.clock.advance(now);
        self.take(events)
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

    /// The commands of `events` go to the outbox; the media events on the slide shown are
    /// answered.
    fn take(&mut self, events: Vec<MediaEvent>) -> Vec<Fired> {
        let mut fired = Vec::new();
        for event in events {
            match event {
                MediaEvent::Player(command) => self.outbox.push(command),
                MediaEvent::Fired { slide, fired: f } if Some(slide) == self.slide => fired.push(f),
                MediaEvent::Fired { .. } => {}
            }
        }
        fired
    }
}

/// The media calls of a slide: its timeline's, then the ones its recorded event list holds.
fn slide_calls(timeline: Option<&SlideTimeline>, recorded: &[TimedCall]) -> Vec<TimedCall> {
    let mut calls = timeline.map(SlideTimeline::media_calls).unwrap_or_default();
    calls.extend_from_slice(recorded);
    calls
}
