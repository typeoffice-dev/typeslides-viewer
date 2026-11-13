//! 「방금 바뀜」 (viewer.md 「상태와 문구」 바깥에서 바뀜): the slides a build from outside
//! changed carry the badge in the slide list (`slideglance_panels::ChangedMarks`), and
//! 「바뀐 슬라이드로 이동」 opens one the user is not looking at.

use std::collections::BTreeSet;

use crate::Viewer;

impl Viewer {
    /// The keys of the slides that carry 「방금 바뀜」 now.
    #[must_use]
    pub fn just_changed(&self) -> Vec<String> {
        self.deck_view.changed.keys().map(str::to_owned).collect()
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
            self.deck_view.changed.mark(&deck, changed);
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
