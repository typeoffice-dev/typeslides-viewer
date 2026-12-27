//! The presentation's part of the fonts report: folded from the build shown and the slide cache.

use std::sync::Arc;

use typecore_app::font_report::FontReport;
use typecore_font::DocumentFontUse;
use typecore_panels::shown::Shown;
use typeslides_canvas::SlideCache;
use typeslides_panels::SlidesShownOf;

/// Folds `report` again from `shown` and `cache` when either moved since it was last folded;
/// with nothing shown it is empty.
pub(crate) fn refresh_font_report(
    report: &mut FontReport,
    shown: Option<&Shown>,
    cache: &SlideCache,
) {
    let built = shown.and_then(|s| s.built().map(|b| (s, &b.deck)));
    // A build's deck is shared, never copied, so a new build is a new address while the old one
    // is still held.
    let seen = built.map(|(_, deck)| (Arc::as_ptr(deck) as usize, cache.fonts_changes()));
    let Some((shown, deck)) = built else {
        report.refresh(seen, DocumentFontUse::default, || &[]);
        return;
    };
    report.refresh(
        seen,
        || DocumentFontUse::of(cache.fonts(deck), &[]),
        || shown.unread_faces(),
    );
}
