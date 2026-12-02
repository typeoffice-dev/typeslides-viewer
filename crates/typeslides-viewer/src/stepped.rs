//! The presentation's part of `stepped`.

use crate::Viewer;
use typecore_app::stepped::SteppedCore;

impl Viewer {
    /// Wants the slide `index` (kept within the deck) built whole now, ahead of the rest of the
    /// presentation ([`SteppedCore::want_page`]). Answers whether the slide is built whole now.
    pub fn want_slide(&mut self, index: usize) -> bool {
        self.want_page(index)
    }

    /// Whether the slide `index` (kept within the deck) is built whole: always, once the rest of
    /// the presentation is built; before, only the slide shown first and those asked for since.
    #[must_use]
    pub fn slide_is_built(&self, index: usize) -> bool {
        self.page_is_built(index)
    }
}
