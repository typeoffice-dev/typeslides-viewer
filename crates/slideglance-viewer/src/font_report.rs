//! The presentation's part of `font_report`: the report folded from the build shown and the
//! slide cache.

use slideglance_canvas::SlideCache;
use slideglance_font::DocumentFontUse;
use slideglance_model::deck::Deck;
use slideglance_panels::SlidesShownOf;
use std::sync::Arc;
use typecore_app::font_report::FontReport;
use typecore_app::font_report::UnreadFont;
use typecore_doc::UnreadFace;
use typecore_panels::shown::Shown;

/// Folds `report` again from `shown` and `cache` when either moved since it was last folded;
/// with nothing shown it is empty.
pub(crate) fn refresh_font_report(
    report: &mut FontReport,
    shown: Option<&Shown>,
    cache: &SlideCache,
) {
    let Some((shown, built)) = shown.and_then(|s| s.built().map(|b| (s, b))) else {
        if report.seen.is_some() {
            *report = FontReport::default();
        }
        return;
    };
    let seen = (deck_address(&built.deck), cache.fonts_changes());
    if report.seen == Some(seen) {
        return;
    }
    report.seen = Some(seen);
    let used = DocumentFontUse::of(cache.fonts(&built.deck), &[]);
    report.substituted = used.substituted;
    report.installed = used.installed;
    report.unread = unread_fonts(shown.unread_faces());
}

/// The address of `deck`: a build's deck is shared, never copied, so a new build is a new
/// address while the old one is still held.
fn deck_address(deck: &Arc<Deck>) -> usize {
    Arc::as_ptr(deck) as usize
}

/// The fonts of `faces` once each by name and reason, in the order first listed.
fn unread_fonts(faces: &[UnreadFace]) -> Vec<UnreadFont> {
    let mut out: Vec<UnreadFont> = Vec::new();
    for face in faces {
        let font = UnreadFont {
            name: face.typeface.clone().unwrap_or_else(|| face.source.clone()),
            reason: face.reason,
        };
        if !out.contains(&font) {
            out.push(font);
        }
    }
    out
}
