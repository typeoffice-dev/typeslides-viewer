//! 「방금 바뀜」 (viewer.md 「상태와 문구」 바깥에서 바뀜): the parts a build from outside changed
//! carry a badge in the app's list of them for a few seconds.
//!
//! Bound: one entry for each part the last builds changed, each released when its time passes or
//! when another document opens.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use egui::Context;
use typecore_registry::part::{PartChanges, PartKind};

/// How long a part carries 「방금 바뀜」, in seconds of egui's input time: as long as the bar that
/// says the document was shown again stays.
pub const CHANGED_SECONDS: f64 = 3.0;

/// The parts that just changed, by key, each with the input time its badge goes; `None` until the
/// first frame that draws it.
#[derive(Debug, Default)]
pub struct ChangedMarks {
    parts: BTreeMap<String, Option<f64>>,
}

impl ChangedMarks {
    /// Whether the part keyed `key` carries the badge.
    #[must_use]
    pub fn holds(&self, key: &str) -> bool {
        self.parts.contains_key(key)
    }

    /// The keys of the parts that carry it.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }

    /// Lets every badge go.
    pub fn clear(&mut self) {
        self.parts.clear();
    }

    /// Marks the parts of `kind` keyed `keys`, the document's in its order, that `changes` names,
    /// and lets go of the marks of parts the document no longer holds.
    pub fn mark<'k>(
        &mut self,
        kind: PartKind,
        keys: impl IntoIterator<Item = &'k str>,
        changes: &PartChanges,
    ) {
        let held: BTreeSet<&str> = keys.into_iter().collect();
        for &key in &held {
            if changes.contains(kind, key) {
                self.parts.insert(key.to_owned(), None);
            }
        }
        self.parts.retain(|key, _| held.contains(key.as_str()));
    }

    /// Starts the badges' time on their first frame at `now` and lets go of the ones whose time
    /// passed, asking `ctx` for the frame that lets the next one go.
    pub fn follow(&mut self, now: f64, ctx: &Context) {
        for until in self.parts.values_mut() {
            until.get_or_insert(now + CHANGED_SECONDS);
        }
        self.parts.retain(|_, until| until.is_some_and(|u| u > now));
        let next = self.parts.values().flatten().copied().reduce(f64::min);
        if let Some(next) = next {
            ctx.request_repaint_after(Duration::from_secs_f64((next - now).max(0.0)));
        }
    }
}
