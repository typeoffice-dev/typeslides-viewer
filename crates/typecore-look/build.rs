//! Embeds the look's screen text and its icons, generating their key constants and the `Icon`
//! enum. A listed icon with no SVG fails the build here.

#[path = "build/icons.rs"]
mod icons;

use std::path::PathBuf;

fn main() {
    if let Err(e) = typecore_l10n_build::generate() {
        panic!("typecore-look strings: {e}");
    }
    let (Some(manifest), Some(out)) = (
        std::env::var_os("CARGO_MANIFEST_DIR"),
        std::env::var_os("OUT_DIR"),
    ) else {
        panic!("typecore-look icons: cargo set no CARGO_MANIFEST_DIR or OUT_DIR");
    };
    let dir = PathBuf::from(manifest).join("icons");
    println!("cargo:rerun-if-changed={}", dir.display());
    let code = match icons::generate_code(&dir) {
        Ok(code) => code,
        Err(problems) => {
            let lines: Vec<String> = problems.iter().map(ToString::to_string).collect();
            panic!("typecore-look icons:\n{}", lines.join("\n"));
        }
    };
    let out = PathBuf::from(out).join("icons.rs");
    if let Err(e) = std::fs::write(&out, code) {
        panic!("typecore-look icons: {}: {e}", out.display());
    }
}
