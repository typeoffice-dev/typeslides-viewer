//! The slide list's rules (viewer.md 「창 구성」 슬라이드 목록): its previews stand at the
//! deck's slide size whatever state the first slide is in.

use crate::support;

use std::time::{Duration, Instant};
use typeslides_panels::keys::VIEWER_SLIDE_POSITION;

use egui::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{Framed, deck_in, framed, framed_unrun, scratch, settle, viewer_in};
use typecore_app::AppCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Args, Language, Localizer};
use typeslides_panels::keys::{
    VIEWER_SLIDES_STATE_ADVANCES, VIEWER_SLIDES_STATE_HIDDEN, VIEWER_SLIDES_STATE_MOTION,
};
use typeslides_viewer::{THUMBNAIL_WIDTH, View, resources};

/// The first list item's height: the preview of the first slide (its number beside it).
fn first_preview_height(h: &egui_kittest::Harness<'static, support::Framed>) -> f32 {
    h.query_all_by_role(Role::ListItem)
        .map(|n| n.rect())
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the slide list has items")
        .height()
}

/// A 4:3 deck's list stands its previews 4:3 from the first frame, while its first slide is not
/// drawn yet, and keeps them so once it is: the pending slide does not stand at a default size.
#[test]
fn the_list_stands_its_previews_at_the_decks_size_before_the_first_slide_is_drawn() {
    let dir = scratch("rules-list-pending-size");
    let deck = deck_in(&dir, "분기 보고");
    let entry = deck.join("deck.tsx");
    let source = std::fs::read_to_string(&entry).unwrap();
    let wide = r#"slideSize={{ width: "33.867cm", height: "19.05cm" }}"#;
    assert!(source.contains(wide));
    std::fs::write(
        &entry,
        source.replace(
            wide,
            r#"slideSize={{ width: "25.4cm", height: "19.05cm" }}"#,
        ),
    )
    .unwrap();
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = framed_unrun(viewer, Language::Korean, (1280.0, 800.0), 0.25);
    h.step();
    let expected = THUMBNAIL_WIDTH * 0.75;
    let first = first_preview_height(&h);
    assert!(
        (first - expected).abs() < 1.0,
        "the first frame stands the preview {first} high, a 4:3 slide at the list's width is {expected}"
    );
    settle(&mut h, |s| &s.viewer);
    let settled = first_preview_height(&h);
    assert!((settled - expected).abs() < 1.0, "drawn: {settled}");
}

/// The window's slide count and hidden marks come from the session's build each time it draws:
/// when a writer removes the hidden slide from the deck, the position reads one slide fewer and
/// no tile is marked hidden, the new section has its header and the notes read the new text,
/// with nothing the viewer kept of the old deck in the way.
#[test]
fn the_slide_count_and_hidden_marks_follow_the_decks_build() {
    let dir = scratch("rules-list-no-copy");
    let deck = deck_in(&dir, "분기 보고");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    let l10n = Localizer::new(Language::Korean, &resources());
    let position = |count: f64| {
        l10n.text_with(
            VIEWER_SLIDE_POSITION,
            &Args::new().number("number", 1.0).number("count", count),
        )
        .as_str()
        .to_owned()
    };
    let hidden = l10n.text(VIEWER_SLIDES_STATE_HIDDEN).as_str().to_owned();
    let hidden_tiles = |h: &egui_kittest::Harness<'static, Framed>| {
        h.query_all_by_role(Role::ListItem)
            .filter(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.contains(&hidden))
            })
            .count()
    };
    assert_eq!(
        h.query_all_by_label(&position(3.0)).count(),
        1,
        "three slides"
    );
    assert_eq!(hidden_tiles(&h), 1, "the third slide is hidden");

    assert_eq!(
        h.state().viewer.notes().as_deref(),
        Some("Open with the regions."),
        "the notes of the first slide"
    );
    assert_eq!(h.query_all_by_label("Reports").count(), 0, "no section yet");
    let entry = deck.join("deck.tsx");
    let source = std::fs::read_to_string(&entry).unwrap();
    let source = source
        .replace("    <Aside />\n", "")
        .replace("import Aside from \"./slides/aside\";\n", "")
        .replace(
            "    <Words />\n    <Columns />\n",
            "    <Section name=\"Reports\">\n      <Words />\n      <Columns />\n    </Section>\n",
        )
        .replace(
            "import { Presentation }",
            "import { Presentation, Section }",
        );
    std::fs::write(&entry, source).unwrap();
    let words = deck.join("slides/words.tsx");
    let text = std::fs::read_to_string(&words).unwrap();
    std::fs::write(
        &words,
        text.replace("Open with the regions.", "Close with the regions."),
    )
    .unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    while h.query_all_by_label(&position(2.0)).count() == 0 {
        assert!(Instant::now() < end, "the writer's change never showed");
        std::thread::sleep(Duration::from_millis(25));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
    settle(&mut h, |s| &s.viewer);
    assert_eq!(h.query_all_by_label(&position(3.0)).count(), 0);
    assert_eq!(hidden_tiles(&h), 0, "no slide is hidden any more");
    assert_eq!(
        h.query_all_by_label("Reports").count(),
        1,
        "the new section's header"
    );
    assert_eq!(
        h.state().viewer.notes().as_deref(),
        Some("Close with the regions."),
        "the new notes"
    );
}

/// The list says which slides have a transition or animations, as their star shows; the sorter
/// also says after how long such a slide moves on by itself.
#[test]
fn the_slides_with_motion_are_named_in_the_list_and_the_sorter() {
    let dir = scratch("rules-list-motion");
    let deck = deck_in(&dir, "분기 보고");
    let words = deck.join("slides/words.tsx");
    let text = std::fs::read_to_string(&words).unwrap();
    let still = r#"<Slide layout="title-content" key="words">"#;
    assert!(text.contains(still));
    let moving = r#"<Slide layout="title-content" key="words" transition={{ fade: true, spd: "med", advTm: "5000" }}>"#;
    std::fs::write(&words, text.replace(still, moving)).unwrap();
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, (1280.0, 800.0));
    settle(&mut h, |s| &s.viewer);
    let l10n = Localizer::new(Language::Korean, &resources());
    let motion = l10n.text(VIEWER_SLIDES_STATE_MOTION).as_str().to_owned();
    let advances = l10n
        .text_with(
            VIEWER_SLIDES_STATE_ADVANCES,
            &Args::new().text("time", "00:05"),
        )
        .as_str()
        .to_owned();
    let said = |h: &egui_kittest::Harness<'static, Framed>, words: &str| -> Vec<bool> {
        let mut tiles: Vec<_> = h.query_all_by_role(Role::ListItem).collect();
        tiles.sort_by(|a, b| {
            let (a, b) = (a.rect(), b.rect());
            (a.top(), a.left())
                .partial_cmp(&(b.top(), b.left()))
                .expect("a tile stands somewhere")
        });
        let holds = |label: Option<String>| label.is_some_and(|l| l.contains(words));
        tiles
            .iter()
            .map(|n| holds(n.accesskit_node().label()))
            .collect()
    };
    assert_eq!(said(&h, &motion), [true, false, false], "the slide list");
    assert_eq!(said(&h, &advances), [false; 3], "the list has no times");
    h.state_mut().viewer.set_view(View::Sorter);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(said(&h, &motion), [true, false, false], "the sorter");
    assert_eq!(said(&h, &advances), [true, false, false], "its times");
}
