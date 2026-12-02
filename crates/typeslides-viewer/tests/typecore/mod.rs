//! The TypeCORE sources this build compiles: the folder of a TypeCORE crate as cargo resolved
//! it (the checkout of the pinned commit, or a local patch of it), found through
//! `cargo metadata`, so a test reads the very sources the build uses. A test uses the part of
//! this module it needs.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The name and folder of every package of this workspace's graph.
fn packages() -> &'static [(String, PathBuf)] {
    static PACKAGES: OnceLock<Vec<(String, PathBuf)>> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let out = Command::new(cargo)
            .args(["metadata", "--format-version", "1", "--manifest-path"])
            .arg(&manifest)
            .output()
            .expect("cargo metadata runs");
        assert!(
            out.status.success(),
            "cargo metadata: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let meta: serde_json::Value =
            serde_json::from_slice(&out.stdout).expect("cargo metadata prints JSON");
        meta["packages"]
            .as_array()
            .expect("cargo metadata lists packages")
            .iter()
            .filter_map(|p| {
                let name = p["name"].as_str()?.to_string();
                let folder = Path::new(p["manifest_path"].as_str()?)
                    .parent()?
                    .to_path_buf();
                Some((name, folder))
            })
            .collect()
    })
}

/// The folder of the TypeCORE crate `name`.
pub fn crate_dir(name: &str) -> PathBuf {
    packages()
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, folder)| folder.clone())
        .unwrap_or_else(|| panic!("{name} is in no package of the build"))
}

/// The text of the file `path` of the TypeCORE crate `name`.
pub fn read(name: &str, path: &str) -> String {
    let file = crate_dir(name).join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}
