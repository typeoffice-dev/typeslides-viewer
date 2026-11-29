//! The UI font chain and the fonts report (viewer.md 「UI 글꼴」 and 「상태와 문구」 글꼴 대체): a font
//! group the app does not include enters the UI's fallback fonts only once it is fetched, and
//! with the installed fonts read the report counts the families the machine does not have
//! either, drawn slides only.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use slideglance_session::SlidesSession;
use std::sync::Arc;
use std::time::Instant;

use egui::{Context, FontFamily};
use slideglance_font::AppFonts;
use slideglance_look::fonts::{CJK, UiFonts, ui_fonts};
use slideglance_viewer::font_store::FontStore;
use slideglance_viewer::{View, Viewer};
use support::live::{DECK_FACE, Live, drawn_at, font_deck, frame_at};
use support::{common, fonts_with, installed_in, scratch, viewer_in};
use typecore_l10n::Language;
use typecore_session::Session;

/// Whether the UI fonts made hold the regular face of `family`.
fn holds(fonts: &UiFonts, family: &str) -> bool {
    fonts
        .definitions
        .font_data
        .contains_key(&format!("{family} Regular"))
}

/// The groups the app does not include are not in the UI's fallback fonts: the families of the
/// Noto Sans CJK a group not fetched holds are absent from the chain, and enter it once the
/// group's files are given to the store.
#[test]
fn a_group_not_in_the_app_enters_the_ui_fonts_once_it_is_fetched() {
    let dir = scratch("rules-f-ui-fonts");
    let store = support::shipped_store(&dir);
    let fonts = AppFonts::new(store.clone()).expect("the lock reads");
    let before = ui_fonts(&fonts, Language::Korean);
    let missing: Vec<&str> = CJK
        .iter()
        .copied()
        .filter(|family| !holds(&before, family))
        .collect();
    assert!(
        !missing.is_empty(),
        "the app's own set leaves a Noto Sans CJK family to fetch: {:?}",
        before.chain
    );
    for family in &missing {
        let proportional = &before.definitions.families[&FontFamily::Proportional];
        assert!(
            !proportional.iter().any(|name| name.starts_with(family)),
            "{family} is in the chain before it is fetched"
        );
    }
    // Fetch every group the app does not include.
    for group in fonts_groups_not_shipped(&store) {
        for file in &group {
            let bytes = std::fs::read(support::font_dir().join(file)).unwrap();
            store.take(file, Arc::new(bytes)).expect("the pinned file");
        }
    }
    let after = ui_fonts(&fonts, Language::Korean);
    for family in &missing {
        assert!(
            holds(&after, family),
            "{family} joins the chain once fetched"
        );
    }
}

/// The files of each group of the lock the store did not link as the app's own.
fn fonts_groups_not_shipped(store: &FontStore) -> Vec<Vec<String>> {
    store
        .groups()
        .iter()
        .filter(|g| !g.essential)
        .map(|g| g.files.clone())
        .collect()
}

/// The report counts a family the deck names and no font of the app or the machine answers,
/// once; the installed face answers its family so it counts for nothing. A slide not drawn yet
/// adds its families after it is drawn.
#[test]
fn the_installed_fonts_keep_the_report_from_counting_what_the_machine_has() {
    // The face the deck's slide names stands among the installed fonts.
    let dir = scratch("rules-f-report-installed");
    let (deck, installed) = installed_in(&dir);
    let with_installed = Live::build(deck, View::Normal, fonts_with(installed), |_| {});
    let report = with_installed.viewer.font_report();
    assert!(
        report.substituted.iter().all(|s| s.requested != DECK_FACE),
        "{:?}",
        report.substituted
    );
    assert!(
        report.installed.iter().any(|i| i.requested == DECK_FACE),
        "{:?}",
        report.installed
    );

    // The same face is nowhere on the machine.
    let dir = scratch("rules-f-report-missing");
    let (deck, _face) = font_deck(&dir, "deck");
    let without = Live::build(deck, View::Normal, common::app_fonts(), |_| {});
    let report = without.viewer.font_report();
    assert!(
        report.substituted.iter().any(|s| s.requested == DECK_FACE),
        "{:?}",
        report.substituted
    );
    assert!(report.count() >= 1);

    // Before a slide is drawn the report holds none of its fonts.
    let dir = scratch("rules-f-report-undrawn");
    let (deck, _face) = font_deck(&dir, "deck");
    let mut viewer = Viewer::new(Session::view(&deck, Some(common::app_fonts())).unwrap());
    assert_eq!(viewer.font_report().count(), 0);
    let ctx = Context::default();
    frame_at(&ctx, &mut viewer, Instant::now());
    drawn_at(&ctx, &mut viewer, Instant::now());
    assert!(
        viewer.font_report().count() >= 1,
        "after it is drawn it adds its fonts"
    );
    let _ = viewer_in;
}
