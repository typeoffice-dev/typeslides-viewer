//! Selecting an element and its words in the normal view, and the copy commands, drawn and
//! driven as a user drives them (viewer.md 「텍스트 선택과 복사」), each frame kept as a
//! snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 요소 선택」 | `select_element` |
//! | 「뷰어 · 텍스트 선택」 | `select_text` |
//! | 「뷰어 · 요소 바로 가기 메뉴」 | `select_menu` |
//! | 「뷰어 · 슬라이드 바로 가기 메뉴」 | `select_slide_menu` |
//! | 「뷰어 · 붙여 넣은 위치로 이동」 | `paste_jumped` |
//! | 「뷰어 · 위치가 아닌 텍스트」 | `paste_invalid` |
//! | 「뷰어 · 위치를 찾지 못함」 | `paste_not_found` |
//! | 「뷰어 · 바뀐 슬라이드로 이동」 | `paste_changed` |
//!
//! The slide is the canvas's test deck's first, 「words」: the text box `words/1` at 2 cm, 5 cm,
//! 9 cm by 6 cm, whose first paragraph starts 「Sales grew」. Points on the slide are slide px
//! (1280 by 720) mapped onto the rectangle the slide's node publishes.

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use egui::{Event, Modifiers, OutputCommand, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_doc::{Locator, LocatorElement};
use slideglance_panels::keys::VIEWER_SLIDES_SHOWN;
use slideglance_viewer::commands::Command;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::hosts::HostsCore;
use slideglance_viewer::keys::{
    VIEWER_COMMAND_COPY_LOCATION, VIEWER_COMMAND_COPY_SLIDE_LOCATION, VIEWER_COMMAND_COPY_TEXT,
    VIEWER_LOCATOR_CHANGED, VIEWER_LOCATOR_INVALID, VIEWER_LOCATOR_NOT_FOUND,
};
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{Viewer, resources};
use support::{Framed, deck_in, framed, framed_stepping, pptx_in, scratch, viewer_in};
use typecore_commands::CoreCommand;
use typecore_l10n::{Args, Language, Localizer};
use typecore_look::widgets::MessageKind;

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The note's whole text, as 「텍스트 복사」 copies it.
const NOTE: &str = "Sales grew in every region this quarter, led by the north.\nCosts held.";

fn text(language: Language, key: typecore_l10n::Key) -> String {
    Localizer::new(language, &resources())
        .text(key)
        .as_str()
        .to_owned()
}

fn deck_viewer(name: &str) -> Viewer {
    let dir = scratch(name);
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut viewer);
    viewer
}

fn harness(name: &str, language: Language) -> Harness<'static, Framed> {
    let mut h = framed(deck_viewer(name), language, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    h
}

/// The rectangle the first slide is drawn in.
fn slide_rect(h: &Harness<'static, Framed>, language: Language) -> Rect {
    let name = Localizer::new(language, &resources())
        .text_with(VIEWER_SLIDES_SHOWN, &Args::new().number("number", 1.0))
        .as_str()
        .to_owned();
    h.get_by_label(&name).rect()
}

/// The screen point of the slide px `(x, y)`.
fn at(h: &Harness<'static, Framed>, x: f32, y: f32) -> Pos2 {
    let r = slide_rect(h, Language::Korean);
    r.min + vec2(x, y) * (r.width() / 1280.0)
}

/// The start of the note's first line, its middle down, in slide px.
const LINE: (f32, f32) = (88.0, 207.0);
/// A point of the note's box under its words.
const BELOW_WORDS: (f32, f32) = (380.0, 395.0);

fn press(h: &mut Harness<'static, Framed>, p: Pos2, button: PointerButton) {
    h.hover_at(p);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: p,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
}

fn drag(h: &mut Harness<'static, Framed>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
}

/// The text the last frame put on the clipboard.
fn copied(h: &Harness<'static, Framed>) -> Option<String> {
    h.output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
}

fn copy(h: &mut Harness<'static, Framed>) -> Option<String> {
    h.event(Event::Copy);
    h.step();
    let out = copied(h);
    h.run();
    out
}

fn select_element(h: &mut Harness<'static, Framed>) {
    let p = at(h, BELOW_WORDS.0, BELOW_WORDS.1);
    press(h, p, PointerButton::Primary);
}

fn select_words(h: &mut Harness<'static, Framed>) {
    let from = at(h, LINE.0 + 2.0, LINE.1);
    let to = at(h, LINE.0 + 70.0, LINE.1);
    drag(h, from, to);
}

#[test]
fn a_press_selects_the_element_and_copy_takes_its_text() {
    let mut h = harness("select-element", Language::Korean);
    assert!(
        !h.state().viewer.enabled(Command::Core(CoreCommand::Copy)),
        "nothing selected"
    );
    assert_eq!(copy(&mut h), None);
    select_element(&mut h);
    assert_eq!(h.state().viewer.canvas().edit.selected.len(), 1);
    assert!(h.state().viewer.enabled(Command::Core(CoreCommand::Copy)));
    assert_eq!(copy(&mut h).as_deref(), Some(NOTE));
    // A press on nothing clears the selection.
    let p = at(&h, 1200.0, 700.0);
    press(&mut h, p, PointerButton::Primary);
    assert!(!h.state().viewer.enabled(Command::Core(CoreCommand::Copy)));
}

#[test]
fn a_drag_selects_words_and_copy_takes_them() {
    let mut h = harness("select-words", Language::Korean);
    select_words(&mut h);
    let words = copy(&mut h).expect("words copied");
    assert!(words.starts_with("Sales"), "{words:?}");
    assert!(
        NOTE.starts_with(&words) && words.len() < NOTE.len(),
        "{words:?}"
    );
}

#[test]
fn a_double_click_selects_a_word() {
    let mut h = framed_stepping(
        deck_viewer("select-word"),
        Language::Korean,
        WINDOW,
        1.0 / 60.0,
    );
    support::settle(&mut h, |s| &s.viewer);
    let p = at(&h, LINE.0 + 12.0, LINE.1);
    h.hover_at(p);
    h.run();
    // Two presses a sixtieth of a second apart: a double click.
    for pressed in [true, false, true, false] {
        h.event(Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
    assert_eq!(copy(&mut h).as_deref(), Some("Sales "));
}

#[test]
fn the_element_menu_copies_its_text_and_its_location() {
    let mut h = harness("select-menu", Language::Korean);
    let p = at(&h, BELOW_WORDS.0, BELOW_WORDS.1);
    press(&mut h, p, PointerButton::Secondary);
    let row = text(Language::Korean, VIEWER_COMMAND_COPY_TEXT);
    h.get_by_label(&row).click();
    h.step();
    assert_eq!(copied(&h).as_deref(), Some(NOTE));
    h.run();
    assert!(
        h.query_by_label(&row).is_none(),
        "a pressed row closes the menu"
    );
    press(&mut h, p, PointerButton::Secondary);
    h.get_by_label(&text(Language::Korean, VIEWER_COMMAND_COPY_LOCATION))
        .click();
    h.step();
    let location = copied(&h).expect("a location copied");
    let parsed: Locator = location.parse().expect("the locator reads back");
    assert_eq!(parsed.to_string(), location);
    h.run();
    // Escape closes an open menu.
    press(&mut h, p, PointerButton::Secondary);
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.query_by_label(&row).is_none());
}

#[test]
fn moving_to_another_slide_drops_the_selection() {
    let mut h = harness("select-move", Language::Korean);
    select_element(&mut h);
    h.state_mut().viewer.go_to(1);
    h.run();
    assert!(!h.state().viewer.enabled(Command::Core(CoreCommand::Copy)));
}

#[test]
fn element_snapshot() {
    let mut h = harness("select-element-shot", Language::Korean);
    select_element(&mut h);
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("select_element");
}

#[test]
fn text_snapshot() {
    let mut h = harness("select-text-shot", Language::Korean);
    select_words(&mut h);
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("select_text");
}

#[test]
fn menu_snapshot() {
    let mut h = harness("select-menu-shot", Language::Korean);
    let p = at(&h, BELOW_WORDS.0, BELOW_WORDS.1);
    press(&mut h, p, PointerButton::Secondary);
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("select_menu");
}

/// A point of the first slide where no element is, in slide px.
const NOTHING: (f32, f32) = (1200.0, 700.0);

/// The text the menu row `key` puts on the clipboard, the menu opened by a secondary press at
/// the slide px `(x, y)`.
fn copy_from_menu(
    h: &mut Harness<'static, Framed>,
    (x, y): (f32, f32),
    key: typecore_l10n::Key,
) -> Option<String> {
    let p = at(h, x, y);
    press(h, p, PointerButton::Secondary);
    h.get_by_label(&text(Language::Korean, key)).click();
    h.step();
    let out = copied(h);
    h.run();
    out
}

/// Pastes `text` on the slide as ⌘V does while no text field has the keyboard.
fn paste(h: &mut Harness<'static, Framed>, text: &str) {
    h.event(Event::Paste(text.to_string()));
    h.run();
    support::settle(h, |s| &s.viewer);
}

/// The kind and the message key of the bar the viewer shows.
fn bar(h: &Harness<'static, Framed>) -> Option<(MessageKind, typecore_l10n::Key)> {
    let bar = h.state().viewer.bar()?;
    Some((bar.kind, bar.message.key))
}

#[test]
fn the_slide_menu_copies_the_slide_location() {
    let mut h = harness("select-slide-menu", Language::Korean);
    let location = copy_from_menu(&mut h, NOTHING, VIEWER_COMMAND_COPY_SLIDE_LOCATION)
        .expect("a slide location copied");
    let parsed: Locator = location.parse().expect("the locator reads back");
    assert_eq!(parsed.to_string(), location);
    assert_eq!(parsed.key.as_deref(), Some("words"), "{location}");
    assert_eq!(parsed.slide, Some(1));
    assert_eq!(parsed.element, None, "{location}");
    assert!(
        parsed.file.is_some_and(|f| f.ends_with(".tsx")),
        "{location}"
    );
    assert!(
        h.query_by_label(&text(Language::Korean, VIEWER_COMMAND_COPY_TEXT))
            .is_none(),
        "the slide menu has no element rows"
    );
}

#[test]
fn the_element_menu_copies_the_slide_location_too() {
    let mut h = harness("select-menu-slide", Language::Korean);
    let slide = copy_from_menu(&mut h, NOTHING, VIEWER_COMMAND_COPY_SLIDE_LOCATION).unwrap();
    let from_element =
        copy_from_menu(&mut h, BELOW_WORDS, VIEWER_COMMAND_COPY_SLIDE_LOCATION).unwrap();
    assert_eq!(from_element, slide);
}

#[test]
fn a_viewed_pptx_is_named_by_its_file_and_slide_identifiers() {
    let dir = scratch("select-pptx");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&pptx_in(&dir, "quarterly.pptx"));
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    let slide = copy_from_menu(&mut h, NOTHING, VIEWER_COMMAND_COPY_SLIDE_LOCATION).unwrap();
    assert!(slide.starts_with("quarterly.pptx#sld"), "{slide}");
    let element = copy_from_menu(&mut h, BELOW_WORDS, VIEWER_COMMAND_COPY_LOCATION).unwrap();
    let parsed: Locator = element.parse().unwrap();
    assert!(
        matches!(parsed.element, Some(LocatorElement::Shape(_))),
        "{element}"
    );
    assert!(element.starts_with("quarterly.pptx#sld"), "{element}");
    // The locator goes back to its slide and element from another slide.
    let selected = h.state().viewer.canvas().edit.selected.clone();
    h.state_mut().viewer.go_to(2);
    h.run();
    paste(&mut h, &element);
    assert_eq!(h.state().viewer.slide(), 0);
    assert_eq!(h.state().viewer.canvas().edit.selected, selected);
}

#[test]
fn a_pasted_locator_goes_to_its_slide_and_selects_its_element() {
    let mut h = harness("paste-jump", Language::Korean);
    select_element(&mut h);
    let selected = h.state().viewer.canvas().edit.selected.clone();
    let element = copy_from_menu(&mut h, BELOW_WORDS, VIEWER_COMMAND_COPY_LOCATION).unwrap();
    h.state_mut().viewer.go_to(2);
    h.run();
    assert!(h.state().viewer.canvas().edit.selected.is_empty());
    // Within a sentence, as a person pastes it from a message.
    paste(&mut h, &format!("please fix {element} today"));
    assert_eq!(h.state().viewer.slide(), 0);
    assert_eq!(h.state().viewer.canvas().edit.selected, selected);
    assert_eq!(bar(&h), None, "a slide unchanged says nothing");
    assert!(
        h.state().viewer.enabled(Command::Core(CoreCommand::Copy)),
        "the element is selected"
    );
    // A slide locator goes to the slide and selects nothing.
    let slide = copy_from_menu(&mut h, NOTHING, VIEWER_COMMAND_COPY_SLIDE_LOCATION).unwrap();
    h.state_mut().viewer.go_to(1);
    h.run();
    paste(&mut h, &slide);
    assert_eq!(h.state().viewer.slide(), 0);
    assert!(h.state().viewer.canvas().edit.selected.is_empty());
}

#[test]
fn a_text_that_is_no_locator_or_finds_nothing_changes_nothing() {
    let mut h = harness("paste-nothing", Language::Korean);
    h.state_mut().viewer.go_to(1);
    h.run();
    paste(&mut h, "just some words");
    assert_eq!(h.state().viewer.slide(), 1);
    assert_eq!(
        bar(&h),
        Some((MessageKind::Warning, VIEWER_LOCATOR_INVALID))
    );
    paste(&mut h, "slides/gone.tsx:3#gone/title");
    assert_eq!(h.state().viewer.slide(), 1);
    assert_eq!(
        bar(&h),
        Some((MessageKind::Warning, VIEWER_LOCATOR_NOT_FOUND))
    );
    // An element the slide does not have finds nothing either.
    paste(&mut h, "slides/words.tsx:3#words/nothing-here");
    assert_eq!(h.state().viewer.slide(), 1);
    assert_eq!(
        bar(&h),
        Some((MessageKind::Warning, VIEWER_LOCATOR_NOT_FOUND))
    );
}

#[test]
fn a_slide_changed_since_the_copy_is_gone_to_with_a_notice() {
    let mut h = harness("paste-changed", Language::Korean);
    let slide = copy_from_menu(&mut h, NOTHING, VIEWER_COMMAND_COPY_SLIDE_LOCATION).unwrap();
    let mut locator: Locator = slide.parse().unwrap();
    locator.hash = Some("000000000000".into());
    h.state_mut().viewer.go_to(2);
    h.run();
    paste(&mut h, &locator.to_string());
    assert_eq!(h.state().viewer.slide(), 0);
    assert_eq!(bar(&h), Some((MessageKind::Info, VIEWER_LOCATOR_CHANGED)));
}

#[test]
fn a_paste_into_a_text_field_is_left_to_it() {
    let mut h = harness("paste-field", Language::Korean);
    let slide = copy_from_menu(&mut h, NOTHING, VIEWER_COMMAND_COPY_SLIDE_LOCATION).unwrap();
    h.state_mut().viewer.go_to(2);
    h.run();
    let ctx = h.ctx.clone();
    h.state_mut()
        .viewer
        .run(&ctx, Command::Core(CoreCommand::Find));
    h.run();
    paste(&mut h, &slide);
    assert_eq!(h.state().viewer.slide(), 2, "the find field took the paste");
}

#[test]
fn slide_menu_snapshot() {
    let mut h = harness("select-slide-menu-shot", Language::Korean);
    let p = at(&h, NOTHING.0, NOTHING.1);
    press(&mut h, p, PointerButton::Secondary);
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("select_slide_menu");
}

#[test]
fn paste_snapshots() {
    let mut h = harness("paste-shots", Language::Korean);
    let element = copy_from_menu(&mut h, BELOW_WORDS, VIEWER_COMMAND_COPY_LOCATION).unwrap();
    h.state_mut().viewer.go_to(2);
    h.run();
    paste(&mut h, &element);
    h.snapshot("paste_jumped");
    h.state_mut().viewer.go_to(2);
    h.run();
    paste(&mut h, "just some words");
    h.snapshot("paste_invalid");
    paste(&mut h, "slides/gone.tsx:3#gone/title");
    h.snapshot("paste_not_found");
    let mut locator: Locator = element.parse().unwrap();
    locator.hash = Some("000000000000".into());
    h.state_mut().viewer.go_to(2);
    h.run();
    paste(&mut h, &locator.to_string());
    h.snapshot("paste_changed");
}

/// The element's menu fits in the pseudo language, Korean and English.
#[test]
fn every_select_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        let mut h = framed(
            deck_viewer(&format!("select-fits-{language:?}")),
            language,
            WINDOW,
        );
        support::settle(&mut h, |s| &s.viewer);
        let r = slide_rect(&h, language);
        let p = r.min + vec2(BELOW_WORDS.0, BELOW_WORDS.1) * (r.width() / 1280.0);
        press(&mut h, p, PointerButton::Secondary);
        pseudo::assert_fits(
            h.output(),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1)),
            &format!("element menu, {language:?}"),
        );
        h.key_press(egui::Key::Escape);
        h.run();
        let p = r.min + vec2(NOTHING.0, NOTHING.1) * (r.width() / 1280.0);
        press(&mut h, p, PointerButton::Secondary);
        pseudo::assert_fits(
            h.output(),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1)),
            &format!("slide menu, {language:?}"),
        );
        h.key_press(egui::Key::Escape);
        h.run();
        h.state_mut().viewer.go_to(1);
        h.run();
        h.event(Event::Paste("slides/gone.tsx:3#gone/title".into()));
        h.run();
        pseudo::assert_fits(
            h.output(),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1)),
            &format!("locator not found bar, {language:?}"),
        );
    });
}
