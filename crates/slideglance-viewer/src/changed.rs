//! 「방금 바뀜」 (viewer.md 「상태와 문구」 바깥에서 바뀜): the slides a build from outside
//! changed carry the badge in the slide list for a few seconds, and 「바뀐 슬라이드로 이동」 opens
//! one the user is not looking at.
//!
//! Bound: one entry for each slide the last builds changed, each released when its time
//! passes or when another presentation opens.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use egui::Context;
use slideglance_model::deck::Deck;

use crate::Viewer;

/// How long a slide carries 「방금 바뀜」, in seconds of egui's input time: as long as the bar
/// that says the presentation was shown again stays.
pub(crate) const CHANGED_SECONDS: f64 = 3.0;

/// The slides that just changed, by key, each with the input time its badge goes; `None` until
/// the first frame that draws it.
#[derive(Debug, Default)]
pub(crate) struct ChangedMarks {
    slides: BTreeMap<String, Option<f64>>,
}

impl ChangedMarks {
    /// Whether the slide keyed `key` carries the badge.
    pub(crate) fn holds(&self, key: &str) -> bool {
        self.slides.contains_key(key)
    }

    /// The keys of the slides that carry it.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.slides.keys().map(String::as_str)
    }

    /// Lets every badge go.
    pub(crate) fn clear(&mut self) {
        self.slides.clear();
    }

    /// Marks the slides of `deck` that `changed` names.
    fn mark(&mut self, deck: &Deck, changed: &BTreeSet<String>) {
        for slide in &deck.slides {
            if changed.contains(&slide.key) {
                self.slides.insert(slide.key.clone(), None);
            }
        }
        self.slides
            .retain(|key, _| deck.slides.iter().any(|s| &s.key == key));
    }

    /// Starts the badges' time on their first frame at `now` and lets go of the ones whose time
    /// passed, asking `ctx` for the frame that lets the next one go.
    pub(crate) fn follow(&mut self, now: f64, ctx: &Context) {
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

impl Viewer {
    /// The keys of the slides that carry 「방금 바뀜」 now.
    #[must_use]
    pub fn just_changed(&self) -> Vec<String> {
        self.changed.keys().map(str::to_owned).collect()
    }

    /// After a build from outside that changed `changed` (not every slide): marks them
    /// 「방금 바뀜」 when the settings mark changed slides, and opens the first of them when the
    /// settings follow changes, the slide shown did not change and no show runs.
    pub(crate) fn note_changes(&mut self, all: bool, changed: &BTreeSet<String>) {
        if all {
            return;
        }
        let Some(deck) = self.deck_arc() else {
            return;
        };
        if self.settings.mark_changed {
            self.changed.mark(&deck, changed);
        }
        let shown_changed = deck
            .slides
            .get(self.deck_view.slide)
            .is_some_and(|s| changed.contains(&s.key));
        if self.settings.follow_changes
            && !self.view.is_show()
            && !shown_changed
            && let Some(i) = deck.slides.iter().position(|s| changed.contains(&s.key))
        {
            self.go_to(i);
        }
    }
}
