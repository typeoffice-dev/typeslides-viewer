//! Checks over this workspace's crates that TypeCORE's own tests make over TypeCORE's: every
//! strings folder has every key in every supported language, the crates that draw with egui's
//! painter carry the workspace's determinism entries in their own clippy.toml, the workspace's
//! clippy.toml holds TypeCORE's entries (whose widget entries TypeCORE's look checks against
//! egui), no widget or screen writes a colour in place, and no app text passes as a
//! presentation's own words.
#![cfg(not(target_arch = "wasm32"))]

use crate::typecore;

use std::path::{Path, PathBuf};

use typecore_l10n::SUPPORTED;
use typecore_l10n_build::{check_tree, strings_folders};

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_ftl_the_workspace_ships_has_every_key_in_every_supported_language() {
    let folders = strings_folders(&root()).unwrap();
    let names: Vec<_> = folders
        .iter()
        .filter_map(|f| f.parent()?.file_name()?.to_str())
        .collect();
    assert!(names.contains(&"typeslides-viewer"), "{names:?}");
    let problems = check_tree(&root(), &SUPPORTED).unwrap();
    assert!(
        problems.is_empty(),
        "{}",
        problems
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// The line that separates the workspace's determinism entries from its widget entries.
const MARKER: &str = "# ---- widgets written once";

/// The `path` of every entry line of `text` (`{ path = "...", ... }`), in order.
fn entries(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("{ path = \"")?;
            Some(rest[..rest.find('"')?].to_string())
        })
        .collect()
}

/// The canvas and the embedding, which draw the slides or hand the host's colours to them, carry
/// their own clippy.toml (clippy reads the nearest one) holding the workspace's entries above its
/// widget marker, so a determinism entry added there reaches them too.
#[test]
fn the_canvas_and_the_embedding_carry_the_workspaces_entries_without_the_widget_ones() {
    let workspace = read(&root().join("clippy.toml"));
    let at = workspace
        .find(MARKER)
        .expect("the workspace's clippy.toml has its widget marker");
    let determinism = entries(&workspace[..at]);
    assert!(!determinism.is_empty());
    for copy in ["typeslides-canvas", "typeslides-embed"] {
        let own = entries(&read(&root().join("crates").join(copy).join("clippy.toml")));
        assert_eq!(own, determinism, "{copy}/clippy.toml");
    }
}

/// The folders whose sources draw: the presentation's panels and their widgets, the viewer's
/// screens and components, and the apps.
const DRAWING: [&str; 3] = [
    "crates/typeslides-panels/src",
    "crates/typeslides-viewer/src",
    "apps",
];

/// The token file under those folders: the presentation's parts write their colours there, as
/// the look writes its own in its palette and tokens.
const TOKENS: [&str; 1] = ["crates/typeslides-panels/src/tokens.rs"];

/// Test-only sources under those folders: the widget galleries paint a sample picture, and the
/// tests of a slide's tile the colours they mark it with.
const TEST_ONLY: [&str; 3] = [
    "crates/typeslides-viewer/src/components/gallery.rs",
    "crates/typeslides-panels/src/widgets/gallery.rs",
    "crates/typeslides-panels/src/widgets/slide_tile_tests.rs",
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
    let mut files = Vec::new();
    for folder in DRAWING {
        sources(&root().join(folder), &mut files);
    }
    assert!(files.len() > 40, "the drawing sources were found");
    let mut found = Vec::new();
    for file in &files {
        if TEST_ONLY.iter().chain(&TOKENS).any(|t| file.ends_with(t)) {
            continue;
        }
        let text = read(file);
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

/// The workspace's clippy.toml refuses what TypeCORE's refuses: the same entries, in order.
#[test]
fn the_workspaces_clippy_toml_holds_typecores_entries() {
    let ours = entries(&read(&root().join("clippy.toml")));
    let theirs = entries(
        &std::fs::read_to_string(typecore::crate_dir("typecore-look").join("../../clippy.toml"))
            .expect("TypeCORE's clippy.toml reads"),
    );
    assert!(!theirs.is_empty());
    assert_eq!(ours, theirs);
}

/// The calls through which a widget takes a presentation's own words, shown as written: text
/// that is not the app's own and so not a localized key. A string literal passed to one would
/// be the app's own text slipping past the localizer.
const WRITTEN_ENTRIES: [&str; 6] = [
    "Label::written(",
    "SectionName::Written(",
    "PresenterText::elapsed(",
    "PresenterText::notes(",
    "name: \"",
    "location: \"",
];

/// The line of `text` byte `at` is on, from 1.
fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// No source of the workspace's crates and apps passes a string literal where a widget takes a
/// presentation's own words. Their tests, under `tests/` and in modules a `#[cfg(test)]` declares,
/// are left out: a test draws sample words of a presentation.
#[test]
fn no_app_text_passes_as_a_presentations_own_words() {
    let mut files = Vec::new();
    for group in ["crates", "apps"] {
        let Ok(members) = std::fs::read_dir(root().join(group)) else {
            continue;
        };
        for member in members.flatten() {
            let src = member.path().join("src");
            if src.is_dir() {
                sources(&src, &mut files);
            }
        }
    }
    assert!(!files.is_empty());
    // The files a `#[cfg(test)] mod name;` declares beside the file declaring it.
    let mut test_modules = Vec::new();
    for file in &files {
        let text = read(file);
        let mut rest = text.as_str();
        while let Some(at) = rest.find("#[cfg(test)]\nmod ") {
            rest = &rest[at + "#[cfg(test)]\nmod ".len()..];
            let name: String = rest.chars().take_while(|c| *c != ';').collect();
            if let Some(dir) = file.parent() {
                test_modules.push(dir.join(format!("{name}.rs")));
                test_modules.push(dir.join(name).join("mod.rs"));
            }
        }
    }
    let mut found = Vec::new();
    for file in files.iter().filter(|f| !test_modules.contains(f)) {
        let text: String = read(file)
            .lines()
            .map(|l| l.split("//").next().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n");
        for entry in WRITTEN_ENTRIES {
            for (at, _) in text.match_indices(entry) {
                let literal = if entry.ends_with('(') {
                    let after = text[at + entry.len()..].trim_start();
                    after.starts_with('"') || after.starts_with("r\"")
                } else {
                    // A struct field written `name: "..."` counts only in a `RecentEntry`.
                    let before = &text[..at];
                    before
                        .rfind("RecentEntry {")
                        .is_some_and(|open| !before[open..].contains('}'))
                };
                if literal {
                    found.push(format!("{}:{}", file.display(), line_of(&text, at)));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a string literal as a presentation's own words: {found:#?}"
    );
}
