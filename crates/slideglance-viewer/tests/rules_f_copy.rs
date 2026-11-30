//! The copy rules (viewer.md 「문구 규칙」) over the messages the viewer builds at run time: what a
//! window tells when a path opened is no presentation, cannot be read, or holds a deck that does
//! not build, read from the frame in both languages. The messages of the resource files are
//! checked by `copy.rs`; these are the sentences made from what the viewer met.
#![cfg(not(target_arch = "wasm32"))]

#[path = "support/copy_rules.rs"]
mod copy_rules;
mod support;

use slideglance_viewer::opening::OpeningCore;
use std::collections::BTreeSet;
use std::path::Path;

use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use support::{Framed, deck_in, framed, scratch, settle, viewer_in};
use typecore_l10n::Language;

/// The names of the paths the flows open: what a user named, which is content, not copy.
const CONTENT: [&str; 5] = [
    "empty-folder",
    "not-a-presentation.txt",
    "missing.pptx",
    "garbage.pptx",
    "broken-deck",
];

/// Every text the frame shows: each node's label and value.
fn texts(h: &Harness<'static, Framed>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for node in h.root().children_recursive() {
        let node = node.accesskit_node();
        out.extend(node.label());
        out.extend(node.value());
    }
    out
}

/// A window over a presentation, drawn in `language`.
fn shown(dir: &Path, language: Language) -> Harness<'static, Framed> {
    let mut v = viewer_in(dir);
    v.open_path(&deck_in(dir, "shown"));
    support::opened(&mut v);
    let mut h = framed(v, language, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    h
}

/// Opens `path` in a window that shows a presentation and the texts that appear.
fn told_by(path: &Path, dir: &Path, language: Language) -> BTreeSet<String> {
    let mut h = shown(dir, language);
    let before = texts(&h);
    h.state_mut().viewer.open_path(path);
    support::opened(&mut h.state_mut().viewer);
    settle(&mut h, |s| &s.viewer);
    texts(&h).difference(&before).cloned().collect()
}

#[test]
fn the_copy_rules_hold_for_what_a_window_tells_of_a_path_it_cannot_open() {
    let dir = scratch("rules-f-copy");
    let empty = dir.join("empty-folder");
    std::fs::create_dir_all(&empty).unwrap();
    let text = dir.join("not-a-presentation.txt");
    std::fs::write(&text, "words").unwrap();
    let garbage = dir.join("garbage.pptx");
    std::fs::write(&garbage, b"PK not a package at all").unwrap();
    let missing = dir.join("missing.pptx");
    let broken = deck_in(&dir, "broken-deck");
    std::fs::write(broken.join("slides/words.tsx"), "export default function (").unwrap();

    let mut told = 0;
    for language in [Language::Korean, Language::English] {
        for path in [&empty, &text, &garbage, &missing, &broken] {
            let new = told_by(path, &dir, language);
            assert!(
                !new.is_empty(),
                "{}: the window says nothing",
                path.display()
            );
            // The zoom control draws a dash for a scale not known yet, a sign like its plus and
            // minus, not a sentence.
            for sentence in new.iter().filter(|s| s.as_str() != "\u{2014}") {
                told += 1;
                let found = copy_rules::violations(language, sentence, &CONTENT);
                assert!(found.is_empty(), "{}: {found:?}", path.display());
            }
        }
    }
    assert!(told >= 10, "the sentences read: {told}");
}
