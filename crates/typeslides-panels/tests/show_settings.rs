//! The 「슬라이드 쇼」 section of an app's settings ([`ShowSettings`]) and the settings it changes
//! ([`ShowPrefs`]): which rows an app draws, what a choice hands back, and how a settings document
//! reads into them.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typeslides_panels::show::prefs::{BarSize, InkColour, ShowDisplay, ToolsBar};
use typeslides_panels::show::{ShowPrefs, ShowSettings};

/// A settings page of the section alone, whose app keeps what a choice hands back.
struct Page {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    dressed: bool,
    prefs: ShowPrefs,
    displays: Option<Vec<String>>,
    normal_tools: bool,
    changes: usize,
}

/// The page over `prefs` in English, of an app that shows on `displays` or, with none, on the
/// browser's screen; `normal_tools` is [`ShowSettings::with_normal_tools`].
fn page(prefs: ShowPrefs, displays: Option<&[&str]>, normal_tools: bool) -> Harness<'static, Page> {
    let page = Page {
        look: Look::new(),
        l10n: Localizer::new(
            Language::English,
            &[&typecore_look::RESOURCES, &typeslides_panels::RESOURCES],
        ),
        app: common::app_fonts(),
        dressed: false,
        prefs,
        displays: displays.map(|names| names.iter().map(|&name| name.to_owned()).collect()),
        normal_tools,
        changes: 0,
    };
    let mut h = Harness::builder()
        .with_size(vec2(760.0, 1000.0))
        .build_ui_state(
            |ui, page: &mut Page| {
                if !page.dressed {
                    let app = Arc::clone(&page.app);
                    page.look.set_fonts(ui.ctx(), &app, Language::English);
                    page.look.apply(ui.ctx());
                    page.dressed = true;
                }
                let mut rows = ShowSettings::new(&page.look, &page.l10n, &page.prefs);
                if let Some(displays) = &page.displays {
                    rows = rows.on_displays(displays);
                }
                if page.normal_tools {
                    rows = rows.with_normal_tools();
                }
                if let Some(changed) = rows.show(ui) {
                    page.prefs = changed;
                    page.changes += 1;
                }
            },
            page,
        );
    h.run();
    h
}

/// Presses the control named `name`.
fn press(h: &mut Harness<'static, Page>, name: &str) {
    h.get_by_label(name).click();
    h.run();
}

/// The display, the presenter view and its timer are rows of an app that shows on the displays
/// connected; the browser's page draws none of them and keeps the others.
#[test]
fn the_rows_of_the_displays_stand_where_the_app_names_its_displays() {
    let of_displays = [
        "Display for the slide show",
        "Use presenter view",
        "Start the timer when the show starts",
    ];
    let of_every_app = [
        "End with a black screen",
        "Show tools",
        "Toolbar size",
        "Show hidden slides",
        "Laser pointer color",
        "Pen color",
    ];
    let desktop = page(
        ShowPrefs::default(),
        Some(&["Built-in", "Projector"]),
        false,
    );
    let browser = page(ShowPrefs::default(), None, false);
    for name in of_displays {
        assert!(desktop.query_by_label(name).is_some(), "{name}");
        assert!(browser.query_by_label(name).is_none(), "{name}");
    }
    for name in of_every_app {
        assert!(desktop.query_by_label(name).is_some(), "{name}");
        assert!(browser.query_by_label(name).is_some(), "{name}");
    }
}

/// A choice hands back every setting with that one changed, once, and nothing while no row is
/// chosen.
#[test]
fn a_choice_hands_back_the_settings_with_that_one_changed() {
    let kept = ShowPrefs {
        pen_colour: InkColour::Green,
        ..ShowPrefs::default()
    };
    let mut h = page(kept.clone(), Some(&["Built-in", "Projector"]), false);
    assert_eq!(h.state().changes, 0, "drawing them changes nothing");
    press(&mut h, "End with a black screen");
    press(
        &mut h,
        "Display for the slide show: Automatic (a display other than the main one)",
    );
    press(&mut h, "Projector");
    press(&mut h, "Show tools: When the pointer moves");
    press(&mut h, "Never");
    press(&mut h, "Toolbar size: Medium");
    press(&mut h, "Large");
    let mut expected = ShowPrefs {
        end_black: false,
        show_display: ShowDisplay::Named("Projector".to_owned()),
        show_tools: ToolsBar::Never,
        ..kept
    };
    expected.show_bars.size = Some(BarSize::Large);
    assert_eq!(h.state().prefs, expected);
    assert_eq!(h.state().changes, 4, "one for each choice");
}

/// A display chosen before and not connected now stays the value shown, by its name.
#[test]
fn a_display_not_connected_stays_listed_by_its_name() {
    let prefs = ShowPrefs {
        show_display: ShowDisplay::Named("Hall".to_owned()),
        ..ShowPrefs::default()
    };
    let mut h = page(prefs, Some(&["Built-in"]), false);
    press(&mut h, "Display for the slide show: Hall");
    for name in ["Main display", "Built-in"] {
        assert!(h.query_by_label(name).is_some(), "{name}");
    }
}

/// The two descriptions that name the normal view's drawing tools and the menu's command stand in
/// an app that has them; another app's say what it has.
#[test]
fn the_descriptions_name_only_what_the_app_has() {
    let described = |h: &Harness<'static, Page>, name: &str| {
        let row = h.get_by_label(name);
        row.accesskit_node().description().map(|d| d.to_string())
    };
    let with = page(ShowPrefs::default(), None, true);
    let without = page(ShowPrefs::default(), None, false);
    for (name, of_tools, alone) in [
        (
            "Toolbar size",
            "The size of the show tools bar, the ink tools bar and the view tools bar.",
            "The size of the show tools bar and the ink tools bar.",
        ),
        (
            "Show hidden slides",
            "A slide show plays hidden slides too, in their places. It can also be changed from \
             the menu during a show.",
            "A slide show plays hidden slides too, in their places.",
        ),
    ] {
        assert_eq!(described(&with, name).as_deref(), Some(of_tools));
        assert_eq!(described(&without, name).as_deref(), Some(alone));
    }
}

/// A document written before a setting was kept reads it at the value a show starts with, and
/// what was written reads back as it was.
#[test]
fn a_document_reads_the_settings_it_does_not_hold_at_their_first_values() {
    let nothing: ShowPrefs = serde_json::from_str("{}").unwrap();
    assert_eq!(nothing, ShowPrefs::default());
    let some: ShowPrefs =
        serde_json::from_str(r#"{"pen_colour": "blue", "show_display": "main"}"#).unwrap();
    assert_eq!(
        some,
        ShowPrefs {
            pen_colour: InkColour::Blue,
            show_display: ShowDisplay::Main,
            ..ShowPrefs::default()
        }
    );
    let written = serde_json::to_string(&some).unwrap();
    assert_eq!(serde_json::from_str::<ShowPrefs>(&written).unwrap(), some);
}

/// A toolbar's place a document states past its edge is held to the edge, for the show's bars and
/// the normal view's alike.
#[test]
fn a_bar_placed_past_its_edge_is_held_to_it() {
    let mut prefs = ShowPrefs::default();
    prefs.show_bars.ink.along = 4.0;
    prefs.draw_bars.view.along = f32::NAN;
    prefs.bound();
    assert_eq!(prefs.show_bars.ink.along, 1.0);
    assert_eq!(prefs.draw_bars.view.along, 0.0);
}
