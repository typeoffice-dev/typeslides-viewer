//! What the look's tests share: the app font set, a localizer over the look's text, and the
//! FNV-1a hash the icon pixel record is written in.
#![allow(dead_code)]

#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
use slideglance_font::{AppFonts, DirectorySource};
use typecore_l10n::{Key, Language, Localizer, ResourceFile, Resources, ScreenText};
use typecore_look::widgets::{RecentTexts, StartTexts};
use typecore_look::{Icon, IconSize, Scale, rasterize};

/// The app font set under `$SLIDEGLANCE_FONTS` (`scripts/fetch-fonts.py` in
/// `slideglance-builder` fetches it).
#[cfg(not(target_arch = "wasm32"))]
pub fn app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    );
    let fonts = AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads");
    assert!(
        fonts.reads_a_face(),
        "the app font set reads no face: {}",
        fonts.failures().first().cloned().unwrap_or_default()
    );
    Arc::new(fonts)
}

/// The copy the widget snapshots draw, the viewer's wording from viewer.md.
pub static TEST_RESOURCES: Resources = Resources::new(
    "slideglance-look tests",
    &[
        ResourceFile::new(
            "ko",
            "widgets.ftl",
            include_str!("../strings/ko/widgets.ftl"),
        ),
        ResourceFile::new(
            "en",
            "widgets.ftl",
            include_str!("../strings/en/widgets.ftl"),
        ),
    ],
);

/// A localizer in `language` over the look's text and the tests' copy.
pub fn localizer(language: Language) -> Localizer {
    Localizer::new(language, &[&typecore_look::RESOURCES, &TEST_RESOURCES])
}

/// The start page's words the viewer gives it, from the tests' copy.
pub fn start_texts(l10n: &Localizer) -> StartTexts {
    StartTexts {
        hint: copy(l10n, "w-start-drop"),
        recent: RecentTexts {
            title: copy(l10n, "w-recent-title"),
            none: copy(l10n, "w-recent-none"),
        },
    }
}

/// The tests' copy `id` in `l10n`'s language.
pub fn copy(l10n: &Localizer, id: &'static str) -> ScreenText {
    l10n.text(Key::message(id))
}

/// FNV-1a, 64 bits.
pub fn fnv1a(bytes: impl IntoIterator<Item = u8>) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// One line of the icon pixel record for every icon at every size and scale:
/// `<name> <points> <scale>x <side> <hash>`.
pub fn icon_pixel_lines() -> Vec<String> {
    let mut lines = Vec::new();
    for icon in Icon::ALL {
        for size in IconSize::ALL {
            for scale in Scale::ALL {
                let mask =
                    rasterize(icon, size, scale).unwrap_or_else(|e| panic!("{}: {e}", icon.name()));
                lines.push(format!(
                    "{} {} {}x {} {:016x}",
                    icon.name(),
                    size.points(),
                    scale.factor(),
                    mask.side,
                    fnv1a(mask.coverage.iter().copied())
                ));
            }
        }
    }
    lines
}

/// The record the native and the wasm32 runs compare with.
pub const ICON_PIXELS: &str = include_str!("../icon-pixels.txt");
