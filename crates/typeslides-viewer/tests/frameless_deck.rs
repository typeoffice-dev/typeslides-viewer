//! What a frameless viewer says of the deck's content: the facts of the deck and of each slide,
//! the outline, the notes, and the slides a build changed.

use crate::support;

use support::link_deck::{exported, rewrite};
use support::{deck_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::opening::OpeningCore;
use typecore_app::refusal::RefusalCore;
use typeslides_viewer::Viewer;
use typeslides_viewer::frameless::TransitionInfo;

/// A frameless viewer of the canvas's test deck: 「words」 with notes, 「columns」, and 「hidden」.
fn opened(name: &str) -> Viewer {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    v.set_frameless(true);
    v.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut v);
    v
}

#[test]
fn the_deck_and_each_slide_state_their_facts() {
    let v = opened("frameless-deck-info");
    let deck = v.deck_info().expect("a built deck");
    assert_eq!(deck.slides, 3);
    assert!(
        deck.size.0 > deck.size.1 && deck.size.1 > 0.0,
        "{:?}",
        deck.size
    );

    let first = v.slide_info(0).unwrap();
    assert_eq!(first.slide, 0);
    assert_eq!(first.key, "words");
    assert_eq!(first.title.as_deref(), Some("Quarterly report"));
    assert!(first.layout.is_some(), "the layout has a name");
    assert!(first.has_notes && !first.has_media && !first.hidden);
    assert!(v.slide_info(2).unwrap().hidden, "the third slide is hidden");
    assert!(!v.slide_info(1).unwrap().has_notes);
    assert_eq!(v.slide_info(3), None, "a slide the deck lacks");
}

#[test]
fn a_slide_without_a_transition_states_its_layouts() {
    let above = r#"</p:cSld><p:transition spd="slow"><p:push dir="u"/></p:transition>"#;
    let package = rewrite(exported(), |name, data| {
        if !name.starts_with("ppt/slideLayouts/slideLayout") {
            return data;
        }
        let text = String::from_utf8(data).expect("utf-8");
        assert!(!text.contains("<p:clrMapOvr>"), "{name}");
        text.replacen("</p:cSld>", above, 1).into_bytes()
    });
    let mut v = viewer_in(&scratch("frameless-layout-transition"));
    v.set_frameless(true);
    assert!(v.open_bytes("deck.pptx", package, Some(support::common::app_fonts())));
    support::opened(&mut v);
    let push = TransitionInfo {
        kind: "push".to_owned(),
        duration: 1000,
    };
    assert_eq!(v.slide_info(1).unwrap().transition, Some(push));
}

#[test]
fn the_outline_lists_every_slide_with_its_words_and_notes() {
    let v = opened("frameless-outline");
    let outline = v.outline();
    assert_eq!(outline.len(), 3);
    assert_eq!(outline[0].info, v.slide_info(0).unwrap());
    assert!(outline[0].texts.iter().any(|t| t == "Quarterly report"));
    assert!(outline[0].texts.iter().any(|t| t.starts_with("Sales grew")));
    assert_eq!(outline[0].notes, ["Open with the regions."]);
    assert!(outline[1].notes.is_empty());
}

#[test]
fn the_notes_come_as_paragraphs_of_runs() {
    let v = opened("frameless-notes");
    let notes = v.slide_notes(0).expect("a slide the deck has");
    assert_eq!(notes.len(), 1);
    let text: String = notes[0].runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text, "Open with the regions.");
    assert_eq!(
        v.slide_notes(1),
        Some(Vec::new()),
        "no notes is an empty list"
    );
    assert_eq!(v.slide_notes(9), None);
}

#[test]
fn a_build_names_the_slides_it_changed() {
    let mut v = opened("frameless-changes");
    let opened_deck = v.take_deck_changes();
    assert!(opened_deck.all, "a deck just opened has every slide new");
    assert!(v.take_deck_changes().is_empty(), "taken once");
}

#[test]
fn hiding_a_slide_changes_that_slide_only() {
    use std::time::{Duration, Instant};
    use typeslides_viewer::frameless::CallArgs;
    let mut v = opened("frameless-changes-hide");
    v.take_deck_changes();
    v.go_to(1);
    let ctx = egui::Context::default();
    v.run_by_id(&ctx, "hide-slide", &CallArgs::none()).unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    let changes = loop {
        std::thread::sleep(Duration::from_millis(5));
        v.logic(&ctx);
        let changes = v.take_deck_changes();
        if !changes.is_empty() {
            break changes;
        }
        assert!(Instant::now() < end, "the build never landed");
    };
    assert!(!changes.all, "one slide's edit is not every slide's");
    assert_eq!(changes.slides, [1]);
    assert!(v.slide_info(1).unwrap().hidden);
}
