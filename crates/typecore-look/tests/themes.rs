//! The two themes: every widget and screen takes its colours from the palette, never a colour
//! written in place. A colour that is a widget's value (the colour a picker holds) is data, not
//! the theme's: the widget receives it or builds it from its channels with
//! `palette::value_color`. The text of each theme stands out from its backgrounds as viewer.md
//! 「색」 테마 requires (a contrast ratio of at least 4.5).
#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};

use egui::{Color32, Theme};
use typecore_look::palette::Palette;

/// The folders whose sources draw: the look's widgets and style, the shared panels and their
/// widgets, the viewer's screens and components, and the apps. The palette and the tokens are
/// where colours are written.
const DRAWING: [&str; 5] = [
    "typecore-look/src/widgets",
    "typecore-look/src/style.rs",
    "slideglance-panels/src",
    "slideglance-viewer/src",
    "../apps",
];

/// The token file under those folders: the presentation's parts write their colours there, as
/// the look writes its own in its palette and tokens.
const TOKENS: [&str; 1] = ["slideglance-panels/src/tokens.rs"];

/// Test-only sources under those folders: the widget galleries paint a sample picture.
const TEST_ONLY: [&str; 2] = [
    "slideglance-viewer/src/components/gallery.rs",
    "slideglance-panels/src/widgets/gallery.rs",
];

fn sources(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        if path.extension().is_some_and(|e| e == "rs") {
            out.push(path.to_path_buf());
        }
        return;
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .map(|e| e.expect("a directory entry").path())
        .collect();
    entries.sort();
    for entry in entries {
        if entry.file_name().is_some_and(|n| n == "target") {
            continue;
        }
        sources(&entry, out);
    }
}

/// The colours a line of code writes in place: `Color32::from_rgb(...)`, `Color32::WHITE` and
/// the like. `Color32::TRANSPARENT` is no colour and stays allowed.
fn literal(line: &str) -> Option<&str> {
    let code = line.split("//").next().unwrap_or_default();
    let at = code.find("Color32::")?;
    let rest = &code[at + "Color32::".len()..];
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    let is_colour = name.starts_with("from_")
        || (name.len() > 1 && name.chars().all(|c| c.is_ascii_uppercase() || c == '_'));
    (is_colour && name != "TRANSPARENT").then_some(&code[at..])
}

#[test]
fn no_widget_or_screen_writes_a_colour_in_place() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for folder in DRAWING {
        sources(&crates.join(folder), &mut files);
    }
    assert!(files.len() > 40, "the drawing sources were found");
    let mut found = Vec::new();
    for file in &files {
        if TEST_ONLY.iter().chain(&TOKENS).any(|t| file.ends_with(t)) {
            continue;
        }
        let text = std::fs::read_to_string(file).expect("a source reads");
        for (n, line) in text.lines().enumerate() {
            if let Some(code) = literal(line) {
                found.push(format!("{}:{}: {code}", file.display(), n + 1));
            }
        }
    }
    assert!(found.is_empty(), "colours written in place: {found:#?}");
}

/// The check catches what it guards: each form a colour can be written in.
#[test]
fn the_check_sees_every_form_of_a_colour() {
    for line in [
        "fill(Color32::from_rgb(1, 2, 3))",
        "let c = Color32::WHITE;",
        "Color32::from_black_alpha(9)",
        "Color32::LIGHT_GRAY",
    ] {
        assert!(literal(line).is_some(), "{line}");
    }
    for line in [
        "fill(Color32::TRANSPARENT)",
        "fn color(self) -> Color32 {",
        "// Color32::WHITE in a comment",
    ] {
        assert!(literal(line).is_none(), "{line}");
    }
}

fn channel(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        libm::pow((v + 0.055) / 1.055, 2.4)
    }
}

fn luminance(c: Color32) -> f64 {
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// The contrast ratio of two opaque colours (WCAG 2).
fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The pairs viewer.md 「색」 테마 holds to 4.5: body and secondary text on every background,
/// each message bar's text on its fill, text on the accent colour, a link on a panel, a slide
/// number on the workspace.
fn pairs(p: &Palette) -> Vec<(&'static str, Color32, Color32)> {
    let mut out = Vec::new();
    let grounds = [
        ("chrome", p.chrome),
        ("workspace", p.workspace),
        ("status", p.status),
        ("panel", p.panel),
        ("pane", p.pane),
        ("menu_fill", p.menu_fill),
        ("reading_title_fill", p.reading_title_fill),
    ];
    for (name, ground) in grounds {
        out.push((name, p.ink, ground));
        out.push((name, p.ink_2, ground));
    }
    for (name, bar) in [
        ("message_info", p.message_info),
        ("message_warning", p.message_warning),
        ("message_error", p.message_error),
    ] {
        out.push((name, bar.text, bar.fill));
    }
    out.push(("on_ink", p.on_ink, p.on));
    out.push(("on_accent", p.on_accent, p.accent));
    out.push(("link", p.link, p.panel));
    out.push(("page_label", p.page_label, p.workspace));
    out.push((
        "reading_title_ink",
        p.reading_title_ink,
        p.reading_title_fill,
    ));
    out
}

#[test]
fn the_text_of_both_themes_stands_out_from_its_backgrounds() {
    let mut low = Vec::new();
    for theme in [Theme::Light, Theme::Dark] {
        for (name, text, ground) in pairs(Palette::of(theme)) {
            let ratio = contrast(text, ground);
            if ratio < 4.5 {
                low.push(format!("{theme:?} {name}: {ratio:.2}"));
            }
        }
    }
    assert!(low.is_empty(), "below 4.5: {low:#?}");
}

/// The contrast check fails where it should: the faint grey on white is below 4.5.
#[test]
fn the_contrast_check_tells_a_faint_pair() {
    assert!(contrast(Color32::from_gray(0x9A), Color32::from_gray(0xFF)) < 4.5);
    assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 1e-9);
}

/// Every field of the dark palette is its own value where the light one is a light colour: no
/// light background was left in the dark set.
#[test]
fn the_dark_palette_has_no_light_background() {
    let p = Palette::of(Theme::Dark);
    for (name, ground) in [
        ("chrome", p.chrome),
        ("workspace", p.workspace),
        ("status", p.status),
        ("panel", p.panel),
        ("pane", p.pane),
        ("hover", p.hover),
        ("pressed", p.pressed),
        ("menu_fill", p.menu_fill),
        ("row_hover", p.row_hover),
        ("menu_hover", p.menu_hover),
        ("keys_cap_fill", p.keys_cap_fill),
        ("reading_title_fill", p.reading_title_fill),
        ("message_info", p.message_info.fill),
        ("message_warning", p.message_warning.fill),
        ("message_error", p.message_error.fill),
    ] {
        assert!(luminance(ground) < 0.1, "dark {name} is light");
    }
}
