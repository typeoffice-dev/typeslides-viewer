//! The boundary of the app host (viewer.md 「공용 패널」 경계): both apps build on it, so it
//! depends on no app; it draws nothing, so it depends on no UI library and takes no feature
//! that brings one; and it holds no deck, so it depends on no crate that owns or draws one and
//! names no session.
#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};

/// The `.rs` files under `dir`, nested folders too.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("a folder entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The identifiers of `text`: its runs of letters, digits and underscores, comments and
/// strings included, so a name the code does not use is not hidden in a doc link either.
fn identifiers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
}

/// Every place `names` stand as an identifier in the crate's sources, as `file: name`.
fn named(names: &[&str]) -> Vec<String> {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty(), "the crate holds no source");
    let mut found = Vec::new();
    for file in files {
        let text = read(&file);
        for word in identifiers(&text) {
            if names.contains(&word) {
                found.push(format!("{}: {word}", file.display()));
            }
        }
    }
    found
}

/// One dependency line of the manifest: the crate's name and the rest of the line.
struct Dependency {
    name: String,
    line: String,
}

/// The crates the manifest depends on, in every dependency table: the plain ones, the
/// per-target ones, and those of the build script and the tests.
fn dependencies() -> Vec<Dependency> {
    let manifest = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"));
    let mut found = Vec::new();
    let mut inside = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line.ends_with("dependencies]");
            continue;
        }
        if inside
            && !line.starts_with('#')
            && let Some((name, _)) = line.split_once('=')
        {
            // `name.workspace = true` names the crate before its dotted key.
            let name = name.split('.').next().unwrap_or(name);
            found.push(Dependency {
                name: name.trim().to_owned(),
                line: line.to_owned(),
            });
        }
    }
    assert!(
        found.iter().any(|d| d.name == "serde"),
        "the manifest's dependencies were read"
    );
    found
}

/// The crate depends on no app and names none: the viewer and the editor both build on it.
#[test]
fn the_app_host_depends_on_no_app() {
    let apps = ["slideglance-viewer", "slideglance-embed", "slideglance-ui"];
    for dependency in dependencies() {
        assert!(
            !apps.contains(&dependency.name.as_str()),
            "the app host depends on {}",
            dependency.name
        );
    }
    let found = named(&["slideglance_viewer", "slideglance_embed", "slideglance_ui"]);
    assert!(found.is_empty(), "the app host names an app: {found:#?}");
}

/// The crate draws nothing: it depends on no UI library, not for its tests either, turns on
/// no feature of the screen text crate (its `egui` feature brings the library), and names the
/// library nowhere. A job is handed the closure that wakes its window instead.
#[test]
fn the_app_host_depends_on_no_ui_library() {
    for dependency in dependencies() {
        assert!(
            !dependency.name.starts_with("egui") && dependency.name != "eframe",
            "the app host depends on {}",
            dependency.name
        );
        if dependency.name == "slideglance-l10n" {
            assert!(
                !dependency.line.contains("features"),
                "the app host turns on a feature of the screen text: {}",
                dependency.line
            );
        }
    }
    let found = named(&["egui", "eframe", "egui_kittest"]);
    assert!(
        found.is_empty(),
        "the app host names a UI library: {found:#?}"
    );
}

/// The crate holds no deck and reads no session: it depends on no crate that owns, builds or
/// draws a deck, nor on the widgets above them, and names no session.
#[test]
fn the_app_host_reads_no_session_and_holds_no_deck() {
    let deck = [
        "slideglance-session",
        "slideglance-canvas",
        "slideglance-panels",
        "slideglance-look",
        "slideglance-model",
        "slideglance-doc",
        "slideglance-render",
        "slideglance-draw",
        "slideglance-author",
        "slideglance-pptx",
        "slideglance-pdf",
    ];
    for dependency in dependencies() {
        assert!(
            !deck.contains(&dependency.name.as_str()),
            "the app host depends on {}",
            dependency.name
        );
    }
    let found = named(&[
        "Session",
        "SessionThread",
        "slideglance_session",
        "slideglance_canvas",
        "slideglance_panels",
        "slideglance_look",
        "slideglance_doc",
    ]);
    assert!(found.is_empty(), "the app host names a deck: {found:#?}");
}
