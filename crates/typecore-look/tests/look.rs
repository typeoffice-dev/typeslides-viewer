//! The look as an app holds it: the style made once and kept across frames, the UI fonts
//! from the app font set in the order viewer.md gives and made again only on a language
//! switch, the information-page widths against viewer.md's numbers, the icon textures
//! bounded, and every text the widgets show found in both languages.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::{
    FontDefinitions, FontFamily, FontId, RawInput, Rect, Theme, ThemePreference, pos2, vec2,
};
use slideglance_font::FontStyle;
use typecore_l10n::Language;
use typecore_look::fonts::{BOLD_FAMILY, SYMBOLS, base_fonts, bold, ui_fonts};
use typecore_look::palette::Palette;
use typecore_look::tokens::text;
use typecore_look::tokens::{CONTENT_WIDTH, NOTICE_WIDTH, PROSE_WIDTH, SIDE_GAP, SIDE_WIDTH};
use typecore_look::widgets::page::{columns, notice_width, prose_width};
use typecore_look::widgets::{
    Button, Checkbox, MenuItem, MenuKind, MessageBar, MessageKind, RecentEntry, RecentKind,
    StartPage, StatusSegment, TextField, ToolbarButton, toolbar_separator,
};
use typecore_look::{Icon, Look, keys};

use common::{copy, start_texts};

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
            "Noto Sans CJK TC",
            "STIX Two Math"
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

/// UI text stands on lines 1.2 times its size high, whatever its characters: egui takes the
/// line height of the chain's first face (Selawik, 2027 up and 431 down in 2048 units), so a
/// line of Hangul, Han, symbols or a mix is as high as one of Latin letters.
#[test]
fn ui_lines_are_one_point_two_times_the_size_whatever_the_characters() {
    let app = common::app_fonts();
    let ctx = egui::Context::default();
    ctx.set_fonts(ui_fonts(&app, Language::Korean).definitions.clone());
    let mut lines = Vec::new();
    let mut out = ctx.run_ui(RawInput::default(), |ui| {
        for size in [12.0_f32, 14.0, 16.0, 20.0] {
            for text in [
                "Quarterly",
                "분기 실적",
                "季度業績",
                "分期実績",
                "⌘⇧⌫",
                "분기 Q3 季度",
            ] {
                let galley = ui.painter().layout_no_wrap(
                    text.to_owned(),
                    FontId::new(size, FontFamily::Proportional),
                    egui::Color32::BLACK,
                );
                lines.push((size, text, galley.size().y));
            }
        }
    });
    out.textures_delta.clear();
    assert_eq!(lines.len(), 24);
    for (size, text, height) in &lines {
        assert!(
            (height - size * 1.2).abs() <= 0.5,
            "{text:?} at {size}: {height} high, not {}",
            size * 1.2
        );
    }
    for size in [12.0_f32, 14.0, 16.0, 20.0] {
        let heights: Vec<f32> = lines
            .iter()
            .filter(|(s, _, _)| *s == size)
            .map(|(_, _, h)| *h)
            .collect();
        assert!(
            heights.iter().all(|h| (h - heights[0]).abs() < 0.01),
            "at {size}: {heights:?}"
        );
    }
}

/// Every glyph the app writes that Selawik lacks has a face in every UI language's chain: the
/// shortcut notation's keys and arrows (viewer.md 「명령 목록」, written ⌃ ⌥ ⇧ ⌘), and the
/// brackets the pseudo language wraps every text in. The chain is read with the app font set's
/// faces alone, egui's own left out, so a glyph only egui's fallback face has fails.
#[test]
fn every_language_chain_draws_the_shortcut_notation_and_the_pseudo_brackets() {
    let app = common::app_fonts();
    let notation: String = "⌃⌥⇧⌘−↩⎋⌫←↑→↓⟦⟧,./+-"
        .chars()
        .chain('0'..='9')
        .chain('A'..='Z')
        .collect();
    let mut missing = Vec::new();
    for language in [Language::Korean, Language::English, Language::Pseudo] {
        let fonts = ui_fonts(&app, language);
        assert_eq!(
            fonts.chain.last().copied(),
            Some((SYMBOLS, true)),
            "{language:?}: {:?}",
            fonts.chain
        );
        let names: Vec<String> = fonts
            .chain
            .iter()
            .filter(|(_, read)| *read)
            .map(|(family, _)| format!("{family} Regular"))
            .collect();
        let mut own = FontDefinitions::empty();
        for n in &names {
            own.font_data
                .insert(n.clone(), Arc::clone(&fonts.definitions.font_data[n]));
        }
        own.families.insert(FontFamily::Proportional, names);
        let ctx = egui::Context::default();
        ctx.set_fonts(own);
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let font = FontId::proportional(text::BODY);
        for c in notation.chars() {
            if !ctx.fonts_mut(|f| f.has_glyph(&font, c)) {
                missing.push(format!("{language:?} U+{:04X} {c}", u32::from(c)));
            }
        }
    }
    assert!(missing.is_empty(), "no face draws: {missing:#?}");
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
    l10n: &typecore_l10n::Localizer,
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
        copy(l10n, "w-recent-title"),
    ));
    MessageBar::new(look, l10n, MessageKind::Error, copy(l10n, "w-start-drop"))
        .action(t(keys::LOOK_START_BROWSE))
        .closable()
        .show(ui);
    ui.add(Button::primary(look, t(keys::LOOK_START_BROWSE)).icon(Icon::FolderOpen));
    ui.add(MenuItem::new(look, MenuKind::Dark, t(keys::LOOK_RECENT_LOCATION)).icon(Icon::Pen));
    ui.add(TextField::new(look, text, t(keys::LOOK_START_TITLE), 240.0).icon(Icon::Search));
    let mut on = true;
    ui.add(Checkbox::new(look, &mut on, t(keys::LOOK_RECENT_MODIFIED)));
    let recent = [RecentEntry {
        kind: RecentKind::Pptx,
        name: "Quarterly".to_string(),
        location: "~/Decks/quarterly".to_string(),
        modified: None,
    }];
    StartPage::new(look, l10n, &recent, &start_texts(l10n)).show(ui);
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
    // A context the system tells no theme draws in the light one.
    assert!(Arc::ptr_eq(
        style.as_ref().expect("a frame ran"),
        look.style(Theme::Light)
    ));
    let made = look.made();
    assert_eq!((made.styles, made.applied), (2, 1));
    assert_eq!(made.icons as usize, look.textures());
    assert!(look.icon_failures().is_empty());
}

/// Switching the theme hands the context the look's other style, made when the look was, and
/// makes nothing: no style, no font, no icon. With the system's choice the context follows the
/// theme the system tells, frame by frame.
#[test]
fn a_theme_switch_hands_the_other_style_and_makes_nothing() {
    let ctx = egui::Context::default();
    let look = Look::new();
    look.apply(&ctx);
    let l10n = common::localizer(Language::Korean);
    let mut text = String::new();
    frame_without_renderer(&ctx, |ui| every_widget(ui, &look, &l10n, &mut text));
    let icons = look.made().icons;
    for theme in [Theme::Dark, Theme::Light, Theme::Dark] {
        ctx.set_theme(theme);
        frame_without_renderer(&ctx, |ui| every_widget(ui, &look, &l10n, &mut text));
        assert!(Arc::ptr_eq(&ctx.global_style(), look.style(theme)));
        assert_eq!(
            ctx.global_style().visuals.panel_fill,
            Palette::of(theme).chrome
        );
    }
    ctx.set_theme(ThemePreference::System);
    for system in [Theme::Dark, Theme::Light] {
        let input = RawInput {
            system_theme: Some(system),
            ..RawInput::default()
        };
        let mut out = ctx.run_ui(input, |ui| every_widget(ui, &look, &l10n, &mut text));
        out.textures_delta.clear();
        assert_eq!(ctx.theme(), system);
    }
    let made = look.made();
    assert_eq!((made.styles, made.applied, made.icons), (2, 1, icons));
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

/// Before the app font set gives the UI any face, or when it cannot be read, every family the
/// widgets use has a face for a space and the Latin letters: a family without one would draw
/// every space as a box, since the browser's fallback draws no white space.
#[test]
fn the_base_fonts_draw_a_space_in_every_family_the_widgets_use() {
    let ctx = egui::Context::default();
    Look::new().apply(&ctx);
    let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
    out.textures_delta.clear();
    let applied = ctx.fonts(|f| f.definitions().families.get(&bold()).cloned());
    assert_eq!(applied, base_fonts().families.get(&bold()).cloned());
    let mut missing = Vec::new();
    for font in [
        FontId::proportional(text::BODY),
        FontId::new(text::BODY, bold()),
    ] {
        for c in std::iter::once(' ').chain('A'..='Z').chain('a'..='z') {
            if !ctx.fonts_mut(|f| f.has_glyph(&font, c)) {
                missing.push(format!("{:?} {c:?}", font.family));
            }
        }
    }
    assert!(missing.is_empty(), "no base face draws: {missing:?}");
}
