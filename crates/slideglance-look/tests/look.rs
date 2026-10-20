//! The look as an app holds it: the style made once and kept across frames, the UI fonts
//! from the app font set in the order viewer.md gives and made again only on a language
//! switch, the information-page widths against viewer.md's numbers, the icon textures
//! bounded, and every text the widgets show found in both languages.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::{FontFamily, Rect, pos2, vec2};
use slideglance_font::FontStyle;
use slideglance_l10n::Language;
use slideglance_look::fonts::{BOLD_FAMILY, bold, ui_fonts};
use slideglance_look::tokens::{CONTENT_WIDTH, NOTICE_WIDTH, PROSE_WIDTH, SIDE_GAP, SIDE_WIDTH};
use slideglance_look::widgets::page::{columns, notice_width, prose_width};
use slideglance_look::widgets::{
    Button, Checkbox, MenuItem, MenuKind, MessageBar, MessageKind, RecentEntry, StartPage,
    StatusSegment, TextField, ToolbarButton, toolbar_separator,
};
use slideglance_look::{Icon, Look, keys};

#[test]
fn the_ui_fonts_follow_viewer_md() {
    let app = common::app_fonts();
    let fonts = ui_fonts(&app, Language::Korean);
    let order: Vec<&str> = fonts.chain.iter().map(|(f, _)| *f).collect();
    assert_eq!(
        order,
        [
            "Selawik",
            "Noto Sans CJK KR",
            "Noto Sans CJK JP",
            "Noto Sans CJK SC",
            "Noto Sans CJK TC"
        ]
    );
    assert!(fonts.complete());
    let proportional = &fonts.definitions.families[&FontFamily::Proportional];
    assert_eq!(proportional[0], "Selawik Regular");
    assert_eq!(proportional[1], "Noto Sans CJK KR Regular");
    let bold_chain = &fonts.definitions.families[&bold()];
    assert_eq!(bold_chain[0], "Selawik Bold");
    assert_eq!(bold_chain[1], "Noto Sans CJK KR Bold");
    assert_eq!(BOLD_FAMILY, "slideglance-bold");
}

/// The pseudo language wraps every text in 「⟦」 and 「⟧」, which only STIX Two Math has: a chain
/// without it panics at the first text drawn.
#[test]
fn the_pseudo_language_chain_holds_the_face_of_its_brackets() {
    let app = common::app_fonts();
    let pseudo = ui_fonts(&app, Language::Pseudo);
    let korean = ui_fonts(&app, Language::Korean);
    assert_eq!(
        pseudo.chain.last().copied(),
        Some(("STIX Two Math", true)),
        "{:?}",
        pseudo.chain
    );
    assert!(korean.chain.iter().all(|(f, _)| *f != "STIX Two Math"));
    assert!(
        pseudo.definitions.families[&FontFamily::Proportional]
            .contains(&"STIX Two Math Regular".to_string())
    );
}

#[test]
fn the_ui_fonts_share_the_font_sets_bytes() {
    let app = common::app_fonts();
    let fonts = ui_fonts(&app, Language::Korean);
    let face = app
        .face("Noto Sans CJK KR", FontStyle::default())
        .expect("the Korean face reads");
    let data = &fonts.definitions.font_data["Noto Sans CJK KR Regular"];
    assert_eq!(
        data.bytes().as_ptr(),
        face.data().as_ptr(),
        "egui reads the set's buffer, not a copy"
    );
}

#[test]
fn the_fonts_are_made_again_only_when_the_language_changes() {
    let app = common::app_fonts();
    let ctx = egui::Context::default();
    let mut look = Look::new();
    look.set_fonts(&ctx, &app, Language::Korean);
    look.set_fonts(&ctx, &app, Language::Korean);
    assert_eq!(look.made().fonts, 1);
    look.set_fonts(&ctx, &app, Language::English);
    assert_eq!(look.made().fonts, 2);
}

#[test]
fn the_information_page_widths_are_viewer_mds() {
    assert_eq!(
        (
            CONTENT_WIDTH,
            PROSE_WIDTH,
            NOTICE_WIDTH,
            SIDE_WIDTH,
            SIDE_GAP
        ),
        (960.0, 720.0, 560.0, 360.0, 28.0)
    );
    let wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 900.0));
    let one = columns(wide, false);
    assert_eq!(one.content.width(), 960.0);
    assert_eq!(one.content.left(), 320.0);
    assert!(one.side.is_none());
    let two = columns(wide, true);
    assert_eq!(two.content.width(), 960.0);
    let side = two.side.expect("a side column");
    assert_eq!(side.width(), 360.0);
    assert_eq!(side.left() - two.content.right(), 28.0);
    assert_eq!(two.content.left(), (1600.0 - 1348.0) / 2.0);
    // A window narrower than the columns shrinks them.
    let narrow = Rect::from_min_size(pos2(0.0, 0.0), vec2(674.0, 900.0));
    let shrunk = columns(narrow, true);
    assert_eq!(shrunk.content.width(), 480.0);
    assert_eq!(shrunk.side.map(|s| s.width()), Some(180.0));
    assert_eq!(columns(narrow, false).content.width(), 674.0);
    assert_eq!(prose_width(960.0), 720.0);
    assert_eq!(prose_width(500.0), 500.0);
    assert_eq!(notice_width(1600.0), 560.0);
}

/// Every widget, drawn once, in `l10n`'s language.
fn every_widget(
    ui: &mut egui::Ui,
    look: &Look,
    l10n: &slideglance_l10n::Localizer,
    text: &mut String,
) {
    let t = |k| l10n.text(k);
    ui.add(ToolbarButton::new(
        look,
        Icon::FolderOpen,
        t(keys::LOOK_START_TITLE),
    ));
    ui.add(
        ToolbarButton::icon_only(look, Icon::Settings, t(keys::LOOK_START_TITLE)).enabled(false),
    );
    toolbar_separator(ui);
    ui.add(StatusSegment::indicator(
        look,
        Icon::Edit,
        t(keys::LOOK_RECENT_TITLE),
    ));
    MessageBar::new(look, l10n, MessageKind::Error, t(keys::LOOK_START_DROP))
        .action(t(keys::LOOK_START_BROWSE))
        .closable()
        .show(ui);
    ui.add(Button::primary(look, t(keys::LOOK_START_BROWSE)).icon(Icon::FolderOpen));
    ui.add(MenuItem::new(look, MenuKind::Dark, t(keys::LOOK_RECENT_LOCATION)).icon(Icon::Pen));
    ui.add(TextField::new(look, text, t(keys::LOOK_START_TITLE), 240.0).icon(Icon::Search));
    let mut on = true;
    ui.add(Checkbox::new(look, &mut on, t(keys::LOOK_RECENT_MODIFIED)));
    let recent = [RecentEntry {
        name: "Quarterly".to_string(),
        location: "~/Decks/quarterly".to_string(),
        modified: None,
    }];
    StartPage::new(look, l10n, &recent).show(ui);
}

/// Runs one frame of `ctx`, with no renderer to take its new textures.
fn frame_without_renderer(ctx: &egui::Context, add: impl FnMut(&mut egui::Ui)) {
    let mut out = ctx.run_ui(egui::RawInput::default(), add);
    out.textures_delta.clear();
}

#[test]
fn the_style_is_made_once_and_frames_make_nothing() {
    let ctx = egui::Context::default();
    let look = Look::new();
    look.apply(&ctx);
    let l10n = common::localizer(Language::Korean);
    let mut text = String::new();
    let mut style = None;
    let mut textures = None;
    for frame in 0..50 {
        frame_without_renderer(&ctx, |ui| every_widget(ui, &look, &l10n, &mut text));
        let now = ctx.global_style();
        if let Some(first) = &style {
            assert!(Arc::ptr_eq(first, &now), "frame {frame} replaced the style");
        }
        style.get_or_insert(now);
        // The icons are drawn in the first frame and only read after it.
        let held = look.textures();
        assert_eq!(
            *textures.get_or_insert(held),
            held,
            "frame {frame} drew an icon again"
        );
    }
    assert!(Arc::ptr_eq(
        style.as_ref().expect("a frame ran"),
        look.style()
    ));
    let made = look.made();
    assert_eq!((made.styles, made.applied), (1, 1));
    assert_eq!(made.icons as usize, look.textures());
    assert!(look.icon_failures().is_empty());
}

#[test]
fn the_widgets_find_every_text_in_both_languages() {
    for language in [Language::Korean, Language::English] {
        let ctx = egui::Context::default();
        let look = Look::new();
        let l10n = common::localizer(language);
        let mut text = String::new();
        frame_without_renderer(&ctx, |ui| every_widget(ui, &look, &l10n, &mut text));
        assert!(
            l10n.misses().is_empty(),
            "{language:?}: {:?}",
            l10n.misses()
        );
    }
}
