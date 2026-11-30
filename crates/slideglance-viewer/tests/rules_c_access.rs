//! Rules of what a screen reader and the keyboard get (viewer.md 「접근성」): a tool button
//! reports its pressed state, colour and width are picked by keyboard, the slide shown is read
//! in the show and the presenter view and only while the setting is on, a read walks the slide
//! shown alone, and Space and Return press what holds the focus.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use egui::accesskit::{Role, Toggled};
use egui::{Key, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_viewer::View;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::resources;
use slideglance_viewer::settings::EraserSize;
use slideglance_viewer::settings::InkColour;
use slideglance_viewer::settings::PenWidth;
use support::show::{key, point, run, show_in, viewer};
use support::{Framed, framed, scratch, viewer_in};
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::opening::OpeningCore;
use typecore_app::settings::Section;
use typecore_commands::CoreCommand;
use typecore_l10n::{Language, Localizer};

const SCREEN: (f32, f32) = (1296.0, 736.0);

fn name_of(command: Command) -> String {
    Localizer::new(Language::Korean, &resources())
        .text(command.spec().label)
        .as_str()
        .to_owned()
}

/// The show on its third slide with the bars showing.
fn bars(name: &str) -> Harness<'static, Framed> {
    let mut h = show_in(name, SCREEN, 0.25, 2);
    point(&mut h, pos2(640.0, 360.0));
    h
}

/// The pressed state every button named `name` reports: `None` for a plain button, `Some` for a
/// toggle button.
fn states(h: &Harness<'static, Framed>, name: &str) -> Vec<Option<bool>> {
    h.query_all_by_role(Role::Button)
        .filter(|n| n.accesskit_node().label().as_deref() == Some(name))
        .map(|n| n.accesskit_node().toggled().map(|t| t == Toggled::True))
        .collect()
}

/// A tool button of the show's ink bar is a toggle button: it reports its pressed state both
/// ways, pressed exactly while its tool is on.
#[test]
fn a_tool_button_reports_pressed_only_while_its_tool_is_on() {
    let (pen, highlighter) = (
        name_of(Command::Product(ViewerCommand::Pen)),
        name_of(Command::Product(ViewerCommand::Highlighter)),
    );
    let mut h = bars("rules-c-access-pressed");
    let off = states(&h, &pen);
    assert!(!off.is_empty(), "the pen's button is on the bar");
    assert!(
        off.iter().all(|s| *s == Some(false)),
        "off: a toggle button not pressed: {off:?}"
    );
    run(&mut h, Command::Product(ViewerCommand::Pen));
    point(&mut h, pos2(640.0, 360.0));
    assert!(viewer(&h).checked(Command::Product(ViewerCommand::Pen)));
    assert!(
        states(&h, &pen).contains(&Some(true)),
        "on: pressed {:?}",
        states(&h, &pen)
    );
    assert!(
        states(&h, &highlighter).iter().all(|s| *s == Some(false)),
        "another tool's button stays unpressed"
    );
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    point(&mut h, pos2(640.0, 360.0));
    assert!(
        states(&h, &pen).iter().all(|s| *s == Some(false)),
        "off again, not pressed again"
    );
}

/// A button that only runs (the step on, the history) is a plain button: it reports no pressed
/// state, so a screen reader does not announce it as a switch.
#[test]
fn a_button_that_only_runs_reports_no_pressed_state() {
    let h = bars("rules-c-access-plain");
    let next = name_of(Command::Product(ViewerCommand::Next));
    let found = states(&h, &next);
    assert!(!found.is_empty(), "the bar has a button named {next}");
    assert!(
        found.iter().all(Option::is_none),
        "a plain button reports no pressed state: {found:?}"
    );
}

/// Presses `name` (a button or a choice) by the keyboard: it takes the focus, then `key`.
fn press_by_keyboard(h: &mut Harness<'static, Framed>, name: &str, with: Key) {
    h.get_by_label(name).focus();
    h.run();
    assert!(
        h.get_by_label(name).accesskit_node().is_focused(),
        "{name} took the focus"
    );
    key(h, with);
}

/// The colour, the width and the eraser's size are picked with the keyboard alone: a control of
/// the ink bar takes the focus, Return opens the picker of 「색과 굵기」, and a choice takes the
/// focus and Space or Return picks it.
#[test]
fn the_colour_and_width_are_picked_by_keyboard() {
    let (mut h, _, _) = support::draw::drawing("rules-c-access-picker-keys");
    press_by_keyboard(&mut h, "색과 굵기", Key::Enter);
    let open = h
        .query_all_by_role(Role::RadioButton)
        .any(|r| r.accesskit_node().label().as_deref() == Some("파랑"));
    assert!(open, "Return opens the picker");
    press_by_keyboard(&mut h, "파랑", Key::Space);
    assert_eq!(
        viewer(&h).settings().pen_colour,
        InkColour::Blue,
        "Space picks the colour"
    );
    press_by_keyboard(&mut h, "색과 굵기", Key::Enter);
    press_by_keyboard(&mut h, "굵게", Key::Enter);
    assert_eq!(
        viewer(&h).settings().pen_width,
        PenWidth::Thick,
        "Return picks the width"
    );
    press_by_keyboard(&mut h, "색과 굵기", Key::Enter);
    press_by_keyboard(&mut h, "크게", Key::Space);
    assert_eq!(
        viewer(&h).settings().eraser_size,
        EraserSize::Large,
        "Space picks the eraser's size"
    );
}

/// What a screen reader reads as the node's name: its label, or the value of a label.
fn spoken(node: &egui_kittest::kittest::AccessKitNode<'_>) -> String {
    node.label()
        .or_else(|| node.value())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// The words read under the slide's node named `label`, in the tree's order.
fn read_under(h: &Harness<'static, Framed>, label: &str) -> Vec<String> {
    let Some(slide) = h.query_all_by_role_and_label(Role::Image, label).next() else {
        return Vec::new();
    };
    slide
        .children_recursive()
        .map(|n| n.accesskit_node())
        .filter(|n| n.role() == Role::Label)
        .map(|n| spoken(&n))
        .collect()
}

/// The show reads the slide it shows and the presenter view reads its main slide only (the next
/// slide's preview is not read); with the setting off the slide is named and not read.
#[test]
fn the_slide_shown_is_read_in_the_show_and_the_presenter_view_while_the_setting_is_on() {
    let mut h = show_in("rules-c-access-show", SCREEN, 0.25, 2);
    let words = read_under(&h, "슬라이드 3");
    assert!(
        words.iter().any(|w| w == "분기 핵심 지표"),
        "the show reads the slide's title: {words:?}"
    );

    h.state_mut().viewer.set_view(View::Presenter);
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(
        h.query_all_by_role_and_label(Role::Image, "슬라이드 3")
            .count(),
        1,
        "the presenter view names one slide, the main one"
    );
    let words = read_under(&h, "슬라이드 3");
    assert!(
        words.iter().any(|w| w == "분기 핵심 지표"),
        "the presenter view reads the main slide: {words:?}"
    );
    assert!(
        h.query_all_by_role_and_label(Role::Image, "슬라이드 4")
            .next()
            .is_none(),
        "the next slide's preview is not named"
    );
    assert!(
        !h.query_all_by_role(Role::Label)
            .any(|n| spoken(&n.accesskit_node()) == "지역별 매출"),
        "and not read"
    );

    h.state_mut().viewer.change_settings(|s| s.announce = false);
    h.run();
    assert!(
        read_under(&h, "슬라이드 3").is_empty(),
        "setting off: the presenter view's slide is not read"
    );
    h.state_mut().viewer.set_view(View::Show);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        h.query_all_by_role_and_label(Role::Image, "슬라이드 3")
            .next()
            .is_some()
            && read_under(&h, "슬라이드 3").is_empty(),
        "setting off: the show names its slide and reads none of it"
    );
}

/// A show of the canvas test deck, its first slide shown.
fn show_of_deck(name: &str) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let deck = support::deck_in(&dir, "deck");
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    let mut h = framed(v, Language::Korean, SCREEN);
    support::settle(&mut h, |s| &s.viewer);
    h.state_mut().viewer.set_view(View::Show);
    support::settle(&mut h, |s| &s.viewer);
    h
}

/// A read walks the slide shown alone: the reading nodes are that slide's own elements whatever
/// the deck holds (a deck of 24 slides reads its first slide with the nodes of a deck of 3), and
/// the words of the slide edited are read again while another slide's edit changes no node.
#[test]
fn a_read_walks_the_slide_shown_alone_whatever_the_deck_holds() {
    let small = show_of_deck("rules-c-access-walk-small");
    let words = read_under(&small, "슬라이드 1");
    assert_eq!(words.len(), 3, "the slide's three elements: {words:?}");
    assert_eq!(words[0], "Quarterly report");

    let long = support::show::long_show("rules-c-access-walk-long", 0);
    assert!(long.state().viewer.presentation().unwrap().slides.len() >= 24);
    assert_eq!(
        read_under(&long, "슬라이드 1"),
        words,
        "a bigger deck adds nothing to one slide's read"
    );
}

/// Space and Return press what holds the focus: Return presses a toolbar button and Space a
/// check box.
#[test]
fn space_and_return_press_the_widget_that_holds_the_focus() {
    let dir = scratch("rules-c-access-press");
    let mut h = framed(viewer_in(&dir), Language::Korean, (1280.0, 800.0));
    let settings = name_of(Command::Core(CoreCommand::Options));
    h.get_by_label(&settings).focus();
    h.run();
    key(&mut h, Key::Enter);
    assert!(
        h.state().viewer.page().is_some(),
        "Return pressed the settings button"
    );
    h.state_mut()
        .viewer
        .open_page(Page::Settings(Section::Accessibility));
    h.run();
    let boxes = |h: &Harness<'static, Framed>| -> Vec<bool> {
        h.query_all_by_role(Role::CheckBox)
            .map(|n| n.accesskit_node().toggled() == Some(Toggled::True))
            .collect()
    };
    let before = boxes(&h);
    assert!(!before.is_empty(), "the page has check boxes");
    let first = h
        .query_all_by_role(Role::CheckBox)
        .next()
        .expect("a check box");
    first.focus();
    h.run();
    key(&mut h, Key::Space);
    let after = boxes(&h);
    assert_ne!(before[0], after[0], "Space turned the box");
    key(&mut h, Key::Enter);
    assert_eq!(before[0], boxes(&h)[0], "Return turned it back");
}
