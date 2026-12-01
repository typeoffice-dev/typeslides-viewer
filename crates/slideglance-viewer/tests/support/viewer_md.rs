//! viewer.md of the builder this workspace builds against, for the tests that hold a value or
//! a list to it (the panels' tokens, the viewer's end-to-end feature list).
//!
//! The builder is found through `cargo metadata`: the package `slideglance-model` lives at
//! `crates/slideglance-model` of the builder repository, which cargo checks out whole for the
//! pinned commit (in CI) or which the parent folder's patch points at (side by side).

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

/// viewer.md of the builder this workspace builds against.
pub fn viewer_md() -> String {
    design_file("viewer.md")
}

/// The file at `path` below the design folder (`docs/design/`) of the builder this workspace
/// builds against: viewer.md and the design assets beside it.
pub fn design_file(path: &str) -> String {
    // A viewer.md of another checkout, while the pinned builder does not hold its rows yet: the
    // design folder it sits in.
    if let Some(doc) = std::env::var_os("SLIDEGLANCE_VIEWER_MD") {
        let file = PathBuf::from(doc)
            .parent()
            .expect("SLIDEGLANCE_VIEWER_MD names a file")
            .join(path);
        return std::fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    }
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| env!("CARGO").to_string());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline", "--locked"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        out.status.success(),
        "cargo metadata: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let metadata: Value = serde_json::from_slice(&out.stdout).expect("cargo metadata is JSON");
    let manifest = metadata["packages"]
        .as_array()
        .and_then(|packages| packages.iter().find(|p| p["name"] == "slideglance-model"))
        .and_then(|p| p["manifest_path"].as_str())
        .expect("the workspace depends on slideglance-model");
    let file = PathBuf::from(manifest)
        .ancestors()
        .nth(3)
        .expect("slideglance-model sits at crates/slideglance-model of the builder")
        .join("docs/design")
        .join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}
