//! The status bar of a presentation (viewer.md 「창 구성」 상태 표시줄, 「공용 패널」 패널과 답):
//! the shared bar ([`typecore_panels::status`]) with the values the presentation reads for its
//! cells, the slide position, the errors of files that never built and whether the slide is
//! fitted.
//!
//! What one edit does through the bar: the build that carries it changes the deck's slide count
//! or the errors only when the edit did, and the next frame reads them from [`Shown`]; nothing is
//! kept between frames.
//!
//! Bound: nothing is kept; the cells live for one frame.

use typecore_canvas::Zoom;
use typecore_l10n::{Args, ScreenText};
use typecore_look::widgets::WindowLayout;
use typecore_panels::PanelEnv;
use typecore_panels::status::{self, StatusAnswer, StatusCell, StatusValues};
use typecore_session::BuildState;

use crate::DeckView;
use crate::SlidesShownOf;
use crate::keys::VIEWER_SLIDE_POSITION;
use typecore_panels::shown::Shown;

/// The status bar at the bottom of `layout`: the cells of `left` at its left end and those of
/// `right` at its right end, both left to right; what the cells answered, in their order. The
/// app's cells borrow the app while the bar draws, so the app notes the generation the bar drew
/// ([`DeckView::drew`] with [`crate::Panel::StatusBar`]) once the bar answered.
pub fn status_bar<R>(
    layout: &mut WindowLayout<'_>,
    shown: Option<&Shown>,
    view: &DeckView,
    env: &PanelEnv<'_>,
    left: Vec<StatusCell<'_, R>>,
    right: Vec<StatusCell<'_, R>>,
) -> Vec<StatusAnswer<R>> {
    let values = StatusValues {
        position: position(shown, view, env),
        errors: shown.and_then(error_count),
        fitted: view.canvas.zoom == Zoom::Fit,
    };
    status::status_bar(layout, &values, env, left, right)
}

/// 「슬라이드 3/20」 while a deck is built: a presentation that did not build has none, and one
/// without slides stands at 「슬라이드 0/0」.
fn position(shown: Option<&Shown>, view: &DeckView, env: &PanelEnv<'_>) -> Option<ScreenText> {
    let built = shown.and_then(Shown::built)?;
    let count = built.deck.slides.len();
    let number = match count {
        0 => 0.0,
        _ => view.slide as f64 + 1.0,
    };
    Some(
        env.l10n.text_with(
            VIEWER_SLIDE_POSITION,
            &Args::new()
                .number("number", number)
                .number("count", count as f64),
        ),
    )
}

/// How many errors the slide area lists while the files have never built; `None` once they
/// have.
#[must_use]
pub fn error_count(shown: &Shown) -> Option<usize> {
    (shown.build() == BuildState::Failed && shown.built().is_none()).then(|| shown.errors().len())
}
