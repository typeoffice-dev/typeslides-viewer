//! The slide list's rules (viewer.md 「창 구성」 슬라이드 목록): its previews stand at the
//! deck's slide size whatever state the first slide is in.

mod support;

use egui::Role;
use egui_kittest::kittest::Queryable;
use slideglance_l10n::Language;
use slideglance_viewer::THUMBNAIL_WIDTH;
use support::{deck_in, framed_unrun, scratch, settle, viewer_in};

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
