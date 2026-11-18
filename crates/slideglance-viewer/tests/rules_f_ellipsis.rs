//! What the app shortens with an ellipsis (viewer.md 「치수」 · 「위젯」): a deck's name, a file's
//! name and a location, which a user wrote and whose length nothing knows, and the status bar's
//! sentence in a narrow window, each with its whole text as its tooltip. The widgets that cut a
//! text are these and no others.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeSet;
use std::fs::{read_dir, read_to_string};
use std::path::{Path, PathBuf};

/// The files that cut a text with an ellipsis, with what they cut.
const CUTTING: [(&str, &str); 5] = [
    ("slideglance-look/src/widgets/title_bar.rs", "a deck's name"),
    (
        "slideglance-look/src/widgets/start.rs",
        "a file's name and its location",
    ),
    (
        "slideglance-look/src/widgets/status.rs",
        "the status bar's sentence",
    ),
    (
        "slideglance-look/src/widgets/variant_bar.rs",
        "a variant's note, which the deck states",
    ),
    (
        "slideglance-look/src/widgets/license_table.rs",
        "a library's name and license",
    ),
];

/// The files that hold the helper the others cut with.
const HELPERS: [&str; 1] = ["slideglance-look/src/widgets/mod.rs"];

/// The files that read whether a layout was cut to report it, and cut nothing: the fit check
/// the screen tests run (`slideglance_look::fit`).
const CHECKS: [&str; 1] = ["slideglance-look/src/fit.rs"];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Whether a file lays a text out with `truncate_at_width` or reads that a layout was cut
/// (`elided`): it shortens a text.
fn shortens(text: &str) -> bool {
    text.lines().any(|line| {
        let code = line.split("//").next().unwrap_or("");
        code.contains("truncate_at_width") || code.contains(".elided")
    })
}

/// Only the widgets of `CUTTING` shorten a text, and each of them gives the whole text as a
/// tooltip where it cut.
#[test]
fn only_a_name_a_location_and_a_status_sentence_are_shortened_each_with_its_tooltip() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // Every crate of the workspace, so a widget moved to another crate stays found.
    let mut files = Vec::new();
    for member in read_dir(&crates).unwrap() {
        let src = member.unwrap().path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    let mut found = BTreeSet::new();
    for file in &files {
        let text = read_to_string(file).unwrap();
        if shortens(&text) {
            let relative = file.strip_prefix(&crates).unwrap();
            found.insert(relative.to_string_lossy().replace('\\', "/"));
            let name = relative.to_string_lossy().replace('\\', "/");
            if CUTTING.iter().any(|(f, _)| *f == name) {
                assert!(
                    text.contains("on_hover_text"),
                    "{name} cuts a text and gives no tooltip with the whole of it"
                );
            }
        }
    }
    let allowed: BTreeSet<String> = CUTTING
        .iter()
        .map(|(file, _)| (*file).to_owned())
        .chain(HELPERS.iter().map(|f| (*f).to_owned()))
        .chain(CHECKS.iter().map(|f| (*f).to_owned()))
        .collect();
    assert_eq!(found, allowed, "the files that shorten a text");
}
