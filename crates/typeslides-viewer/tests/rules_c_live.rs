//! The live-editing path's rules for what one edit rebuilds, reuses and redraws (viewer.md
//! 「실시간 편집 경로」): the slides of the sorter stand for every slide the window draws, so the
//! count of slides drawn after an edit is the canvas's redraw set. The folder is the canvas's
//! test deck (words, columns, aside).
#![cfg(not(target_arch = "wasm32"))]

use crate::support;

use std::path::Path;

use egui::pos2;

use support::live::{Live, replace_in};
use typeslides_viewer::View;

const WORDS: &str = "slides/words.tsx";

/// A fourth slide written beside the deck's three.
fn add_extra(root: &Path) {
    let aside = std::fs::read_to_string(root.join("slides/aside.tsx")).unwrap();
    let extra = aside
        .replace("key=\"hidden\"", "key=\"extra\"")
        .replace("function Aside(", "function Extra(");
    std::fs::write(root.join("slides/extra.tsx"), extra).unwrap();
    replace_in(
        root,
        "deck.tsx",
        "import Aside from \"./slides/aside\";\n",
        "import Aside from \"./slides/aside\";\nimport Extra from \"./slides/extra\";\n",
    );
    replace_in(
        root,
        "deck.tsx",
        "    <Aside />\n",
        "    <Aside />\n    <Extra />\n",
    );
}

/// A slide added, moved and removed rebuilds the deck's structure once: a slide added or removed
/// at the end draws only the slide that is new, and the pictures of the slides that kept their
/// places are the ones already drawn.
#[test]
fn a_slide_added_moved_or_removed_draws_only_the_new_slide() {
    let mut live = Live::open("rules-c-live-structure", View::Sorter);
    assert_eq!(live.keys(), ["words", "columns", "hidden"]);

    let added = live.edit(add_extra);
    assert_eq!(live.keys(), ["words", "columns", "hidden", "extra"]);
    assert_eq!(added.drawn, 1, "only the new slide is drawn: {added:?}");
    assert_eq!(added.builds, 1, "the structure builds once: {added:?}");

    // A slide's drawing records the index it was drawn at (its number, its jump targets): the
    // two slides that changed places are drawn again and the slide that kept its place keeps
    // its picture.
    let moved = live.edit(|root| {
        replace_in(
            root,
            "deck.tsx",
            "    <Words />\n    <Columns />\n",
            "    <Columns />\n    <Words />\n",
        );
    });
    assert_eq!(live.keys(), ["columns", "words", "hidden", "extra"]);
    assert_eq!(moved.drawn, 2, "the slides that moved: {moved:?}");
    assert_eq!(moved.builds, 1, "{moved:?}");

    let removed = live.edit(|root| {
        replace_in(root, "deck.tsx", "    <Extra />\n", "");
        replace_in(
            root,
            "deck.tsx",
            "import Extra from \"./slides/extra\";\n",
            "",
        );
    });
    assert_eq!(live.keys(), ["columns", "words", "hidden"]);
    assert_eq!(removed.drawn, 0, "a removal draws no slide: {removed:?}");
    assert_eq!(removed.builds, 1, "{removed:?}");
}

/// An edit of the theme or the master rebuilds the deck once and draws every slide again that
/// uses it; an edit of one slide draws that slide alone.
#[test]
fn a_theme_or_master_edit_draws_every_slide_that_uses_it() {
    let mut live = Live::open("rules-c-live-theme", View::Sorter);
    let slide = live.edit(|root| replace_in(root, WORDS, "One line", "Two lines"));
    assert_eq!(
        slide.drawn, 1,
        "one slide edited, one slide drawn: {slide:?}"
    );

    let theme = live.edit(|root| {
        replace_in(
            root,
            "theme.ts",
            "dk1: rgb(\"1A1A1A\")",
            "dk1: rgb(\"C0392B\")",
        );
    });
    assert_eq!(theme.builds, 1, "{theme:?}");
    assert_eq!(theme.drawn, 3, "the theme reaches every slide: {theme:?}");

    let master = live.edit(|root| {
        replace_in(
            root,
            "masters/corporate.tsx",
            "size: \"40pt\"",
            "size: \"36pt\"",
        );
    });
    assert_eq!(master.builds, 1, "{master:?}");
    assert_eq!(
        master.drawn, 3,
        "the master reaches every slide: {master:?}"
    );
}

/// Picking an element or text on the slide calls no session: nothing is built or evaluated;
/// the first press draws the slide shown once with its edit geometry, the next presses draw
/// nothing, and an edit that drops the slide makes the next press draw it again.
#[test]
fn picking_on_the_slide_calls_no_session_and_draws_its_edit_geometry_once() {
    let mut live = Live::open("rules-c-live-pick", View::Normal);
    let at = pos2(640.0, 380.0);
    let before = live.cost();
    live.click(at);
    let first = live.cost();
    assert_eq!(
        first.drawn - before.drawn,
        1,
        "the slide is drawn with its geometry once"
    );
    assert_eq!(
        (first.builds, first.transforms),
        (before.builds, before.transforms),
        "the press called no session"
    );
    live.click(at);
    live.click(pos2(700.0, 420.0));
    let again = live.cost();
    assert_eq!(again.drawn, first.drawn, "later presses draw nothing");

    live.edit(|root| replace_in(root, WORDS, "Costs held.", "Costs fell."));
    let after_edit = live.cost();
    live.click(at);
    let next = live.cost();
    assert_eq!(
        next.drawn - after_edit.drawn,
        1,
        "the edited slide is drawn again with its geometry on the next press"
    );
    assert_eq!(
        (next.builds, next.transforms),
        (after_edit.builds, after_edit.transforms),
        "and that press called no session either"
    );
}
