//! What the app shortens with an ellipsis (viewer.md 「치수」 · 「위젯」): a deck's name, a file's
//! name, a data column's name, a location and a slide's title, which a user wrote and whose
//! length nothing knows, and the status bar's sentence in a narrow window, each with its whole
//! text as its tooltip. The widgets that cut a text are these and no others.
#![cfg(not(target_arch = "wasm32"))]

use crate::typecore;

use std::collections::BTreeSet;
use std::fs::{read_dir, read_to_string};
use std::path::{Path, PathBuf};

/// The files that cut a text with an ellipsis, with what they cut.
const CUTTING: [(&str, &str); 12] = [
    ("typecore-look/src/widgets/title_bar.rs", "a deck's name"),
    (
        "typecore-look/src/widgets/start.rs",
        "a file's name and its location",
    ),
    (
        "typecore-look/src/widgets/status.rs",
        "the status bar's sentence",
    ),
    (
        "typecore-look/src/widgets/variant_bar.rs",
        "a variant's note, which the deck states",
    ),
    (
        "typecore-look/src/widgets/list_option.rs",
        "a list row's name, which the pointer on the row spells out",
    ),
    (
        "typecore-look/src/widgets/license_table.rs",
        "a library's name and license",
    ),
    (
        "typecore-look/src/widgets/button.rs",
        "a button held to a width, which names what a document writes",
    ),
    (
        "typecore-look/src/widgets/menu.rs",
        "a row held to a width, which names what a document writes",
    ),
    (
        "typecore-look/src/widgets/dropdown.rs",
        "the name of a file or a column in a dropdown held to its width",
    ),
    (
        "typecore-look/src/widgets/radio.rs",
        "an item of a radio list past its second line",
    ),
    (
        "typeslides-panels/src/widgets/animation_parts.rs",
        "the name of the shape or the bookmark that starts the effects below it",
    ),
    (
        "typeslides-panels/src/widgets/slide_tile.rs",
        "a slide's title under its preview",
    ),
];

/// The files that hold the helper the others cut with.
const HELPERS: [&str; 1] = ["typecore-look/src/widgets/mod.rs"];

/// The TypeCORE crates that draw the app's screens.
const DRAWING_CORE: [&str; 4] = [
    "typecore-look",
    "typecore-panels",
    "typecore-app",
    "typecore-canvas",
];

/// The files that read whether a layout was cut to report it, and cut nothing: the fit check
/// the screen tests run (`typecore_look::fit`).
const CHECKS: [&str; 1] = ["typecore-look/src/fit.rs"];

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
    // Every crate of the workspace and the TypeCORE crates that draw, so a widget moved to
    // another crate stays found.
    let mut folders: Vec<PathBuf> = read_dir(&crates)
        .unwrap()
        .map(|member| member.unwrap().path())
        .collect();
    folders.extend(DRAWING_CORE.map(typecore::crate_dir));
    let mut files = Vec::new();
    for folder in &folders {
        let src = folder.join("src");
        if src.is_dir() {
            let mut own = Vec::new();
            sources(&src, &mut own);
            let base = folder
                .parent()
                .expect("a crate folder has a parent")
                .to_path_buf();
            files.extend(own.into_iter().map(|file| (base.clone(), file)));
        }
    }
    let mut found = BTreeSet::new();
    for (base, file) in &files {
        let text = read_to_string(file).unwrap();
        if shortens(&text) {
            let relative = file.strip_prefix(base).unwrap();
            found.insert(relative.to_string_lossy().replace('\\', "/"));
            let name = relative.to_string_lossy().replace('\\', "/");
            if CUTTING.iter().any(|(f, _)| *f == name) {
                // A list row stands its whole name over itself in a tooltip layer, as
                // PowerPoint's lists do (viewer.md), where the others use a tooltip.
                let whole = if name.ends_with("widgets/list_option.rs") {
                    "Order::Tooltip"
                } else {
                    "on_hover_text"
                };
                assert!(
                    text.contains(whole),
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
