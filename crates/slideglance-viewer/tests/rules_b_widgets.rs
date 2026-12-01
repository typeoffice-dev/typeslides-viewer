//! How the apps' widgets are kept (viewer.md 「모양」 위젯): written once, in the look when both
//! apps use them, in a panels' widget module (the shared panels' or the presentation's) when the
//! panels draw them, and in the viewer's component module when only the viewer does, each named
//! in a catalogue with the mockup drawing it follows, and UI text laid out by egui alone.

mod typecore;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use slideglance_panels::widgets::CATALOGUE as PANELS;
use slideglance_viewer::components::CATALOGUE as VIEWER;
use typecore_look::widgets::CATALOGUE as LOOK;
use typecore_panels::widgets::CATALOGUE as CORE_PANELS;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

/// The folder of the crate `krate`: this workspace's, or TypeCORE's as the build resolves it.
fn crate_dir(krate: &str) -> PathBuf {
    if krate.starts_with("typecore-") {
        typecore::crate_dir(krate)
    } else {
        root().join(krate)
    }
}

/// The names of the public types (`pub struct`, `pub enum`) the Rust files of `folder` define.
fn types_of(folder: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                for line in std::fs::read_to_string(&path).unwrap().lines() {
                    for keyword in ["pub struct ", "pub enum "] {
                        if let Some(rest) = line.strip_prefix(keyword) {
                            let name: String = rest
                                .chars()
                                .take_while(|c| c.is_alphanumeric() || *c == '_')
                                .collect();
                            names.insert(name);
                        }
                    }
                }
            }
        }
    }
    names
}

/// A widget is defined once: no type is defined in two of the look's widgets, the panels'
/// widgets and the viewer's components, and no widget stands in two catalogues.
#[test]
fn a_widget_is_written_once_in_the_look_or_in_the_viewers_components() {
    let look = types_of(&crate_dir("typecore-look").join("src/widgets"));
    let mut panels = types_of(&root().join("slideglance-panels/src/widgets"));
    let core_panels = types_of(&crate_dir("typecore-panels").join("src/widgets"));
    let twice: Vec<&String> = panels.intersection(&core_panels).collect();
    assert!(twice.is_empty(), "defined in both panels crates: {twice:?}");
    panels.extend(core_panels);
    let viewer = types_of(&root().join("slideglance-viewer/src/components"));
    assert!(
        look.len() > 20 && panels.len() > 5 && viewer.len() > 5,
        "{} {} {}",
        look.len(),
        panels.len(),
        viewer.len()
    );
    for (a, b, what) in [
        (&look, &viewer, "the look and the viewer"),
        (&look, &panels, "the look and the panels"),
        (&panels, &viewer, "the panels and the viewer"),
    ] {
        let twice: Vec<&String> = a.intersection(b).collect();
        assert!(twice.is_empty(), "defined in {what}: {twice:?}");
    }
    let in_look: BTreeSet<&str> = LOOK.iter().map(|e| e.widget).collect();
    let in_panels: BTreeSet<&str> = PANELS.iter().chain(CORE_PANELS).map(|e| e.widget).collect();
    let in_viewer: BTreeSet<&str> = VIEWER.iter().map(|e| e.widget).collect();
    assert_eq!(
        in_look.len(),
        LOOK.len(),
        "a widget listed twice in the look"
    );
    assert_eq!(
        in_panels.len(),
        PANELS.len() + CORE_PANELS.len(),
        "a widget listed twice in the panels"
    );
    assert_eq!(
        in_viewer.len(),
        VIEWER.len(),
        "a widget listed twice in the viewer"
    );
    for (a, b, what) in [
        (&in_look, &in_viewer, "the look and the viewer"),
        (&in_look, &in_panels, "the look and the panels"),
        (&in_panels, &in_viewer, "the panels and the viewer"),
    ] {
        let both: Vec<&&str> = a.intersection(b).collect();
        assert!(both.is_empty(), "catalogued in {what}: {both:?}");
    }
}

/// Every widget of the catalogues says which mockup drawing it follows.
#[test]
fn every_widget_names_the_mockup_drawing_it_follows() {
    for entry in LOOK {
        assert!(
            entry.mockup.trim().len() > 8,
            "the look's {} names no mockup drawing",
            entry.widget
        );
    }
    for entry in PANELS.iter().chain(CORE_PANELS) {
        assert!(
            entry.mockup.trim().len() > 8,
            "the panels' {} names no mockup drawing",
            entry.widget
        );
    }
    for entry in VIEWER {
        assert!(
            entry.mockup.trim().len() > 8,
            "the viewer's {} names no mockup drawing",
            entry.widget
        );
    }
}

/// UI text is laid out by egui: neither the look, the panels nor the viewer's screens call the
/// builder's text layout, which lays out slide text only.
#[test]
fn ui_text_is_laid_out_by_egui_and_only_slide_text_by_the_builder() {
    for krate in [
        "typecore-look",
        "typecore-panels",
        "slideglance-panels",
        "slideglance-viewer",
    ] {
        let manifest = std::fs::read_to_string(crate_dir(krate).join("Cargo.toml")).unwrap();
        let dependencies = manifest
            .split("[dev-dependencies]")
            .next()
            .expect("a manifest");
        for layout in ["slideglance-text", "typecore-layout"] {
            assert!(
                !dependencies.contains(&format!("{layout} "))
                    && !dependencies.contains(&format!("{layout}=")),
                "{krate} depends on {layout}"
            );
        }
    }
}
