//! The lint that keeps every screen on the widgets: the workspace's clippy.toml refuses the
//! egui calls a screen would draw with itself, and the look and the canvas, which draw with
//! them, carry their own clippy.toml (clippy reads the nearest one) holding the workspace's
//! other entries only. This test keeps those two copies equal to the workspace's entries above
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
fn the_look_and_the_canvas_carry_the_workspaces_entries_without_the_widget_ones() {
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
    for copy in ["slideglance-look", "slideglance-canvas"] {
        let own = entries(&read(&crates.join(copy).join("clippy.toml")));
        assert_eq!(own, determinism, "{copy}/clippy.toml");
    }
}
