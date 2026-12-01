//! What the panels' widget tests share: the app font set, and a localizer over the look's text
//! and the tests' copy of the show and presenter widgets.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use typecore_font::{AppFonts, DirectorySource};
use typecore_l10n::{Key, Language, Localizer, ResourceFile, Resources, ScreenText};

/// The app font set under `$SLIDEGLANCE_FONTS` (TypeCORE's `scripts/fetch-fonts.py` fetches it).
pub fn app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set; run TypeCORE's scripts/fetch-fonts.py");
    let fonts = AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads");
    assert!(
        fonts.reads_a_face(),
        "the app font set reads no face: {}",
        fonts.failures().first().cloned().unwrap_or_default()
    );
    Arc::new(fonts)
}

/// The copy the show and presenter widget snapshots draw.
pub static TEST_RESOURCES: Resources = Resources::new(
    "slideglance-panels tests",
    &[
        ResourceFile::new("ko", "show.ftl", include_str!("../strings/ko/show.ftl")),
        ResourceFile::new("en", "show.ftl", include_str!("../strings/en/show.ftl")),
    ],
);

/// A localizer in `language` over the look's text and the tests' copy.
pub fn localizer(language: Language) -> Localizer {
    Localizer::new(language, &[&typecore_look::RESOURCES, &TEST_RESOURCES])
}

/// The tests' copy `id` in `l10n`'s language.
pub fn copy(l10n: &Localizer, id: &'static str) -> ScreenText {
    l10n.text(Key::message(id))
}
