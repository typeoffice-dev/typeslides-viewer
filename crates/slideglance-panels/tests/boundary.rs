//! The boundary of the shared panels (viewer.md 「공용 패널」 경계): the panels read the session's
//! value types and never name the session or its thread, and depend on no app; the look under
//! them depends on no crate that holds a deck.
#![cfg(not(target_arch = "wasm32"))]

#[path = "../../slideglance-viewer/tests/typecore/mod.rs"]
mod typecore;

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

/// Every place `names` stand as an identifier in the sources under `dir`, as `file: name`.
fn named(dir: &Path, names: &[&str]) -> Vec<String> {
    let mut files = Vec::new();
    sources(dir, &mut files);
    assert!(!files.is_empty(), "{} holds no source", dir.display());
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

/// The crates the panels are written in: the shared panels and the presentation's.
const PANELS: [&str; 2] = ["typecore-panels", "slideglance-panels"];

/// The folder of the crate `name`: this workspace's, or TypeCORE's as the build resolves it.
fn crate_dir(name: &str) -> PathBuf {
    if name.starts_with("typecore-") {
        typecore::crate_dir(name)
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)
    }
}

/// The crates a manifest depends on outside its dev-dependencies: the names under every
/// `[dependencies]` table, the per-target ones included.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut inside = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[dependencies]"
                || (line.starts_with("[target.") && line.ends_with(".dependencies]"));
            continue;
        }
        if inside
            && !line.starts_with('#')
            && let Some((name, _)) = line.split_once('=')
        {
            // `name.workspace = true` names the crate before its dotted key.
            let name = name.split('.').next().unwrap_or(name);
            names.push(name.trim().to_owned());
        }
    }
    names
}

/// No source of the panels names the session or the session's thread: a panel reads the build
/// through `Shown` and answers; the app that holds the session applies the answer.
#[test]
fn the_panels_never_name_the_session_or_its_thread() {
    for krate in PANELS {
        let found = named(&crate_dir(krate).join("src"), &["Session", "SessionThread"]);
        assert!(found.is_empty(), "{krate} names the session: {found:#?}");
    }
}

/// The panels depend on no app and name none: both apps place them, so neither app's crate is
/// under them.
#[test]
fn the_panels_depend_on_no_app() {
    let apps = ["slideglance-viewer", "slideglance-embed", "slideglance-ui"];
    for krate in PANELS {
        let manifest = read(&crate_dir(krate).join("Cargo.toml"));
        for name in dependencies(&manifest) {
            assert!(!apps.contains(&name.as_str()), "{krate} depends on {name}");
        }
        let found = named(
            &crate_dir(krate).join("src"),
            &["slideglance_viewer", "slideglance_embed", "slideglance_ui"],
        );
        assert!(found.is_empty(), "{krate} names an app: {found:#?}");
    }
}

/// The look takes plain values only: it depends on no crate that holds a deck (the model, the
/// document, the session, the canvas) nor on the panels.
#[test]
fn the_look_depends_on_no_deck_crate() {
    let manifest = read(&crate_dir("typecore-look").join("Cargo.toml"));
    let names = dependencies(&manifest);
    assert!(
        names.iter().any(|n| n == "egui"),
        "the look's dependencies were read: {names:?}"
    );
    let deck = [
        "slideglance-model",
        "slideglance-doc",
        "slideglance-session",
        "slideglance-canvas",
        "slideglance-render",
        "slideglance-panels",
    ];
    for name in &names {
        assert!(!deck.contains(&name.as_str()), "the look depends on {name}");
    }
}
