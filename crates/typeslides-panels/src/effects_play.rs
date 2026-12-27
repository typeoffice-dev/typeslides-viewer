//! A slide's effects played on the canvas of a pane's app (「모두 재생」, 「재생 시작」, 「자동 미리
//! 보기」): where the play stands in the slide's own timeline, moved by the time of the frames.
//!
//! One edit: none. A play reads the timeline of the one slide once, as it starts; the app ends it
//! when a build replaces the slide.
//!
//! Bound: one timeline.

use std::sync::Arc;

use typeslides_model::deck::Deck;
use typeslides_model::effects::{EffectRow, Trigger};
use typeslides_playback::{At, NextChange, PlaybackError, SlideTimeline, TriggerAt, TriggerEvent};

/// A play of a slide's effects: each click after the one before it has settled.
#[derive(Debug)]
pub struct EffectsPlay {
    timeline: Arc<SlideTimeline>,
    at: At,
    /// Whether the play ends with the click it began with.
    alone: bool,
    last: Option<f64>,
    carry: f64,
}

impl EffectsPlay {
    /// The effects of the slide at `slide` of `deck` from the click that starts `from`, or from
    /// the slide's start: the clicks of the slide's own sequence, or those of the sequence a
    /// trigger starts, over the slide as it is drawn without the effects of the others.
    ///
    /// # Errors
    ///
    /// [`PlaybackError`] when the deck has no such slide.
    pub fn read(
        deck: &Deck,
        slide: usize,
        from: Option<&EffectRow>,
    ) -> Result<Self, PlaybackError> {
        let triggered = from.filter(|row| row.trigger.is_some());
        let alone = match triggered.and_then(|row| row.node) {
            Some(node) => SlideTimeline::sequence_alone(deck, slide, node)?,
            None => None,
        };
        let timeline = match alone {
            Some(timeline) => timeline,
            None => SlideTimeline::read(deck, slide)?,
        };
        Ok(Self::new(timeline, from))
    }

    fn new(timeline: SlideTimeline, from: Option<&EffectRow>) -> Self {
        let at = from.map_or_else(At::default, |row| began_with(&timeline, row));
        EffectsPlay {
            timeline: Arc::new(timeline),
            at,
            alone: false,
            last: None,
            carry: 0.0,
        }
    }

    /// The one effect of `timeline`, which its first click starts
    /// ([`SlideTimeline::effect_alone`]).
    #[must_use]
    pub fn alone(timeline: SlideTimeline) -> Self {
        EffectsPlay {
            at: At::step(1, 0),
            alone: true,
            ..Self::new(timeline, None)
        }
    }

    /// Whether one effect plays alone.
    #[must_use]
    pub fn is_alone(&self) -> bool {
        self.alone
    }

    /// The timeline and where the play stands, for the canvas to draw.
    #[must_use]
    pub fn drawn(&self) -> (Arc<SlideTimeline>, At) {
        (Arc::clone(&self.timeline), self.at.clone())
    }

    /// Moves to the frame's time `now`, in seconds; false once the last click has settled.
    pub fn tick(&mut self, now: f64) -> bool {
        let Some(last) = self.last.replace(now) else {
            return true;
        };
        let passed = (now - last).max(0.0) * 1000.0 + self.carry;
        let whole = passed.round().clamp(0.0, f64::from(u32::MAX));
        self.carry = passed - whole;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the time is clamped to the range of u32"
        )]
        let ms = whole as u32;
        let t = match self.at.triggers.last_mut() {
            Some(played) => &mut played.t,
            None => &mut self.at.t,
        };
        *t = t.saturating_add(ms);
        while self.timeline.next_change(&self.at) == NextChange::Settled {
            if self.alone || !self.go_on() {
                return false;
            }
        }
        true
    }

    /// Goes on with the next click of what plays; false after the last.
    fn go_on(&mut self) -> bool {
        let (click, clicks, t) = match self.at.triggers.last_mut() {
            Some(played) => {
                let clicks = self.timeline.trigger_clicks(played.sequence);
                (&mut played.click, clicks.unwrap_or(0), &mut played.t)
            }
            None => (&mut self.at.step, self.timeline.steps(), &mut self.at.t),
        };
        if *click + 1 >= clicks {
            return false;
        }
        *click += 1;
        *t = 0;
        true
    }
}

/// Where `timeline` stands as the click that starts `row` comes; the slide's start when it has no
/// sequence the trigger of `row` starts.
fn began_with(timeline: &SlideTimeline, row: &EffectRow) -> At {
    let step = row.step as usize;
    let Some(trigger) = &row.trigger else {
        return At::step(step, 0);
    };
    let shapes = timeline.trigger_shapes();
    let events = timeline.trigger_events();
    let mut sequences = shapes.iter().zip(events);
    let Some(sequence) = sequences.position(|(shape, event)| starts(trigger, shape, event)) else {
        return At::default();
    };
    At {
        t: timeline.step_end(0).unwrap_or(0),
        triggers: vec![TriggerAt {
            sequence,
            click: step.saturating_sub(1),
            t: 0,
        }],
        ..At::default()
    }
}

/// Whether `trigger` is the event `event` on `shape`.
fn starts(trigger: &Trigger, shape: &str, event: &TriggerEvent) -> bool {
    trigger.spid() == shape
        && match (trigger, event) {
            (Trigger::Bookmark { name, .. }, TriggerEvent::MediaBookmark(mark)) => name == mark,
            (Trigger::Bookmark { .. }, _) | (Trigger::Click(_), TriggerEvent::MediaBookmark(_)) => {
                false
            }
            (Trigger::Click(_), _) => true,
        }
}

#[cfg(test)]
mod tests {
    use typeslides_model::effects::Trigger;
    use typeslides_playback::TriggerEvent;

    use super::starts;

    #[test]
    fn a_trigger_starts_the_sequence_of_its_own_event_on_its_own_shape() {
        let click = Trigger::Click("4".into());
        let mark = |name: &str| Trigger::Bookmark {
            spid: "4".into(),
            name: name.into(),
        };
        let here = TriggerEvent::MediaBookmark("Here".into());
        assert!(starts(&click, "4", &TriggerEvent::Click));
        assert!(!starts(&click, "5", &TriggerEvent::Click));
        assert!(!starts(&click, "4", &here));
        assert!(starts(&mark("Here"), "4", &here));
        assert!(!starts(&mark("There"), "4", &here));
        assert!(!starts(&mark("Here"), "4", &TriggerEvent::Click));
    }
}
