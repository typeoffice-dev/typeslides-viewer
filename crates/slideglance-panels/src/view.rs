//! The view state the panels of one window share (viewer.md 「공용 패널」 `DeckView`): the slide
//! shown and the window's one canvas state, whose slide pictures the centre slide, the previews
//! and the notes are drawn from. It holds no session: an app makes one for each presentation it
//! opens and lets it go when the presentation closes.
//!
//! One build reaches it once ([`DeckView::rebuilt`]): the canvas drops the slides the build
//! changed, and nothing else is made again.
//!
//! Bound: the canvas state's ([`slideglance_canvas::SlideCache`], the notes and played caches).

use slideglance_canvas::CanvasState;
use slideglance_session::PartChanges;

/// What the panels of one window share while a presentation is open.
#[derive(Default)]
pub struct DeckView {
    /// The slide shown, from 0. In a show, the slide the show stands on, or the last one it
    /// showed while it shows its end.
    pub slide: usize,
    /// The window's canvas: the slide pictures, the notes drawings and the played slides every
    /// view draws through, one bound and one invalidation for all of them.
    pub canvas: CanvasState,
}

impl DeckView {
    /// After a build that changed `changes`: the canvas drops the slides it changed, which every
    /// view then draws again from the new build. Whether the build changed a slide.
    pub fn rebuilt(&mut self, changes: &PartChanges) -> bool {
        let changed = !changes.is_empty();
        if changed {
            self.canvas.invalidate(changes.all, &changes.slides);
        }
        changed
    }
}
