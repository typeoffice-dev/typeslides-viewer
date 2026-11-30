//! What the viewer owns and what it lets go (viewer.md 「상태의 소유와 한도」): the build is the
//! session's and the window keeps no copy, and a presentation opened over another lets go of
//! the screen state, the find result and the font answers that were bound to the first.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::path::{Path, PathBuf};
use std::ptr;
use std::time::Instant;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_doc::DeckModel;
use support::Framed;
use typecore_l10n::Language;

use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{View, Viewer};
use support::live::{DECK_FACE, Live, replace_in};
use typecore_canvas::Zoom;

/// The deck the window shows and the deck the session's build holds are one deck, before and
/// after an edit from outside: the window keeps no copy.
#[test]
fn the_window_shows_the_session_s_build_and_keeps_no_copy() {
    let mut live = Live::open("rules-c-state-no-copy", View::Normal);
    let same = |v: &Viewer| {
        let built = v.session().unwrap().built().unwrap();
        ptr::eq(v.presentation().unwrap(), &*DeckModel::of(built).deck)
    };
    assert!(same(&live.viewer), "the build as opened");
    let before = live.viewer.presentation().unwrap() as *const _;
    live.edit(|root| replace_in(root, "slides/words.tsx", "Costs held.", "Costs fell."));
    assert!(same(&live.viewer), "the build after an edit");
    assert!(
        !ptr::eq(live.viewer.presentation().unwrap(), before),
        "and it is the new build, not the old one"
    );
}

/// A presentation opened over another lets go of the slide, the zoom, the view and the find
/// result that belonged to the first.
#[test]
fn a_presentation_opened_over_another_lets_go_of_what_was_bound_to_it() {
    let mut live = Live::open("rules-c-state-release", View::Normal);
    live.viewer.search("Costs");
    assert!(!live.viewer.hits().0.is_empty(), "the find has a result");
    live.viewer.go_to(2);
    live.viewer.set_zoom(Some(2.0));
    assert_eq!(live.viewer.slide(), 2);
    assert_eq!(live.viewer.canvas().zoom, Zoom::Scale(2.0));
    live.viewer.set_view(View::Sorter);

    let other = support::deck_in(&support::scratch("rules-c-state-release-other"), "other");
    live.viewer.open_path(&other);
    support::opened(&mut live.viewer);
    live.draw();
    assert_eq!(live.viewer.slide(), 0, "the slide shown");
    assert_eq!(live.viewer.canvas().zoom, Zoom::Fit, "the zoom");
    assert_eq!(live.viewer.view(), View::Normal, "the view");
    assert!(live.viewer.hits().0.is_empty(), "the find result");
}

/// Opening presentations K times in a row leaves the screen state as flat as one opening does.
#[test]
fn opening_presentations_k_times_leaves_no_state_of_the_ones_before() {
    const K: usize = 6;
    let dir = support::scratch("rules-c-state-k");
    let first = support::deck_in(&dir, "deck-0");
    let mut live = Live::over(first, View::Normal);
    for k in 1..=K {
        live.viewer.search("Costs");
        live.viewer.go_to(1 + k % 2);
        live.viewer.set_zoom(Some(1.5));
        let next = support::deck_in(&dir, &format!("deck-{k}"));
        live.viewer.open_path(&next);
        support::opened(&mut live.viewer);
        live.draw();
        assert_eq!(live.viewer.slide(), 0, "opening {k}");
        assert_eq!(live.viewer.canvas().zoom, Zoom::Fit, "opening {k}");
        assert!(live.viewer.hits().0.is_empty(), "opening {k}");
        assert_eq!(live.viewer.font_report().count(), 0, "opening {k}");
    }
}

/// The font report holds the answers of the slides drawn: a slide that is drawn again after an
/// edit gives its answer anew (the answer of the family it no longer asks for goes), and a
/// presentation opened over the first lets go of every answer.
#[test]
fn the_font_answers_go_with_the_slide_that_is_drawn_again_and_with_the_deck() {
    let dir = support::scratch("rules-c-state-fonts");
    let (deck, _face) = support::live::font_deck(&dir, "deck");
    let mut live = Live::over(deck, View::Sorter);
    let asked = |v: &Viewer| {
        v.font_report()
            .substituted
            .iter()
            .any(|s| s.requested == DECK_FACE)
    };
    assert!(asked(&live.viewer), "the face is drawn in another");
    // The answers are gathered once: frames that change nothing gather nothing again.
    let gathered = live.viewer.canvas().cache().fonts_changes();
    for _ in 0..20 {
        live.draw();
        support::live::frame_at(&live.ctx, &mut live.viewer, Instant::now());
    }
    assert_eq!(live.viewer.canvas().cache().fonts_changes(), gathered);
    live.edit(|root| replace_in(root, "slides/words.tsx", "Costs held.", "Costs fell."));
    assert_eq!(
        live.viewer.canvas().cache().fonts_changes() - gathered,
        2,
        "the slide edited drops its answer and gives it anew; no other slide's answer moves"
    );
    live.edit(|root| {
        replace_in(
            root,
            "slides/words.tsx",
            &format!("latin: \"{DECK_FACE}\""),
            "latin: \"Calibri\"",
        );
    });
    assert!(
        !asked(&live.viewer),
        "the slide no longer asks for the face"
    );

    live.edit(|root| {
        replace_in(
            root,
            "slides/words.tsx",
            "latin: \"Calibri\"",
            &format!("latin: \"{DECK_FACE}\""),
        );
    });
    assert!(asked(&live.viewer), "and asks again");
    let other = support::deck_in(&support::scratch("rules-c-state-fonts-other"), "other");
    live.viewer.open_path(&other);
    support::opened(&mut live.viewer);
    live.draw();
    assert!(
        !asked(&live.viewer),
        "the other presentation holds none of them"
    );
}

/// The canvas test deck's three slides in two sections, 「개요」 holding the first.
fn sectioned(dir: &Path, name: &str) -> PathBuf {
    let deck = support::deck_in(dir, name);
    let entry = deck.join("deck.tsx");
    let source = std::fs::read_to_string(&entry).unwrap();
    let sectioned = source
        .replace("import { Presentation } from", "import { Presentation, Section } from")
        .replace(
            "    <Words />\n    <Columns />\n    <Aside />",
            "    <Section name=\"개요\">\n      <Words />\n    </Section>\n    <Section name=\"실적\">\n      <Columns />\n      <Aside />\n    </Section>",
        );
    assert_ne!(sectioned, source);
    std::fs::write(&entry, sectioned).unwrap();
    deck
}

/// A section folded in the slide list stays folded while the presentation is open and is let go
/// when another presentation is opened, which shows its sections as the deck wrote them.
#[test]
fn folded_sections_are_let_go_when_another_presentation_opens() {
    let dir = support::scratch("rules-c-state-folded");
    let (first, second) = (sectioned(&dir, "first"), sectioned(&dir, "second"));
    let mut v = support::viewer_in(&dir);
    v.open_path(&first);
    support::opened(&mut v);
    let mut h = support::framed(v, Language::Korean, (1600.0, 1016.0));
    support::settle(&mut h, |s| &s.viewer);
    let tiles = |h: &Harness<'static, Framed>| h.query_all_by_role(Role::ListItem).count();
    assert_eq!(tiles(&h), 3, "every slide of both sections");
    h.get_by_label("개요").click();
    h.run();
    assert_eq!(tiles(&h), 2, "the first section is folded");
    h.run();
    assert_eq!(tiles(&h), 2, "and stays folded");
    h.state_mut().viewer.open_path(&second);
    support::opened(&mut h.state_mut().viewer);
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(tiles(&h), 3, "the other presentation's sections are open");
}
