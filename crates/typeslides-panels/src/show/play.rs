//! A show's playback (`docs/design/playback.md`, 「뷰어가 하는 일」): the show holds one
//! position of the deck's show plan and moves it by the show's inputs and by egui's input time,
//! turned into whole ms; `typeslides-playback` answers every move and every drawing, and
//! when the show next changes, which is the only time a frame is asked for.
//!
//! With 「애니메이션과 화면 전환」 reduced (the app's motion setting, [`super::ShowOptions::reduced_motion`]) the steps still
//! advance, by clicks and by the deck's timings alike, but each is drawn at its end and a
//! slide comes in without its transition: the position is held at the end of its step.
//!
//! Live editing: an edit to a slide re-reads that slide's summary in the plan and drops its
//! timeline, which the next frame reads again; the show stays on the step it stands on, or on
//! the slide's last step when the edit took the step away. Nothing else of the deck is read.
//!
//! Bound: the plan holds one summary a slide of the deck (its step ends, transition, timings
//! and trigger shapes); the timelines the show holds are at most
//! [`typeslides_playback::HELD`]; what has come on the slide shown (the trigger sequences
//! started, the events its nodes wait for) stands in the route, which lets it go when the show
//! leaves the slide. All of it is released when the show ends.

use std::mem;
use std::sync::Arc;

use typecore_draw::{Jump, NodeKey};
use typecore_model::schema::a;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;
use typeslides_playback::{
    At, Fired, Heard, Input, LaserTraces, MediaObject, MediaState, NextChange, PlaybackError,
    PlayerCommand, PlayerId, Position, Route, ShowPlan, ShowSettings, SlideSound, SlideTimeline,
    Timelines, TriggerAt, TriggerEvent,
};
use typeslides_render::{CUSTOM_SHOW, slide_size};

use super::media::ShowMedia;
use typecore_registry::part::PartChanges;
use typeslides_registry::kinds::SLIDE;

/// What the show draws at its position.
#[derive(Clone, Debug)]
pub enum Drawn {
    /// The slide `index` at `at` of `timeline`.
    Step {
        index: usize,
        timeline: Arc<SlideTimeline>,
        at: At,
    },
    /// The change into the slide `index` from the slide `from`, or from black (`None`), `t` ms
    /// into it.
    Transition {
        index: usize,
        timeline: Arc<SlideTimeline>,
        from: Option<usize>,
        from_timeline: Arc<SlideTimeline>,
        t: u32,
    },
    /// The end of the show.
    End,
}

/// A show's playback.
#[derive(Clone, Debug)]
pub struct Playback {
    plan: ShowPlan,
    position: Position,
    /// The way the show came: a custom show a link started, the slide viewed before and what
    /// has come on the slide shown, which every move goes through.
    route: Route,
    timelines: Timelines,
    /// egui's input time the position stands at, in seconds; `None` before the first frame.
    clock: Option<f64>,
    /// What of a ms the time passed so far left over.
    carry: f64,
    /// egui's input time of the last input, which a kiosk show restarts after.
    input_at: Option<f64>,
    /// Each step drawn at its end and no transition drawn.
    reduced: bool,
    /// The transition, by its slide and the slide it comes from, whose slides the screen
    /// has drawn: until then its time does not pass, so it plays whole from its start.
    change_drawn: Option<(usize, Option<usize>)>,
    /// Whether a screen still shows what came before the slide the show stands on, whose
    /// picture is not drawn yet ([`Playback::wait_for_slide`]).
    slide_waits: bool,
    /// Whether the last frame drew the pictures of what it shows anew ([`Playback::drawn_anew`]).
    drawn_anew: bool,
    /// The frames asked for because something moved or was due.
    asked: u64,
    /// How many slides the deck had when the plan was read.
    slides: usize,
    /// The slide and the shape (`p:cNvPr@id`) the pointer stood on in the last frame, which a
    /// pointer moving off it leaves ([`TriggerEvent::PointerOut`]).
    pointed: Option<(usize, String)>,
    /// The show's media, on the show clock.
    media: ShowMedia,
    /// egui's input time of the show's first frame, from which the show clock counts.
    started: Option<f64>,
    /// While the show is paused ([`Playback::set_paused`]): the media it paused, which it
    /// plays on when it goes on.
    paused: Option<Vec<PlayerId>>,
    /// The media whose players open their files ([`Playback::media_opens`]), each with egui's input
    /// time from which the show waits for it no longer.
    opening: Vec<(PlayerId, f64)>,
    /// The media playing that the controls moved since [`Playback::media_moved`] was asked last.
    moved: Vec<PlayerId>,
    /// The seed the show's `rand` draws for ([`Timelines::seeded`]), kept for the timelines an
    /// edit reads again.
    seed: u64,
}

/// The most rounds of media events one move delivers: a bookmark's sequence playing a call
/// that stops a sound whose stop starts another sequence, and so on.
const MEDIA_ROUNDS: usize = 8;

/// The show's time a frame that draws the pictures of what it shows anew takes, in seconds: a frame
/// of a screen of 60 Hz.
const FIRST_FRAME: f64 = 1.0 / 60.0;

/// The most of the show's time one frame inside a transition takes while nothing of the show plays,
/// in seconds: a machine or a page that stood still for longer goes on with the transition from
/// where it stood, rather than past what nobody saw of it.
const IN_TRANSITION_AT_MOST: f64 = 0.1;

/// How long the show's clock stands at most for a player that opens a file, in seconds: a player
/// that never comes does not hold the show.
const OPENS_AT_MOST: f64 = 30.0;

impl Playback {
    /// The show of `deck` from the slide `start`, or the first slide after it the show plays,
    /// or its first; with the hidden slides played in their places when `hidden_shown`, and
    /// `rand` drawing for `seed`.
    pub fn new(deck: &Deck, start: usize, reduced: bool, hidden_shown: bool, seed: u64) -> Self {
        Self::begun(deck, reduced, hidden_shown, seed, |plan, _| {
            let order = plan.order();
            let first = order
                .iter()
                .copied()
                .find(|&i| i >= start)
                .or_else(|| order.first().copied());
            match first {
                Some(i) => plan.next(&Position::End, Input::Go(i)),
                None => Position::End,
            }
        })
    }

    /// The show of `deck` playing its custom show `id` from its first slide and ending after its
    /// last (「재구성한 쇼」 started from its menu or its window): the end screen for a show
    /// without slides or an `id` the deck lacks, as PowerPoint 16.114 plays an empty show
    /// (measured).
    pub fn custom(deck: &Deck, id: u32, reduced: bool, hidden_shown: bool, seed: u64) -> Self {
        Self::begun(deck, reduced, hidden_shown, seed, |plan, route| {
            let jump = Jump::Product {
                kind: CUSTOM_SHOW,
                id,
                back: false,
            };
            plan.next_routed(&Position::End, route, Input::Jump(jump))
        })
    }

    /// A show of `deck` standing where `first` puts it on the plan and a new route.
    fn begun(
        deck: &Deck,
        reduced: bool,
        hidden_shown: bool,
        seed: u64,
        first: impl FnOnce(&ShowPlan, &mut Route) -> Position,
    ) -> Self {
        let mut plan = ShowPlan::new(deck);
        plan.set_hidden_shown(deck, hidden_shown);
        let mut route = Route::new();
        let position = first(&plan, &mut route);
        let mut playback = Playback {
            plan,
            position,
            route,
            timelines: Timelines::seeded(seed),
            clock: None,
            carry: 0.0,
            input_at: None,
            reduced,
            change_drawn: None,
            slide_waits: false,
            drawn_anew: false,
            asked: 0,
            slides: deck.slides.len(),
            pointed: None,
            media: ShowMedia::new(ShowSettings::of(deck).narrations()),
            started: None,
            paused: None,
            opening: Vec::new(),
            moved: Vec::new(),
            seed,
        };
        playback.hold(deck);
        playback
    }

    /// The slide the show stands on or comes into; `None` on its end.
    pub fn slide(&self) -> Option<usize> {
        match self.position {
            Position::Step { slide, .. } | Position::Transition { slide, .. } => Some(slide),
            Position::End => None,
        }
    }

    /// How many steps the slide the show stands on has (step 0 and one per click); `None` on
    /// the end screen or where the slide's timeline cannot be read.
    pub fn steps(&mut self, deck: &Deck) -> Option<usize> {
        let slide = self.slide()?;
        self.timeline(deck, slide).ok().map(|t| t.steps())
    }

    /// The trigger sequences played on the slide shown, in the order they were started.
    pub fn played_triggers(&self) -> Vec<TriggerAt> {
        self.route
            .at(&self.position)
            .map_or_else(Vec::new, |at| at.triggers)
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    pub fn plan(&self) -> &ShowPlan {
        &self.plan
    }

    /// The frames the show asked for so far.
    pub fn asked(&self) -> u64 {
        self.asked
    }

    /// The timelines the show holds.
    pub fn held(&self) -> usize {
        self.timelines.held()
    }

    /// The seed the show's `rand` draws for.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Plays the hidden slides in their places from now on, or leaves them out; the show
    /// stays on the slide it stands on, hidden or not, and goes on from it in the new order.
    pub fn set_hidden_shown(&mut self, deck: &Deck, shown: bool) {
        self.plan.set_hidden_shown(deck, shown);
    }

    /// Leaves the slides' recorded times aside from now on: the show moves on clicks alone, as
    /// 「예행 연습」 does.
    pub fn ignore_timings(&mut self, deck: &Deck) {
        self.plan.set_timings_ignored(deck, true);
    }

    /// Plays the slides' recorded times and narrations from now on when `on` is set, as a show
    /// that uses them does; leaves both aside otherwise, what plays stopped.
    pub fn play_recorded(&mut self, deck: &Deck, on: bool) {
        self.plan.set_timings_ignored(deck, !on);
        let now = self.show_ms();
        self.media.set_narrations(on, now);
    }

    /// Pauses the show when `paused` is set, or lets it go on: while it is paused its clock
    /// stands, so the slide's recorded times, its effects and the laser trace wait, and the
    /// media playing is paused with it and plays on when the show goes on. Input still moves
    /// the show.
    pub fn set_paused(&mut self, paused: bool) {
        let now = self.show_ms();
        match (paused, self.paused.take()) {
            (true, held) => {
                let held = held.unwrap_or_else(|| {
                    let playing: Vec<PlayerId> = self
                        .media
                        .states(now)
                        .into_iter()
                        .filter(|state| !state.paused)
                        .map(|state| state.id)
                        .collect();
                    for id in &playing {
                        self.media.set_paused(id, true, now);
                    }
                    playing
                });
                self.paused = Some(held);
            }
            (false, Some(held)) => {
                for id in &held {
                    self.media.set_paused(id, false, now);
                }
            }
            (false, None) => {}
        }
    }

    /// Whether the show is paused ([`Playback::set_paused`]).
    pub fn is_paused(&self) -> bool {
        self.paused.is_some()
    }

    /// Where the laser pointer a recording traced stands on the slide shown, in slide heights
    /// of the slide's own size: while the show plays the recorded times
    /// ([`ShowPlan::uses_timings`]) and one of the slide's traces shows the dot at the time the
    /// slide's timeline stands at ([`LaserTraces`]). Reads the traces of the one slide shown.
    pub fn recorded_laser(&self, deck: &Deck) -> Option<(f32, f32)> {
        let Position::Step { slide, shown, .. } = self.position else {
            return None;
        };
        if !self.plan.uses_timings() {
            return None;
        }
        let (x, y) = LaserTraces::of(deck, slide).at(shown)?;
        let height = slide_size(deck).1.max(1.0);
        Some(((x / height) as f32, (y / height) as f32))
    }

    /// Leaves the slides' narrations unplayed, whatever the show settings say. Called as the show
    /// starts, before a frame takes its first media commands: the commands waiting are let go
    /// with the media they were for.
    pub fn leave_narrations(&mut self) {
        self.media = ShowMedia::new(false);
    }

    /// Draws the steps at their end from now on when `reduced` is set.
    pub fn set_reduced(&mut self, deck: &Deck, reduced: bool) {
        self.reduced = reduced;
        self.hold(deck);
    }

    /// The screen has drawn the slides of the transition the show stands in: its time passes
    /// from now on.
    pub fn change_drawn(&mut self) {
        if let Position::Transition { slide, from, .. } = self.position {
            self.change_drawn = Some((slide, from));
        }
    }

    /// The frame under way drew the pictures of the slide or the transition the show stands in,
    /// which come on in it or are fitted to another space. It takes as long as they do, and that is
    /// no time of the show: a transition shorter than its drawing plays whole, and the timings of a
    /// slide begin when it is seen.
    pub fn drawn_anew(&mut self) {
        self.drawn_anew = true;
    }

    /// Whether a sound, a video or a camera feed of the show plays now.
    pub fn media_plays(&self) -> bool {
        self.media_states().iter().any(|state| !state.paused)
    }

    /// Passes over the transition the show stands in to its slide's first step, as a click
    /// does: its slides cannot be drawn.
    pub fn pass_change(&mut self, deck: &Deck) {
        if matches!(self.position, Position::Transition { .. }) {
            self.position = self
                .plan
                .next_routed(&self.position, &mut self.route, Input::Click);
            self.hold(deck);
        }
    }

    /// Whether a screen keeps what it showed before the slide the show stands on until that
    /// slide's picture is drawn. The show's time stands still meanwhile, so the slide's timings
    /// begin when it is seen. Said again by every frame that draws the show.
    pub fn wait_for_slide(&mut self, waits: bool) {
        self.slide_waits = waits;
    }

    /// Whether the show stands in a transition whose slides, or on a slide whose picture, the
    /// screen has not drawn yet, held at the time it stands at.
    pub fn waits(&self) -> bool {
        match self.position {
            Position::Transition { slide, from, .. } => self.change_drawn != Some((slide, from)),
            Position::Step { .. } => self.slide_waits,
            Position::End => false,
        }
    }

    /// Moves the show by `input`, as of egui's input time `now`.
    pub fn input(&mut self, deck: &Deck, input: Input, now: Option<f64>) {
        self.position = self
            .plan
            .next_routed(&self.position, &mut self.route, input);
        if let Some(now) = now.or(self.clock) {
            self.input_at = Some(now);
        }
        self.hold(deck);
    }

    /// Moves the show as a link's `jump` asks, through the plan and the show's route, as of
    /// egui's input time `now`.
    pub fn follow(&mut self, deck: &Deck, jump: Jump, now: Option<f64>) {
        self.input(deck, Input::Jump(jump), now);
    }

    /// Moves the show to egui's input time `now`: the time passed since the last frame, in
    /// whole ms, goes to the plan, which plays the steps and the transitions and advances by
    /// the deck's timings; a kiosk show left without input for its restart time starts again.
    /// Inside a transition a frame counts at most [`IN_TRANSITION_AT_MOST`], unless a sound, a
    /// video or a camera feed plays, which the show keeps step with.
    pub fn tick(&mut self, deck: &Deck, now: f64) {
        // The frame before this one, not an earlier pass of this one, drew what it shows anew.
        let drew = self.clock != Some(now) && mem::take(&mut self.drawn_anew);
        // A paused show's clock stands: the time until it goes on counts for nothing.
        if self.paused.is_some() && self.clock.is_some() {
            self.rest_until(now);
            return;
        }
        if self.waits_for_player(now) {
            return;
        }
        // As of the last frame: what played then went on through the time to this one.
        let bounded = matches!(self.position, Position::Transition { .. }) && !self.media_plays();
        let Some(last) = self.clock.replace(now) else {
            self.input_at.get_or_insert(now);
            self.started = Some(now);
            self.follow_media(deck);
            return;
        };
        // A kiosk show left without input restarts, a transition waiting for its slides or
        // not.
        if let Some(restart) = self.plan.restart_after()
            && let Some(input) = self.input_at
            && waited(input, now) >= restart
        {
            self.position = self.plan.start();
            self.route = Route::new();
            self.input_at = Some(now);
            self.carry = 0.0;
            self.hold(deck);
            return;
        }
        // A transition waiting for its slides starts when they are drawn, not before, and so
        // do the timings of a slide waiting for its picture.
        if self.waits() {
            self.carry = 0.0;
            return;
        }
        let mut since = (now - last).max(0.0);
        // What drawing the pictures anew took is no time of the show.
        if drew && since > FIRST_FRAME {
            self.rest(since - FIRST_FRAME);
            since = FIRST_FRAME;
        }
        if bounded && since > IN_TRANSITION_AT_MOST {
            self.rest(since - IN_TRANSITION_AT_MOST);
            since = IN_TRANSITION_AT_MOST;
        }
        // To the nearest ms, so a frame time that is a whole number of ms in seconds counts as
        // that many; what rounding left over goes to the next frame.
        let passed = since * 1000.0 + self.carry;
        let ms = passed.round().min(f64::from(u32::MAX));
        self.carry = passed - ms;
        // Whole ms, so the count fits the plan's clock.
        let ms = ms as u32;
        if ms == 0 {
            self.follow_media(deck);
            return;
        }
        self.position = self
            .plan
            .next_routed(&self.position, &mut self.route, Input::Elapsed(ms));
        self.hold(deck);
    }

    /// Whether the show's clock stands at egui's input time `now` for a player that opens a file:
    /// one the show stopped or paused, or that does not come in time, is not waited for any more,
    /// and what was waited counts for nothing.
    fn waits_for_player(&mut self, now: f64) -> bool {
        if self.opening.is_empty() {
            return false;
        }
        let states = self.media.states(self.show_ms());
        self.opening
            .retain(|(id, until)| *until > now && states.iter().any(|s| s.id == *id && !s.paused));
        if self.opening.is_empty() {
            self.rest_until(now);
        }
        !self.opening.is_empty()
    }

    /// Takes the show up again at egui's input time `now` after a linked show covered it, which
    /// paused what played and heard what the players said meanwhile.
    pub fn take_up(&mut self, now: f64) {
        self.opening.clear();
        self.rest_until(now);
    }

    /// Takes the show's clock up again at egui's input time `now` after a time it was not
    /// moved: the time between counts for nothing, so the slide's timings and the media clock go
    /// on from where they stood.
    fn rest_until(&mut self, now: f64) {
        let Some(last) = self.clock else {
            return;
        };
        self.clock = Some(now);
        self.rest((now - last).max(0.0));
    }

    /// Counts the last `gap` seconds for nothing, in the show clock and in the time without input
    /// alike.
    fn rest(&mut self, gap: f64) {
        if let Some(start) = &mut self.started {
            *start += gap;
        }
        if let Some(input) = &mut self.input_at {
            *input += gap;
        }
    }

    /// Holds the position where motion settings put it and tells the media clock where the
    /// show stands.
    fn hold(&mut self, deck: &Deck) {
        self.hold_steps(deck);
        self.follow_media(deck);
    }

    /// The show clock: ms since the show's first frame, as of the last frame.
    pub fn show_ms(&self) -> u64 {
        match (self.clock, self.started) {
            (Some(now), Some(start)) => ((now - start).max(0.0) * 1000.0).round() as u64,
            _ => 0,
        }
    }

    /// How long the slide the show stands on has been shown, in ms of the show clock: from the
    /// start of the transition into it.
    pub fn slide_ms(&self) -> u64 {
        self.show_ms().saturating_sub(self.media.entered())
    }

    /// Tells the media clock what the show did and delivers the media events it answers to the
    /// slide shown, whose trigger sequences and nodes may wait for them.
    fn follow_media(&mut self, deck: &Deck) {
        let now = self.show_ms();
        for _ in 0..MEDIA_ROUNDS {
            let timeline = self
                .slide()
                .and_then(|slide| self.timeline(deck, slide).ok());
            let recorded = self
                .slide()
                .map_or(&[][..], |slide| self.plan.recorded_media(slide));
            let cues = self.plan.take_cues(&self.position, &mut self.route);
            let fired = self.media.follow(
                deck,
                &self.position,
                cues,
                timeline.as_deref(),
                recorded,
                now,
            );
            if !self.plan.hear(&self.position, &mut self.route, &fired) {
                break;
            }
        }
    }

    /// The show ends: every media object and sound stops.
    pub fn end_media(&mut self) {
        let now = self.show_ms();
        self.media.end(now);
    }

    /// The commands for the media host since the last frame.
    pub fn media_commands(&mut self) -> Vec<PlayerCommand> {
        self.media.take_commands()
    }

    /// The slide shown, once each time the show enters it, when more sounds or videos played on it
    /// than may at a time, so the first ones stopped.
    pub fn media_way_given(&mut self) -> Option<usize> {
        self.media.take_way_given()
    }

    /// The players the media clock stopped since the last frame, its other commands let go: for
    /// a show, or a playback of what was recorded over it, that ends and starts nothing after.
    pub fn stopped_media(&mut self) -> Vec<PlayerId> {
        self.media_commands()
            .into_iter()
            .filter_map(|command| match command {
                PlayerCommand::Stop { id } => Some(id),
                _ => None,
            })
            .collect()
    }

    /// The media playing or paused, for the show's media controls.
    pub fn media_states(&self) -> Vec<MediaState> {
        self.media.states(self.show_ms())
    }

    /// The sound of the slide shown: its media objects, hyperlink sounds and camera feeds.
    pub fn sound(&self) -> Option<&SlideSound> {
        self.media.sound()
    }

    /// The media host reports that `ended` reached the end of their files.
    pub fn media_ended(&mut self, deck: &Deck, ended: &[PlayerId]) {
        let now = self.show_ms();
        self.media.ended(ended, now);
        self.follow_media(deck);
    }

    /// A press on the element `key` that no trigger sequence took: its hyperlink's sound, or
    /// the play and pause of its media; `true` when it did something.
    pub fn media_press(&mut self, deck: &Deck, key: &NodeKey) -> bool {
        let Position::Step { slide, .. } = self.position else {
            return false;
        };
        let Some(spid) = self.spid_of(deck, slide, key) else {
            return false;
        };
        let now = self.show_ms();
        let did = self.media.press(&spid, now);
        self.follow_media(deck);
        did
    }

    /// The media at web addresses of the slide shown that wait for a person's press.
    pub fn media_waiting(&self) -> impl Iterator<Item = &MediaObject> {
        self.media.waiting()
    }

    /// A person asks for the medium of the shape `spid`, which waits for it; the element the slide
    /// draws the shape as.
    pub fn media_asked(&mut self, deck: &Deck, spid: &str) -> Option<String> {
        let slide = self.slide()?;
        let now = self.show_ms();
        if !self.media.play(spid, now) {
            return None;
        }
        self.follow_media(deck);
        let timeline = self.timeline(deck, slide).ok()?;
        timeline.targets().get(spid).map(|t| t.key.clone())
    }

    /// The media host reports the lengths of the files its players opened.
    pub fn media_lengths(&mut self, lengths: &[(PlayerId, f64)]) {
        self.media.lengths(lengths);
    }

    /// The media host starts the player of `id` from egui's input time `now` on (it opens the file,
    /// plays on after a pause, or plays from another point) and says when it plays: the show's clock
    /// stands until then ([`Playback::media_began`]), so the media plays its whole length, and the
    /// effects and timings after it come when it is over.
    pub fn media_opens(&mut self, id: &PlayerId, now: f64) {
        if matches!(id, PlayerId::Media { .. }) {
            self.opening.push((id.clone(), now + OPENS_AT_MOST));
        }
    }

    /// The media host reports at egui's input time `now` the players that play from then on.
    pub fn media_began(&mut self, began: &[PlayerId], now: f64) {
        for id in began {
            if let Some(at) = self.opening.iter().position(|(o, _)| o == id) {
                self.opening.remove(at);
                self.rest_until(now);
            }
        }
    }

    /// Whether the show's clock stands for a player that opens a file.
    pub fn media_opening(&self) -> bool {
        !self.opening.is_empty()
    }

    /// The media controls pause or play `id`.
    pub fn media_paused(&mut self, id: &PlayerId, paused: bool) {
        let now = self.show_ms();
        self.media.set_paused(id, paused, now);
    }

    /// The media controls move `id` to `to` ms into its file.
    pub fn media_seek(&mut self, id: &PlayerId, to: f64) {
        let now = self.show_ms();
        self.media.seek(id, to, now);
        if self
            .media
            .states(now)
            .iter()
            .any(|s| s.id == *id && !s.paused)
        {
            self.moved.push(id.clone());
        }
    }

    /// The media playing that the controls moved since the last call, which play on from another
    /// point: the show waits for them as for one that starts ([`Playback::media_opens`]). A span
    /// that repeats is moved by its clock alone and holds nothing up.
    pub fn media_moved(&mut self) -> Vec<PlayerId> {
        std::mem::take(&mut self.moved)
    }

    /// The media controls stop `id`.
    pub fn media_stop(&mut self, deck: &Deck, id: &PlayerId) {
        let now = self.show_ms();
        self.media.stop(id, now);
        self.follow_media(deck);
    }

    /// The media controls set the volume of `id`.
    pub fn media_volume(&mut self, id: &PlayerId, volume: f64) {
        let now = self.show_ms();
        self.media.set_volume(id, volume, now);
    }

    /// The media controls mute `id` or sound it again.
    pub fn media_mute(&mut self, id: &PlayerId, mute: bool) {
        let now = self.show_ms();
        self.media.set_mute(id, mute, now);
    }

    /// The bookmarks of the media `id` plays, by their time in the file.
    pub fn media_bookmarks(&self, id: &PlayerId) -> Vec<f64> {
        self.media.bookmark_times(id)
    }

    /// With motion reduced, holds the position at the end of its step: a transition is passed
    /// over and a step stands at the time it settles.
    fn hold_steps(&mut self, deck: &Deck) {
        // A hidden slide the show came to is stepped back through from now on.
        if let Some(slide) = self.slide() {
            self.plan.mark_seen(slide);
        }
        // A transition left is drawn again when the show comes to it again.
        if !matches!(self.position, Position::Transition { .. }) {
            self.change_drawn = None;
        }
        if !self.reduced {
            return;
        }
        if let Position::Transition { slide, .. } = self.position {
            self.position = self
                .plan
                .next_routed(&self.position, &mut self.route, Input::Click);
            debug_assert!(matches!(self.position, Position::Step { slide: s, .. } if s == slide));
        }
        if let Position::Step {
            slide,
            step,
            t,
            shown,
        } = self.position
            && let Ok(timeline) = self.timeline(deck, slide)
            && let Some(end) = timeline.step_end(step)
            && t < end
        {
            self.position = Position::Step {
                slide,
                step,
                t: end,
                shown,
            };
        }
    }

    /// How long until the show next changes, in ms, `Some(0)` when something moves now and
    /// `None` when nothing is due; counted as a frame asked for unless `None`.
    pub fn due(&mut self, deck: &Deck) -> Option<u32> {
        let due = self.wait(deck);
        if due.is_some() {
            self.asked += 1;
        }
        due
    }

    /// How long until the show next changes, as [`Playback::due`] answers it, uncounted.
    pub fn wait(&mut self, deck: &Deck) -> Option<u32> {
        // A paused show changes only by input, and one that waits for a player by its word.
        if self.paused.is_some() || self.media_opening() {
            return None;
        }
        let due = match self.position {
            // What waits to be drawn is woken by its landing.
            Position::Transition { .. } | Position::Step { .. } if self.waits() => None,
            Position::Transition { .. } => Some(0),
            Position::End => None,
            Position::Step {
                slide, t, shown, ..
            } => {
                // The recorded laser dot moves at its trace's points.
                let laser = match self.plan.uses_timings() {
                    true => LaserTraces::of(deck, slide)
                        .next_change(shown)
                        .map(|at| at.saturating_sub(shown)),
                    false => None,
                };
                let own = match self.timeline(deck, slide) {
                    Ok(timeline) => self.plan.wake(&self.position, &self.route, &timeline),
                    Err(_) => NextChange::Settled,
                };
                sooner(after(own, t), laser)
            }
        };
        let due = sooner(due, self.media.wait(self.show_ms()));
        let restart = match (self.plan.restart_after(), self.input_at, self.clock) {
            (Some(restart), Some(input), Some(now)) => {
                Some(restart.saturating_sub(waited(input, now)))
            }
            _ => None,
        };
        sooner(due, restart)
    }

    /// What the show draws at its position.
    pub fn drawn(&mut self, deck: &Deck) -> Drawn {
        match self.position {
            Position::Step {
                slide,
                step,
                t,
                shown,
            } => match self.timeline(deck, slide) {
                Ok(timeline) => Drawn::Step {
                    index: slide,
                    timeline,
                    at: self
                        .route
                        .at(&self.position)
                        .unwrap_or_else(|| At::step(step, t).with_recorded(shown)),
                },
                Err(_) => Drawn::End,
            },
            Position::Transition { slide, from, t } => {
                self.change(deck, slide, from, t).unwrap_or(Drawn::End)
            }
            Position::End => Drawn::End,
        }
    }

    /// The change into the slide `slide` from the slide `from`, or from black when the show
    /// comes from no slide, `t` ms into it; `None` when a timeline cannot be read.
    fn change(&mut self, deck: &Deck, slide: usize, from: Option<usize>, t: u32) -> Option<Drawn> {
        let timeline = self.timeline(deck, slide).ok()?;
        // Black has no effects: the slide's own timeline stands in for the outgoing one.
        let from_timeline = match from {
            Some(from) => self.timeline(deck, from).ok()?,
            None => Arc::clone(&timeline),
        };
        Some(Drawn::Transition {
            index: slide,
            timeline,
            from,
            from_timeline,
            t,
        })
    }

    /// The slide `slide` at `at`.
    fn step(&mut self, deck: &Deck, slide: usize, at: At) -> Drawn {
        match self.timeline(deck, slide) {
            Ok(timeline) => Drawn::Step {
                index: slide,
                timeline,
                at,
            },
            Err(_) => Drawn::End,
        }
    }

    /// The timeline of the slide `slide`, with the slide's recorded strokes drawn along their
    /// times while the show plays the recorded times (playback.md 「녹음한 잉크」).
    fn timeline(&mut self, deck: &Deck, slide: usize) -> Result<Arc<SlideTimeline>, PlaybackError> {
        self.timelines.set_recorded(self.plan.uses_timings());
        self.timelines.planned(deck, &self.plan, slide)
    }

    /// What the presenter view shows as coming next: the step after the one shown at its end,
    /// or after the slide's last step the slide the show moves to at its first step's start;
    /// its recorded strokes whole. [`Drawn::End`] after the last slide.
    pub fn preview(&mut self, deck: &Deck) -> Drawn {
        let current = match self.position {
            Position::Transition { slide, .. } => Position::Step {
                slide,
                step: 0,
                t: 0,
                shown: 0,
            },
            ref other => other.clone(),
        };
        // What comes next is read off a copy of the route, which a preview leaves as it is.
        match self
            .plan
            .next_routed(&current, &mut self.route.clone(), Input::Click)
        {
            Position::Step { slide, step, .. } if matches!(current, Position::Step { slide: s, .. } if s == slide) => {
                match self.timeline(deck, slide) {
                    Ok(timeline) => {
                        let t = timeline.step_end(step).unwrap_or(0);
                        Drawn::Step {
                            index: slide,
                            timeline,
                            at: At::step(step, t),
                        }
                    }
                    Err(_) => Drawn::End,
                }
            }
            Position::Step { slide, .. } | Position::Transition { slide, .. } => {
                self.step(deck, slide, At::step(0, 0))
            }
            Position::End => Drawn::End,
        }
    }

    /// What the next press shows first when it moves to another slide, to be drawn ahead
    /// while the show stands on its last step: the change into that slide at its start and the
    /// slide at its first step's start; then, on a slide's first step, the slide a press back
    /// moves to at the step it ended on. A transition is read as the first step it ends on, so
    /// what follows is drawn ahead while it plays, after that step itself, which comes on
    /// first. Nothing before a step of the same slide, or past the end.
    pub fn ahead(&mut self, deck: &Deck) -> Vec<Drawn> {
        let here = match self.position {
            Position::Step { .. } => self.position.clone(),
            Position::Transition { slide, .. } => Position::Step {
                slide,
                step: 0,
                t: 0,
                shown: 0,
            },
            Position::End => return Vec::new(),
        };
        let Position::Step { slide: shown, .. } = here else {
            return Vec::new();
        };
        // What comes next is read off a copy of the route, which drawing ahead leaves as it is.
        let next = self
            .plan
            .next_routed(&here, &mut self.route.clone(), Input::Click);
        let start = At::step(0, 0).with_recorded(0);
        let mut ahead = match self.position {
            Position::Transition { .. } => vec![self.step(deck, shown, start.clone())],
            _ => Vec::new(),
        };
        match next {
            Position::Transition { slide, from, .. } => {
                ahead.extend(self.change(deck, slide, from, 0));
                ahead.push(self.step(deck, slide, start));
            }
            Position::Step { slide, .. } if slide != shown => {
                ahead.push(self.step(deck, slide, start));
            }
            _ => {}
        }
        // Then what a press back to another slide shows: that slide at the step it ended on.
        let back = self
            .plan
            .next_routed(&here, &mut self.route.clone(), Input::Back);
        if let Position::Step {
            slide,
            step,
            t,
            shown: recorded,
        } = back
            && slide != shown
            && let Ok(timeline) = self.timeline(deck, slide)
        {
            ahead.push(Drawn::Step {
                index: slide,
                timeline,
                at: At::step(step, t).with_recorded(recorded),
            });
        }
        ahead
    }

    /// A press on the element `key` of the slide shown: one of the slide's trigger sequences
    /// takes it, or a node waits for it as well, or it is the show's alone.
    pub fn press(&mut self, deck: &Deck, key: &NodeKey) -> Heard {
        self.fire(deck, key, TriggerEvent::Click)
    }

    /// The press `event` a person made on the element `key` of the slide shown, delivered to the
    /// trigger sequences and the nodes of the slide that wait for it ([`ShowPlan::fire`]).
    pub fn fire(&mut self, deck: &Deck, key: &NodeKey, event: TriggerEvent) -> Heard {
        let Position::Step { slide, .. } = self.position else {
            return Heard::No;
        };
        let Some(spid) = self.spid_of(deck, slide, key) else {
            return Heard::No;
        };
        let heard = self.fire_on(spid.clone(), event);
        if heard != Heard::No {
            self.media.pressed(&spid);
            self.follow_media(deck);
        }
        heard
    }

    /// Whether the slide shown hears what the pointer does on its shapes: a trigger sequence or
    /// a node of it waits for an input on one, or a hyperlink sounds when the pointer comes onto
    /// its shape (`a:hlinkHover`).
    pub fn follows_pointer(&self) -> bool {
        let slide = self.slide().and_then(|slide| self.plan.slide(slide));
        slide.is_some_and(|s| s.awaits_input())
            || self.media.sound().is_some_and(|s| !s.hovers.is_empty())
    }

    /// The pointer standing on the element `key` of the slide shown, or on none of it: moving
    /// off a shape fires [`TriggerEvent::PointerOut`] on it and moving onto one
    /// [`TriggerEvent::PointerOver`] (`p:cond evt="onMouseOut"`, `"onMouseOver"`); `true` when
    /// something of the slide heard one. A pointer standing still fires nothing.
    pub fn pointer_on(&mut self, deck: &Deck, key: Option<&NodeKey>) -> bool {
        let Position::Step { slide, .. } = self.position else {
            self.pointed = None;
            return false;
        };
        let now = key
            .and_then(|k| self.spid_of(deck, slide, k))
            .map(|spid| (slide, spid));
        if now == self.pointed {
            return false;
        }
        let before = std::mem::replace(&mut self.pointed, now.clone());
        let mut heard = false;
        // A shape of a slide the show has left is not left again.
        if let Some((was, spid)) = before
            && was == slide
        {
            heard |= self.fire_on(spid, TriggerEvent::PointerOut) != Heard::No;
        }
        if let Some((_, spid)) = now {
            let at = self.show_ms();
            self.media.hover(&spid, at);
            heard |= self.fire_on(spid, TriggerEvent::PointerOver) != Heard::No;
        }
        if heard {
            self.follow_media(deck);
        }
        heard
    }

    /// Whether one of the shown slide's trigger sequences starts on `event` on the element
    /// `key`.
    pub fn awaits(&mut self, deck: &Deck, key: &NodeKey, event: &TriggerEvent) -> bool {
        let Position::Step { slide, .. } = self.position else {
            return false;
        };
        let Some(spid) = self.spid_of(deck, slide, key) else {
            return false;
        };
        self.plan.slide(slide).is_some_and(|s| {
            s.triggers
                .iter()
                .zip(&s.trigger_events)
                .any(|((shape, _), e)| *shape == spid && e == event)
        })
    }

    /// The shape (`p:cNvPr@id`) of the slide `slide` the element `key` draws.
    fn spid_of(&mut self, deck: &Deck, slide: usize, key: &NodeKey) -> Option<String> {
        let timeline = self.timeline(deck, slide).ok()?;
        timeline
            .targets()
            .iter()
            .find(|(_, target)| target.key == key.as_str())
            .map(|(spid, _)| spid.clone())
    }

    fn fire_on(&mut self, spid: String, event: TriggerEvent) -> Heard {
        let fired = Fired { spid, event };
        let heard = self.plan.fire(&self.position, &mut self.route, &fired);
        if heard != Heard::No {
            self.input_at = self.clock;
        }
        heard
    }

    /// The shapes of the slide shown whose press starts one of its trigger sequences, or plays
    /// its next click: each one's render key and the name the deck gives it (`p:cNvPr@name`).
    /// None while a transition plays or past the end.
    pub fn triggers(&mut self, deck: &Deck) -> Vec<(String, Option<String>)> {
        let Position::Step { slide, .. } = self.position else {
            return Vec::new();
        };
        let Some(summary) = self.plan.slide(slide) else {
            return Vec::new();
        };
        let spids: Vec<String> = summary.triggers.iter().map(|(s, _)| s.clone()).collect();
        let Ok(timeline) = self.timeline(deck, slide) else {
            return Vec::new();
        };
        spids
            .iter()
            .filter_map(|spid| {
                let target = timeline.targets().get(spid)?;
                Some((target.key.clone(), shape_name(deck, slide, spid)))
            })
            .collect()
    }

    /// After a build that redrew the slides `changes` names, or every slide: their summaries are read
    /// again and their timelines dropped, and the show stays where it stands, on the slide's
    /// last step when the edit took the step away and on its end when it took the slide away.
    pub fn edited(&mut self, deck: &Deck, changes: &PartChanges) {
        // The slides of a transition the edit redrew are drawn again before it plays on.
        self.change_drawn = None;
        if changes.all || self.slides != deck.slides.len() {
            let hidden_shown = self.plan.hidden_shown();
            self.plan = ShowPlan::new(deck);
            self.plan.set_hidden_shown(deck, hidden_shown);
            self.timelines = Timelines::seeded(self.seed);
            self.slides = deck.slides.len();
        } else {
            for (index, slide) in deck.slides.iter().enumerate() {
                if changes.contains(SLIDE, &slide.key) {
                    self.plan.update(deck, index);
                    self.timelines.invalidate(&slide.key);
                }
            }
            // An edit to the show settings or the custom shows alone marks no slide.
            if self.plan.settings_differ(deck) {
                self.plan.update_settings(deck);
            }
        }
        let slide = match &self.position {
            Position::Step { slide, .. } | Position::Transition { slide, .. } => *slide,
            Position::End => return,
        };
        if slide >= deck.slides.len() {
            self.position = Position::End;
            return;
        }
        if let Position::Step { step, shown, .. } = self.position
            && let Ok(timeline) = self.timeline(deck, slide)
            && step >= timeline.steps().max(1)
        {
            let last = timeline.steps().saturating_sub(1);
            self.position = Position::Step {
                slide,
                step: last,
                t: timeline.step_end(last).unwrap_or(0),
                shown,
            };
        }
        if changes.all
            || deck
                .slides
                .get(slide)
                .is_some_and(|s| changes.contains(SLIDE, &s.key))
        {
            let timeline = self.timeline(deck, slide).ok();
            self.media.edited(
                deck,
                slide,
                timeline.as_deref(),
                self.plan.recorded_media(slide),
            );
        }
        self.hold(deck);
    }
}

/// The name the deck gives the shape `spid` of the slide at `slide` (`p:cNvPr@name`), its
/// description when it has no name.
fn shape_name(deck: &Deck, slide: usize, spid: &str) -> Option<String> {
    let tree = deck
        .slides
        .get(slide)?
        .slide
        .c_sld
        .as_deref()?
        .sp_tree
        .as_deref()?;
    named(tree, spid)
}

fn named(group: &p::GroupShape, spid: &str) -> Option<String> {
    for child in &group.choice {
        let props = match child {
            p::GroupShapeChoiceChoice::Sp(s) => {
                s.nv_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::Pic(s) => {
                s.nv_pic_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::GraphicFrame(s) => s
                .nv_graphic_frame_pr
                .as_deref()
                .and_then(|n| n.c_nv_pr.as_deref()),
            p::GroupShapeChoiceChoice::CxnSp(s) => {
                s.nv_cxn_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref())
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                let own = g.nv_grp_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref());
                if let Some(found) = own.and_then(|c| name_of(c, spid)) {
                    return Some(found);
                }
                if let Some(found) = named(g, spid) {
                    return Some(found);
                }
                continue;
            }
            p::GroupShapeChoiceChoice::ContentPart(_)
            | p::GroupShapeChoiceChoice::ContentPart14(_) => None,
        };
        if let Some(found) = props.and_then(|c| name_of(c, spid)) {
            return Some(found);
        }
    }
    None
}

/// The name of the shape `props` describes when it is the shape `spid`.
fn name_of(props: &a::NonVisualDrawingProps, spid: &str) -> Option<String> {
    if props.id.map(|id| id.to_string()).as_deref() != Some(spid) {
        return None;
    }
    props
        .name
        .clone()
        .filter(|n| !n.is_empty())
        .or_else(|| props.descr.clone().filter(|d| !d.is_empty()))
}

/// The whole ms from egui's input time `then` to `now`, to the nearest.
fn waited(then: f64, now: f64) -> u32 {
    ((now - then).max(0.0) * 1000.0)
        .round()
        .min(f64::from(u32::MAX)) as u32
}

/// When `next` says the show changes, in ms after `t` into the step.
fn after(next: NextChange, t: u32) -> Option<u32> {
    match next {
        NextChange::Moving => Some(0),
        NextChange::At(at) => Some(at.saturating_sub(t)),
        NextChange::Settled => None,
    }
}

/// The sooner of two waits; `None` waits for nothing.
fn sooner(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, None) => a,
        (None, b) => b,
    }
}

#[cfg(test)]
mod tests {
    use typecore_model::relationship::{RelKind, RelTarget, Relationship};
    use typecore_ooxml::read_fragment;

    use super::*;
    use crate::test_decks::{deck, deck_with};

    /// Four slides, `a` to `d`; show 0 plays `c` and `a`, show 1 nothing.
    fn four() -> Deck {
        deck(
            r#"    <Slide layout="l" key="a" />
    <Slide layout="l" key="b" />
    <Slide layout="l" key="c" />
    <Slide layout="l" key="d" />
    <CustomShow name="C" slides={["c", "a"]} />
    <CustomShow name="Empty" slides={[]} />"#,
        )
    }

    /// The slides a show plays, clicking until it ends (at most 10 moves).
    fn played(deck: &Deck, mut playback: Playback) -> Vec<Option<usize>> {
        let mut out = vec![playback.slide()];
        for _ in 0..10 {
            if playback.slide().is_none() {
                break;
            }
            playback.input(deck, Input::Click, None);
            out.push(playback.slide());
        }
        out
    }

    #[test]
    fn a_custom_show_plays_its_slides_from_its_first_then_ends() {
        let d = four();
        let show = Playback::custom(&d, 0, true, false, 0);
        assert_eq!(played(&d, show), [Some(2), Some(0), None]);
        // The show of the deck is not changed by it.
        let whole = Playback::new(&d, 0, true, false, 0);
        assert_eq!(whole.slide(), Some(0));
    }

    /// An edit to a custom show alone marks no slide; the show reads the custom shows again.
    #[test]
    fn a_custom_show_edited_during_a_show_is_read_again() {
        let d = four();
        let mut show = Playback::new(&d, 0, true, false, 0);
        assert_eq!(show.plan.custom_show(0), Some(&[2, 0][..]));
        let edited = deck(
            r#"    <Slide layout="l" key="a" />
    <Slide layout="l" key="b" />
    <Slide layout="l" key="c" />
    <Slide layout="l" key="d" />
    <CustomShow name="C" slides={["d", "b", "a"]} />
    <CustomShow name="Empty" slides={[]} />"#,
        );
        show.edited(&edited, &PartChanges::default());
        assert_eq!(show.plan.custom_show(0), Some(&[3, 1, 0][..]));
    }

    #[test]
    fn an_empty_show_or_one_the_deck_lacks_stands_on_the_end() {
        let d = four();
        assert_eq!(Playback::custom(&d, 1, true, false, 0).slide(), None);
        assert_eq!(Playback::custom(&d, 7, true, false, 0).slide(), None);
    }

    #[test]
    fn a_show_reads_every_timeline_for_its_own_seed_after_an_edit_too() {
        let d = four();
        let mut show = Playback::new(&d, 0, true, false, 7);
        let seeded = |show: &mut Playback, deck: &Deck| {
            show.timelines.get(deck, 0).ok().map(|t| (*t).clone())
        };
        let read = SlideTimeline::read(&d, 0).ok().map(|t| t.with_seed(7));
        assert!(read.is_some());
        assert_eq!(seeded(&mut show, &d), read, "the show's seed, not 0");
        assert_ne!(
            seeded(&mut show, &d),
            SlideTimeline::read(&d, 0).ok(),
            "seed 0 draws other values"
        );
        show.edited(&d, &PartChanges::everything());
        assert_eq!(seeded(&mut show, &d), read, "an edit keeps the show's seed");
    }

    /// The frame a transition comes on in may take longer than the transition: none of it passes.
    #[test]
    fn a_transition_plays_whole_however_long_its_first_frame_takes() {
        let d = deck(
            r#"    <Slide layout="l" key="a" />
    <Slide layout="l" key="b" transition={{ fade: true, spd: "slow" }} />"#,
        );
        let mut show = Playback::new(&d, 0, false, false, 0);
        show.tick(&d, 0.0);
        show.input(&d, Input::Click, Some(0.0));
        let at = |show: &Playback| match show.position() {
            Position::Transition { t, .. } => Some(*t),
            _ => None,
        };
        assert_eq!(at(&show), Some(0), "the click begins it");
        show.change_drawn();
        show.drawn_anew();
        show.tick(&d, 0.0);
        assert_eq!(at(&show), Some(0), "the same frame, drawn in another pass");
        show.tick(&d, 3.0);
        assert_eq!(at(&show), Some(17), "a frame after 3 s of drawing");
        assert_eq!(show.show_ms(), 17, "the media beside it wait as long");
        show.tick(&d, 3.1);
        assert_eq!(at(&show), Some(117), "then as time passes");
        assert_eq!(show.show_ms(), 117);
    }

    /// A machine or a page that stands still inside a transition skips none of it: the frame after
    /// 400 ms shows the middle of a transition of 500 ms, and the time the slide stands for begins
    /// when the transition is over.
    #[test]
    fn a_pause_inside_a_transition_skips_none_of_it() {
        let d = deck(
            r#"    <Slide layout="l" key="a" />
    <Slide layout="l" key="b" transition={{ fade: true, spd: "fast", advTm: "1000" }} />
    <Slide layout="l" key="c" />"#,
        );
        let mut show = Playback::new(&d, 0, false, false, 0);
        show.tick(&d, 0.0);
        show.input(&d, Input::Click, Some(0.0));
        show.change_drawn();
        let at = |show: &Playback| match show.position() {
            Position::Transition { t, .. } => Some(*t),
            _ => None,
        };
        show.tick(&d, 0.1);
        show.tick(&d, 0.2);
        assert_eq!(at(&show), Some(200));
        show.tick(&d, 0.6);
        assert_eq!(at(&show), Some(300), "after a pause of 400 ms");
        assert_eq!(show.show_ms(), 300, "the pause is no time of the show");
        show.tick(&d, 0.7);
        assert_eq!(at(&show), Some(400), "then as time passes");
        show.tick(&d, 0.8);
        assert_eq!((at(&show), show.slide()), (None, Some(1)), "it is over");
        // A pause while the slide stands counts whole.
        show.tick(&d, 1.7);
        assert_eq!(show.slide(), Some(1), "seen for 0.9 s");
        show.tick(&d, 1.9);
        assert_eq!(show.slide(), Some(2), "seen for its second");
    }

    /// A slide the show moves on from after a time set for it stands that long on the screen,
    /// what it took to draw not counted.
    #[test]
    fn a_slide_stands_its_time_from_when_it_is_drawn() {
        let d = deck(
            r#"    <Slide layout="l" key="a" transition={{ advTm: "1000" }} />
    <Slide layout="l" key="b" />"#,
        );
        let mut show = Playback::new(&d, 0, true, false, 0);
        show.tick(&d, 0.0);
        show.drawn_anew();
        show.tick(&d, 3.0);
        show.tick(&d, 3.9);
        assert_eq!(show.slide(), Some(0), "seen for 0.9 s");
        show.tick(&d, 4.0);
        assert_eq!(show.slide(), Some(1), "seen for 1 s");
    }

    /// A slide whose white button (spid 2) starts a trigger sequence showing the black box
    /// (spid 3), and whose recorded event list clicks the button 1000 ms into the slide, as
    /// testing/powerpoint-probes/recorded-triggers writes it.
    const RECORDED_TRIGGER: &str = r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="Button"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1016000" y="2540000"/><a:ext cx="2540000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp><p:sp><p:nvSpPr><p:cNvPr id="3" name="Box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="7620000" y="2540000"/><a:ext cx="2540000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr><p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt spid="2"/></p:tgtEl></p:cond></p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="3"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing><p:extLst><p:ext uri="{E180D4A7-C9FB-4DFB-919C-405C955672EB}"><p14:showEvtLst><p14:triggerEvt type="onClick" time="1000" objId="2"/></p14:showEvtLst></p:ext></p:extLst></p:sld>"#;

    /// [`four`], its first slide [`RECORDED_TRIGGER`].
    fn recorded_trigger() -> Deck {
        let mut d = four();
        let slide = read_fragment::<p::Slide>(RECORDED_TRIGGER.as_bytes());
        Arc::make_mut(&mut d.slides[0]).slide = slide.expect("the slide reads");
        d
    }

    /// The slide of [`recorded_trigger`], the effect its trigger plays lasting `ms` or until the
    /// show's next click.
    fn until_the_next_click(ms: u32) -> Deck {
        let plays =
            r#"<p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst>"#;
        let waits = format!(
            r#"{}<p:endCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst>"#,
            plays.replace(r#"dur="1""#, &format!(r#"dur="{ms}""#))
        );
        assert!(RECORDED_TRIGGER.contains(plays));
        let mut d = four();
        let slide = read_fragment::<p::Slide>(RECORDED_TRIGGER.replace(plays, &waits).as_bytes());
        Arc::make_mut(&mut d.slides[0]).slide = slide.expect("the slide reads");
        d
    }

    /// The plan is asked for the timing it has read, not the deck for another reading of it: given
    /// a deck whose slide plays longer than the one the show was made from, the timeline keeps the
    /// time of the show's.
    #[test]
    fn a_slide_is_drawn_from_the_reading_the_show_plays_it_by() {
        let shown = until_the_next_click(1000);
        let longer = until_the_next_click(3000);
        let read = |deck: &Deck| SlideTimeline::read(deck, 0).expect("the slide reads");
        assert_ne!(read(&shown), read(&longer));
        let mut show = Playback::new(&shown, 0, true, false, 0);
        // The show holds what it opened with; it is asked for the slide anew.
        show.timelines.invalidate(&shown.slides[0].key);
        let drawn = show.timeline(&longer, 0).expect("the slide reads");
        assert_eq!(*drawn, read(&shown));
    }

    #[test]
    fn a_recorded_click_on_a_trigger_shape_plays_its_sequence_at_its_time() {
        let d = recorded_trigger();
        let mut show = Playback::new(&d, 0, true, false, 0);
        show.tick(&d, 0.0);
        show.tick(&d, 0.6);
        assert!(show.played_triggers().is_empty(), "not before 1000 ms");
        assert_eq!(
            show.wait(&d),
            Some(400),
            "the show wakes for the recorded click"
        );
        show.tick(&d, 1.25);
        assert_eq!(
            show.played_triggers(),
            [TriggerAt {
                sequence: 0,
                click: 0,
                t: 250
            }],
            "started at its recorded time, 250 ms ago"
        );
        assert_eq!(
            show.slide(),
            Some(0),
            "the click on the shape does not step the show"
        );
    }

    /// A slide holding a sound object (spid 4, `ppt/media/tone.wav`) that no effect plays, and
    /// whose recorded event list plays it at 1000 ms.
    const RECORDED_PLAY: &str = r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:pic><p:nvPicPr><p:cNvPr id="4" name="Tone"/><p:cNvPicPr/><p:nvPr><a:audioFile r:link="rIdA"/><p:extLst><p:ext uri="{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}"><p14:media r:embed="rIdM"/></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill/><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="812800" cy="812800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr><p:extLst><p:ext uri="{E180D4A7-C9FB-4DFB-919C-405C955672EB}"><p14:showEvtLst><p14:playEvt time="1000" objId="4"/></p14:showEvtLst></p:ext></p:extLst></p:sld>"#;

    /// [`four`], its first slide [`RECORDED_PLAY`].
    fn recorded_play() -> Deck {
        let mut d = four();
        let slide = Arc::make_mut(&mut d.slides[0]);
        slide.slide = read_fragment::<p::Slide>(RECORDED_PLAY.as_bytes()).expect("the slide reads");
        for (id, kind) in [("rIdA", RelKind::Audio), ("rIdM", RelKind::Media)] {
            slide.rels.push(Relationship {
                id: id.into(),
                kind,
                target: RelTarget::Asset("ppt/media/tone.wav".into()),
            });
        }
        d
    }

    /// How many players `show` starts since it was asked last.
    fn starts(show: &mut Playback) -> usize {
        (show.media_commands().iter())
            .filter(|c| matches!(c, PlayerCommand::Start { .. }))
            .count()
    }

    #[test]
    fn a_recorded_media_event_plays_its_media_at_its_time() {
        let d = recorded_play();
        let mut show = Playback::new(&d, 0, true, false, 0);
        show.tick(&d, 0.0);
        show.tick(&d, 0.5);
        assert_eq!(starts(&mut show), 0, "not before 1000 ms");
        show.tick(&d, 1.1);
        assert_eq!(starts(&mut show), 1, "played at its recorded time");
    }

    /// The clicks and the media of a recording come at their times from when the slide is seen,
    /// both by one clock, however long its pictures take to draw.
    #[test]
    fn what_was_recorded_on_a_slide_comes_at_its_time_from_when_it_is_drawn() {
        let slow = |d: &Deck, until: f64| {
            let mut show = Playback::new(d, 0, true, false, 0);
            show.tick(d, 0.0);
            show.drawn_anew();
            show.tick(d, 3.0);
            show.tick(d, until);
            show
        };
        let clicked = recorded_trigger();
        assert!(slow(&clicked, 3.9).played_triggers().is_empty());
        let click = slow(&clicked, 4.0).played_triggers();
        assert_eq!(click.len(), 1, "seen for 1 s");
        let played = recorded_play();
        assert_eq!(starts(&mut slow(&played, 3.9)), 0);
        assert_eq!(starts(&mut slow(&played, 4.0)), 1, "seen for 1 s");
    }

    #[test]
    fn a_rehearsal_stays_on_a_slide_its_time_would_move_on_from() {
        let d = deck(
            r#"    <Slide layout="l" key="a" transition={{ advTm: "1000" }} />
    <Slide layout="l" key="b" />"#,
        );
        let timed = |ignored: bool| {
            let mut show = Playback::new(&d, 0, true, false, 0);
            if ignored {
                show.ignore_timings(&d);
            }
            for i in 0..40 {
                show.tick(&d, f64::from(i) * 0.1);
            }
            show.slide()
        };
        assert_eq!(timed(false), Some(1), "the slide's time moves the show on");
        assert_eq!(timed(true), Some(0), "a rehearsal waits for a click");
    }

    #[test]
    fn a_paused_show_waits_out_the_pause_and_goes_on_from_where_it_stood() {
        let d = deck(
            r#"    <Slide layout="l" key="a" transition={{ advTm: "1000" }} />
    <Slide layout="l" key="b" />"#,
        );
        let mut show = Playback::new(&d, 0, true, false, 0);
        show.tick(&d, 0.0);
        show.tick(&d, 0.6);
        show.set_paused(true);
        assert!(show.is_paused());
        for i in 1..=50 {
            show.tick(&d, 0.6 + f64::from(i) * 0.1);
        }
        assert_eq!(show.slide(), Some(0), "the paused clock stands");
        assert_eq!(show.show_ms(), 600);
        assert_eq!(show.wait(&d), None, "nothing is due while paused");
        show.set_paused(false);
        show.tick(&d, 5.9);
        assert_eq!(show.slide(), Some(0), "0.3 s of the slide's time is left");
        show.tick(&d, 6.0);
        assert_eq!(show.slide(), Some(1));
    }

    /// The bytes of a WAVE file of no samples, which the deck's narration names.
    const SILENT_WAVE: &[u8] = b"RIFF\x24\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x80\xbb\x00\x00\x00\x77\x01\x00\x02\x00\x10\x00data\x00\x00\x00\x00";

    /// A picture of one clear pixel: the narration's icon.
    const PIXEL: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\x0b\x49\x44\x41\x54\x78\x9c\x63\x60\x00\x02\x00\x00\x05\x00\x01\x7a\x5e\xab\x3f\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

    /// An ink action file of a recording's two strokes: one drawn from 1.5 s to 1.9 s, a point
    /// every 200 ms, and one from 3 s to 3.1 s.
    const STROKES: &[u8] = br##"<iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" lengthUnit="cm" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" units="cm"/><inkml:channel name="Y" type="integer" units="cm"/><inkml:channel name="T" type="integer" units="dev"/></inkml:traceFormat><inkml:channelProperties><inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/><inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/><inkml:channelProperty channel="T" name="resolution" value="1" units="1/dev"/></inkml:channelProperties></inkml:inkSource></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.05" units="cm"/><inkml:brushProperty name="height" value="0.05" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions><iact:action type="add" startTime="1500"><iact:actionData><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML" contextRef="#ctx0" brushRef="#br0">0 0 0, 2000 0 200, 4000 2000 400</inkml:trace></iact:actionData></iact:action><iact:action type="add" startTime="3000"><iact:actionData><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML" contextRef="#ctx0" brushRef="#br0">0 2000 0, 4000 0 100</inkml:trace></iact:actionData></iact:action></iact:actions>"##;

    #[test]
    fn a_playback_of_a_recording_that_ends_stops_its_narration_and_starts_nothing() {
        let d = deck_with(
            r#"    <Slide layout="l" key="a">
      <Narration src="media/narration/a.wav" recorded={5} />
    </Slide>"#,
            &[
                ("media/narration/a.wav", SILENT_WAVE),
                ("media/narration/icon.png", PIXEL),
            ],
        );
        let started = |show: &mut Playback| -> Vec<PlayerId> {
            show.media_commands()
                .into_iter()
                .filter_map(|command| match command {
                    PlayerCommand::Start { id, .. } => Some(id),
                    _ => None,
                })
                .collect()
        };
        // A show a host records over: on clicks alone, no narration heard.
        let mut show = Playback::new(&d, 0, true, false, 0);
        show.ignore_timings(&d);
        show.leave_narrations();
        show.tick(&d, 0.0);
        show.tick(&d, 0.5);
        assert!(started(&mut show).is_empty(), "nothing plays over a take");
        // What it recorded plays back from the slide's start.
        show.play_recorded(&d, true);
        show.input(&d, Input::Go(0), None);
        show.tick(&d, 0.6);
        let narration = started(&mut show);
        assert_eq!(narration.len(), 1, "the slide's narration");
        show.tick(&d, 0.7);
        show.play_recorded(&d, false);
        assert_eq!(show.stopped_media(), narration);
        show.tick(&d, 0.8);
        assert!(show.media_commands().is_empty(), "nothing plays after");
    }

    #[test]
    fn a_recordings_strokes_are_drawn_along_their_times_while_the_show_plays_them() {
        let d = deck_with(
            r#"    <Slide layout="l" key="a" />
    <Slide layout="l" key="b">
      <Narration src="media/narration/b.wav" recorded={5} ink={{ src: "media/narration/b-ink.xml", frame: { x: "1cm", y: "1cm", width: "4cm", height: "2cm" } }} />
    </Slide>"#,
            &[
                ("media/narration/b.wav", SILENT_WAVE),
                ("media/narration/b-ink.xml", STROKES),
                ("media/narration/icon.png", PIXEL),
            ],
        );
        // How many parts of the slide shown are drawn along their times, and whether every
        // stroke of them stands whole.
        let ink = |show: &mut Playback| match show.drawn(&d) {
            Drawn::Step { timeline, at, .. } => (
                timeline.recorded_keys().count(),
                timeline.strokes_whole(&at),
            ),
            other => panic!("not on a step: {other:?}"),
        };
        let mut show = Playback::new(&d, 1, true, false, 0);
        show.tick(&d, 0.0);
        assert_eq!(ink(&mut show), (1, false), "no stroke at the start");
        assert!(
            show.wait(&d).is_some_and(|due| due <= 1500),
            "a frame at the first stroke"
        );
        show.tick(&d, 1.6);
        assert_eq!(ink(&mut show), (1, false), "the first stroke under way");
        assert!(
            show.wait(&d).is_some_and(|due| due <= 100),
            "a frame at the stroke's next point"
        );
        show.tick(&d, 2.0);
        assert!(
            show.wait(&d).is_some_and(|due| due <= 1000),
            "a frame at the second stroke"
        );
        show.tick(&d, 3.1);
        assert_eq!(ink(&mut show), (1, true), "both strokes drawn");
        // An edit drops the slide's timeline, which is read again with its strokes.
        show.edited(&d, &PartChanges::everything());
        assert_eq!(ink(&mut show), (1, true));
        // A show on clicks alone draws the slide's ink as it stands.
        show.ignore_timings(&d);
        assert_eq!(ink(&mut show), (0, true));

        // From the slide before, a press shows the slide with no stroke yet, and the presenter
        // view previews it with all of them.
        let mut show = Playback::new(&d, 0, true, false, 0);
        show.tick(&d, 0.0);
        let recorded = |drawn: &Drawn| match drawn {
            Drawn::Step { index, at, .. } => Some((*index, at.recorded)),
            _ => None,
        };
        let ahead = show.ahead(&d);
        assert_eq!(ahead.iter().filter_map(recorded).next(), Some((1, Some(0))));
        assert_eq!(recorded(&show.preview(&d)), Some((1, None)));
    }

    #[test]
    fn a_recorded_laser_trace_plays_with_the_recorded_times_alone() {
        // A slide px is 12700 EMU: the slide is 960 by 540 px.
        let d = deck_with(
            r#"    <Slide layout="l" key="a">
      <Narration src="media/narration/a.wav" recorded={5} laser={[[{ at: 0.5, x: 1270000, y: 2540000 }, { at: 1, x: 2540000, y: 2540000 }, { at: 2, x: 0, y: 0 }]]} />
    </Slide>"#,
            &[
                ("media/narration/a.wav", SILENT_WAVE),
                ("media/narration/icon.png", PIXEL),
            ],
        );
        let mut show = Playback::new(&d, 0, true, false, 0);
        show.tick(&d, 0.0);
        assert_eq!(show.recorded_laser(&d), None, "before the trace");
        assert!(
            show.wait(&d).is_some_and(|due| due <= 500),
            "a frame is due by the trace's first point"
        );
        show.tick(&d, 0.6);
        let (x, y) = show.recorded_laser(&d).expect("the dot shows");
        assert!((x - 100.0 / 540.0).abs() < 1e-4 && (y - 200.0 / 540.0).abs() < 1e-4);
        show.tick(&d, 1.2);
        let (x, _) = show.recorded_laser(&d).expect("the dot moved");
        assert!((x - 200.0 / 540.0).abs() < 1e-4);
        show.tick(&d, 2.1);
        assert_eq!(show.recorded_laser(&d), None, "the trace ended");
        // A show that leaves the recorded times aside draws no trace.
        let mut clicks = Playback::new(&d, 0, true, false, 0);
        clicks.ignore_timings(&d);
        clicks.tick(&d, 0.0);
        clicks.tick(&d, 0.6);
        assert_eq!(clicks.recorded_laser(&d), None);
    }
}
