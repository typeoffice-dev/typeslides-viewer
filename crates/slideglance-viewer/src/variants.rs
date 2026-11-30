//! Document variants (viewer.md 「문서 변형」, D8): the variant bar under the toolbar, one
//! dropdown per axis, shown only for a presentation that has variants. Picking an option has
//! the session build the whole presentation once in the combination picked; this window shows
//! it, and its show and PDF export use it, since both read the build shown. The presentation's
//! files do not change.
//!
//! Live editing: the pick is one full build (`Session::set_variant`), after which every edit is
//! built through the fast path in the variant viewed and only the slides it changed are drawn
//! again; the bar itself reads the snapshot's settings and selection, a few options per axis.

use typecore_l10n::{Args, Localizer, ScreenText};
use typecore_registry::variants::VariantChoices;
use typecore_registry::variants::{Axis, VariantSelection};

use crate::App;
use crate::keys::{VIEWER_VARIANTS_DEFAULT, VIEWER_VARIANTS_OPTION};

/// The name of the option `id` of `axis`: its label as the presentation writes it, or 「기본」.
pub(crate) fn option_name(
    l10n: &Localizer,
    settings: &VariantChoices,
    axis: Axis,
    id: Option<&str>,
) -> ScreenText {
    let label = id.and_then(|id| {
        settings
            .options(axis)
            .into_iter()
            .find(|(i, _)| *i == id)
            .map(|(_, label)| label.to_string())
    });
    match label {
        Some(label) => l10n.text_with(VIEWER_VARIANTS_OPTION, &Args::new().text("value", label)),
        None => l10n.text(VIEWER_VARIANTS_DEFAULT),
    }
}

/// The combination viewed named by its options that are not the default, joined as the
/// mockup joins them (「A4 유인물 · English」); `None` while every axis is its default. The export
/// dialog and the web's download dialog name it.
pub(crate) fn combination_name(
    l10n: &Localizer,
    settings: &VariantChoices,
    selection: &VariantSelection,
) -> Option<String> {
    let names: Vec<String> = Axis::ALL
        .into_iter()
        .filter_map(|axis| {
            selection
                .get(axis)
                .map(|id| option_name(l10n, settings, axis, Some(id)).to_string())
        })
        .collect();
    (!names.is_empty()).then(|| names.join(" · "))
}

impl App {
    /// The document variant the presentation shown was built in.
    #[must_use]
    pub fn variant(&self) -> Option<&VariantSelection> {
        self.shown.as_ref().map(|s| s.variant())
    }
}
