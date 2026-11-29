//! The lint that keeps every screen on the widgets: the workspace's clippy.toml refuses the
//! egui calls a screen would draw with itself, and the look, the canvases and the embedding, which
//! draw with them or hand the host's colours to the slides, carry their own clippy.toml (clippy
//! reads the nearest one) holding the workspace's other entries only. This test keeps those copies
//! equal to the workspace's entries above
//! its marker, so a determinism entry added there reaches them too, and checks that every widget
//! entry below the marker names egui.
#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;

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

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_look_the_canvas_and_the_embedding_carry_the_workspaces_entries_without_the_widget_ones() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let workspace = read(&crates.join("../clippy.toml"));
    let at = workspace
        .find(MARKER)
        .expect("the workspace's clippy.toml has its widget marker");
    let (determinism, widgets) = (entries(&workspace[..at]), entries(&workspace[at..]));
    assert!(!determinism.is_empty() && !widgets.is_empty());
    for path in &widgets {
        assert!(
            path.starts_with("egui::"),
            "a widget entry names egui: {path}"
        );
    }
    for copy in [
        "typecore-look",
        "typecore-canvas",
        "slideglance-canvas",
        "slideglance-embed",
    ] {
        let own = entries(&read(&crates.join(copy).join("clippy.toml")));
        assert_eq!(own, determinism, "{copy}/clippy.toml");
    }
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

/// The `.rs` files under `dir`, nested folders too.
fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The line of `text` byte `at` is on, from 1.
fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// No source of the workspace's crates and apps passes a string literal where a widget takes a
/// presentation's own words. Their tests, under `tests/` and in modules a `#[cfg(test)]` declares,
/// are left out: a test draws sample words of a presentation.
#[test]
fn no_app_text_passes_as_a_presentations_own_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for group in ["crates", "apps"] {
        let Ok(members) = std::fs::read_dir(root.join(group)) else {
            continue;
        };
        for member in members.flatten() {
            sources(&member.path().join("src"), &mut files);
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
