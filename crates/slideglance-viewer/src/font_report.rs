//! The fonts report behind the status bar's 「글꼴 대체 n」 and 「이 컴퓨터의 글꼴 n」 (viewer.md
//! 「상태와 문구」 글꼴): the families the slides drawn so far had drawn in another face, each with
//! its slides and the face drawn instead, the families they had drawn in a face installed on the
//! machine, each with its slides, and the fonts the presentation supplies that were not read,
//! each with why.
//!
//! The first two parts are read from what the drawings recorded ([`SlideCache::fonts`]): every slide
//! drawn since it last changed, whatever drawing was released since. The second is the
//! build's ([`Shown::unread_faces`]). The report is folded again only when either moved: a
//! new build or a slide drawn with another answer, so one edit, which drops the slides it
//! changed and draws them again, folds it once over the few rows each drawn slide keeps.
//!
//! Bound: one row per family and the face that drew it, one per family and the installed face
//! that drew it, and one per font the deck supplies.

use std::sync::Arc;

use slideglance_canvas::SlideCache;
use slideglance_font::{DocumentFontUse, InstalledFamily, SubstitutedFamily};
use slideglance_model::deck::Deck;
use typecore_doc::{UnreadFace, UnreadReason};
use typecore_l10n::{Args, Key, Localizer, ScreenText};
use typecore_look::widgets::{ReportRow, ReportSection};

use crate::keys::{
    VIEWER_FONTS_INSTALLED_HINT, VIEWER_FONTS_INSTALLED_ROW, VIEWER_FONTS_INSTALLED_TITLE,
    VIEWER_FONTS_NOT_DRAWN, VIEWER_FONTS_REPLACEMENT_ROW, VIEWER_FONTS_SLIDES,
    VIEWER_FONTS_SUBSTITUTED_HINT, VIEWER_FONTS_SUBSTITUTED_TITLE, VIEWER_FONTS_UNREAD_BARE,
    VIEWER_FONTS_UNREAD_COMPRESSED, VIEWER_FONTS_UNREAD_HINT, VIEWER_FONTS_UNREAD_MALFORMED,
    VIEWER_FONTS_UNREAD_MISSING, VIEWER_FONTS_UNREAD_NOT_A_FONT, VIEWER_FONTS_UNREAD_NOT_ENABLED,
    VIEWER_FONTS_UNREAD_ROW, VIEWER_FONTS_UNREAD_TITLE, VIEWER_PDF_INSTALLED,
};
use slideglance_panels::SlidesShownOf;
use typecore_panels::shown::Shown;

/// A font the presentation supplies that was not read: its name and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadFont {
    /// The typeface the presentation names it by, or the file's path in the presentation
    /// folder where no list names it.
    pub name: String,
    pub reason: UnreadReason,
}

/// What the status bar's fonts report shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontReport {
    /// What the report was folded from: the deck's address and the cache's change count.
    seen: Option<(usize, u64)>,
    /// The families drawn in another face, by family, then by the face.
    pub substituted: Vec<SubstitutedFamily>,
    /// The families drawn in a face installed on the machine, by family, then by the face.
    pub installed: Vec<InstalledFamily>,
    /// The fonts not read, once each by name and reason, in the order the build lists them.
    pub unread: Vec<UnreadFont>,
}

impl FontReport {
    /// Folds the report again from `shown` and `cache` when either moved since it was last
    /// folded; with nothing shown it is empty.
    pub(crate) fn refresh(&mut self, shown: Option<&Shown>, cache: &SlideCache) {
        let Some((shown, built)) = shown.and_then(|s| s.built().map(|b| (s, b))) else {
            if self.seen.is_some() {
                *self = FontReport::default();
            }
            return;
        };
        let seen = (deck_address(&built.deck), cache.fonts_changes());
        if self.seen == Some(seen) {
            return;
        }
        self.seen = Some(seen);
        let used = DocumentFontUse::of(cache.fonts(&built.deck), &[]);
        self.substituted = used.substituted;
        self.installed = used.installed;
        self.unread = unread_fonts(shown.unread_faces());
    }

    /// The number 「글꼴 대체 n」 shows: each family drawn in another face, and each font not
    /// read whose name is not among those families, once.
    #[must_use]
    pub fn count(&self) -> usize {
        let mut names: Vec<&str> = self
            .substituted
            .iter()
            .map(|s| s.requested.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        let families = names.len();
        let mut unread: Vec<&str> = self
            .unread
            .iter()
            .map(|u| u.name.as_str())
            .filter(|n| names.binary_search(n).is_err())
            .collect();
        unread.sort_unstable();
        unread.dedup();
        families + unread.len()
    }

    /// The popover's sections in the UI language of `l10n`: the families drawn in another
    /// face, then the fonts not read, each only when it has a row.
    #[must_use]
    pub fn sections(&self, l10n: &Localizer) -> Vec<ReportSection> {
        let mut sections = Vec::new();
        if !self.substituted.is_empty() {
            let rows =
                self.substituted
                    .iter()
                    .map(|family| {
                        let replacement = family.used.clone().unwrap_or_else(|| {
                            l10n.text(VIEWER_FONTS_NOT_DRAWN).as_str().to_owned()
                        });
                        let slides = slide_list(&family.slides);
                        ReportRow {
                            name: family.requested.clone(),
                            detail: Some(
                                l10n.text_with(
                                    VIEWER_FONTS_SLIDES,
                                    &Args::new()
                                        .text("slides", &slides)
                                        .number("count", family.slides.len() as f64),
                                ),
                            ),
                            label: l10n.text_with(
                                VIEWER_FONTS_REPLACEMENT_ROW,
                                &Args::new()
                                    .text("name", &family.requested)
                                    .text("replacement", &replacement),
                            ),
                            replacement: Some(replacement),
                        }
                    })
                    .collect();
            sections.push(ReportSection {
                title: l10n.text(VIEWER_FONTS_SUBSTITUTED_TITLE),
                rows,
                hint: Some(l10n.text(VIEWER_FONTS_SUBSTITUTED_HINT)),
            });
        }
        if !self.unread.is_empty() {
            let rows = self
                .unread
                .iter()
                .map(|font| {
                    let reason = l10n.text(reason_key(font.reason));
                    ReportRow {
                        name: font.name.clone(),
                        label: l10n.text_with(
                            VIEWER_FONTS_UNREAD_ROW,
                            &Args::new()
                                .text("name", &font.name)
                                .text("reason", reason.as_str()),
                        ),
                        detail: Some(reason),
                        replacement: None,
                    }
                })
                .collect();
            sections.push(ReportSection {
                title: l10n.text(VIEWER_FONTS_UNREAD_TITLE),
                rows,
                hint: Some(l10n.text(VIEWER_FONTS_UNREAD_HINT)),
            });
        }
        sections
    }
}

impl FontReport {
    /// The warning lines of the PDF export's dialog (viewer.md 「PDF로 내보내기」): for each font
    /// installed on this computer that laid out slides, the slides and the font. The export is
    /// not held back by them.
    #[must_use]
    pub fn export_warnings(&self, l10n: &Localizer) -> Vec<ScreenText> {
        self.installed
            .iter()
            .map(|family| {
                let slides = family
                    .slides
                    .iter()
                    .map(|i| (i + 1).to_string())
                    .collect::<Vec<_>>()
                    .join(" · ");
                l10n.text_with(
                    VIEWER_PDF_INSTALLED,
                    &Args::new()
                        .text("slides", slides)
                        .number("count", family.slides.len() as f64)
                        .text("name", &family.used),
                )
            })
            .collect()
    }

    /// The popover of 「이 컴퓨터의 글꼴 n」 in the UI language of `l10n`: its header, a row per
    /// family with the slides drawn in it (the installed face after an arrow when its family
    /// is not the one named) and the hint.
    #[must_use]
    pub fn installed_sections(&self, l10n: &Localizer) -> Vec<ReportSection> {
        let rows = self
            .installed
            .iter()
            .map(|family| {
                let slides = l10n.text_with(
                    VIEWER_FONTS_SLIDES,
                    &Args::new()
                        .text("slides", slide_list(&family.slides))
                        .number("count", family.slides.len() as f64),
                );
                let replacement = (family.used != family.requested).then(|| family.used.clone());
                let label = match &replacement {
                    Some(used) => l10n.text_with(
                        VIEWER_FONTS_REPLACEMENT_ROW,
                        &Args::new()
                            .text("name", &family.requested)
                            .text("replacement", used),
                    ),
                    None => l10n.text_with(
                        VIEWER_FONTS_INSTALLED_ROW,
                        &Args::new()
                            .text("name", &family.requested)
                            .text("slides", slides.as_str()),
                    ),
                };
                ReportRow {
                    name: family.requested.clone(),
                    detail: Some(slides),
                    replacement,
                    label,
                }
            })
            .collect();
        vec![ReportSection {
            title: l10n.text(VIEWER_FONTS_INSTALLED_TITLE),
            rows,
            hint: Some(l10n.text(VIEWER_FONTS_INSTALLED_HINT)),
        }]
    }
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

/// Slides by their numbers, as the popovers write them (「1, 3」).
fn slide_list(slides: &[usize]) -> String {
    slides
        .iter()
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The sentence saying why a font was not read.
fn reason_key(reason: UnreadReason) -> Key {
    match reason {
        UnreadReason::Missing => VIEWER_FONTS_UNREAD_MISSING,
        UnreadReason::Compressed => VIEWER_FONTS_UNREAD_COMPRESSED,
        UnreadReason::Malformed => VIEWER_FONTS_UNREAD_MALFORMED,
        UnreadReason::NotAFont => VIEWER_FONTS_UNREAD_NOT_A_FONT,
        UnreadReason::NotEnabled => VIEWER_FONTS_UNREAD_NOT_ENABLED,
        UnreadReason::Bare => VIEWER_FONTS_UNREAD_BARE,
    }
}
