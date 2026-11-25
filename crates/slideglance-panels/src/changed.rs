//! 「방금 바뀜」 (viewer.md 「상태와 문구」 바깥에서 바뀜): the slides a build from outside
//! changed carry the badge in the slide list for a few seconds.
//!
//! Bound: one entry for each slide the last builds changed, each released when its time
//! passes or when another presentation opens.

use std::collections::BTreeMap;
use std::time::Duration;

use egui::Context;
use slideglance_model::deck::Deck;
use slideglance_registry::kinds::SLIDE;
use slideglance_registry::part::PartChanges;

/// How long a slide carries 「방금 바뀜」, in seconds of egui's input time: as long as the bar
/// that says the presentation was shown again stays.
pub const CHANGED_SECONDS: f64 = 3.0;

/// The slides that just changed, by key, each with the input time its badge goes; `None` until
/// the first frame that draws it.
#[derive(Debug, Default)]
pub struct ChangedMarks {
    slides: BTreeMap<String, Option<f64>>,
}

impl ChangedMarks {
    /// Whether the slide keyed `key` carries the badge.
    #[must_use]
    pub fn holds(&self, key: &str) -> bool {
        self.slides.contains_key(key)
    }

    /// The keys of the slides that carry it.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.slides.keys().map(String::as_str)
    }

    /// Lets every badge go.
    pub fn clear(&mut self) {
        self.slides.clear();
    }

    /// Marks the slides of `deck` that `changes` names, and lets go of the marks of slides the
    /// deck no longer holds.
    pub fn mark(&mut self, deck: &Deck, changes: &PartChanges) {
        for slide in &deck.slides {
            if changes.contains(SLIDE, &slide.key) {
                self.slides.insert(slide.key.clone(), None);
            }
        }
        self.slides
            .retain(|key, _| deck.slides.iter().any(|s| &s.key == key));
    }

    /// Starts the badges' time on their first frame at `now` and lets go of the ones whose time
    /// passed, asking `ctx` for the frame that lets the next one go.
    pub fn follow(&mut self, now: f64, ctx: &Context) {
        for until in self.slides.values_mut() {
            until.get_or_insert(now + CHANGED_SECONDS);
        }
        self.slides
            .retain(|_, until| until.is_some_and(|u| u > now));
        let next = self.slides.values().flatten().copied().reduce(f64::min);
        if let Some(next) = next {
            ctx.request_repaint_after(Duration::from_secs_f64((next - now).max(0.0)));
        }
    }
}
