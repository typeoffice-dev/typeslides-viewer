//! The show's tools (viewer.md 「보기」 펜과 쇼 도구): the pen button's menu against the pen
//! shortcut, a press and the keys with a tool on, Escape's order, the ruler's life, what a show
//! keeps for the next, and the views that have no drawing tools. The show is the frames'
//! presentation on its third slide.

mod support;

use egui::{Key, Modifiers, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::settings::InkColour;
use slideglance_viewer::{View, resources};
use support::Framed;
use support::show::{key, point, press, run, show_in, viewer};
use typecore_l10n::{Language, Localizer};

const SCREEN: (f32, f32) = (1296.0, 736.0);

fn name_of(command: Command) -> String {
    Localizer::new(Language::Korean, &resources())
        .text(command.spec().label)
        .as_str()
        .to_owned()
}

fn shown(name: &str) -> Harness<'static, Framed> {
    show_in(name, SCREEN, 0.25, 2)
}

/// Presses and releases the slide at its middle.
fn click_slide(h: &mut Harness<'static, Framed>) {
    let at = pos2(640.0, 360.0);
    press(h, at, true);
    press(h, at, false);
    h.run();
}

/// The show tools bar's 「펜」 opens the pen menu; ⌘P turns the pen on and opens no menu.
#[test]
fn the_pen_button_opens_the_pen_menu_and_the_shortcut_does_not() {
    let highlighter = name_of(Command::Product(ViewerCommand::Highlighter));
    let mut h = shown("rules-tools-pen-menu");
    point(&mut h, pos2(640.0, 360.0));
    let before = h.query_all_by_label(&highlighter).count();
    h.query_all_by_label(&name_of(Command::Product(ViewerCommand::Pen)))
        .last()
        .expect("the show tools bar's pen")
        .click();
    h.run();
    assert_eq!(
        h.query_all_by_label(&highlighter).count(),
        before + 1,
        "the pen menu lists the highlighter"
    );

    let mut h = shown("rules-tools-pen-shortcut");
    point(&mut h, pos2(640.0, 360.0));
    let before = h.query_all_by_label(&highlighter).count();
    let mac = h.ctx.os() == egui::os::OperatingSystem::Mac;
    let chord = Modifiers {
        mac_cmd: mac,
        ctrl: !mac,
        command: true,
        ..Modifiers::NONE
    };
    h.key_press_modifiers(chord, Key::P);
    h.run();
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Pen)),
        "⌘P turns the pen on"
    );
    assert_eq!(
        h.query_all_by_label(&highlighter).count(),
        before,
        "and opens no menu"
    );
}

/// With a tool on a press on the slide does not step the show, a key does, and Escape turns the
/// tool off before it ends the show.
#[test]
fn with_a_tool_on_a_press_does_not_step_a_key_does_and_escape_ends_the_tool_first() {
    let mut h = shown("rules-tools-tool-on");
    run(&mut h, Command::Product(ViewerCommand::Laser));
    assert!(viewer(&h).checked(Command::Product(ViewerCommand::Laser)));
    click_slide(&mut h);
    assert_eq!(
        viewer(&h).showing(),
        Some(2),
        "the press did not step the show"
    );
    key(&mut h, Key::ArrowRight);
    assert_ne!(viewer(&h).showing(), Some(2), "a key steps it");
    key(&mut h, Key::ArrowLeft);
    assert_eq!(viewer(&h).showing(), Some(2));
    key(&mut h, Key::Escape);
    assert_eq!(
        viewer(&h).view(),
        View::Show,
        "the first Escape leaves the show on"
    );
    assert!(
        !viewer(&h).checked(Command::Product(ViewerCommand::Laser)),
        "and turns the tool off"
    );
    key(&mut h, Key::Escape);
    assert_ne!(viewer(&h).view(), View::Show, "the second ends the show");
}

/// The ruler stands through a change of slide and is taken away when the show ends.
#[test]
fn the_ruler_stays_through_the_slides_and_goes_with_the_show() {
    let mut h = shown("rules-tools-ruler");
    run(&mut h, Command::Product(ViewerCommand::Ruler));
    assert!(viewer(&h).checked(Command::Product(ViewerCommand::Ruler)));
    run(&mut h, Command::Product(ViewerCommand::Next));
    assert_ne!(viewer(&h).showing(), Some(2));
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Ruler)),
        "the ruler stays on the next slide"
    );
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    assert_ne!(viewer(&h).view(), View::Show);
    h.state_mut().viewer.set_view(View::Show);
    h.run_steps(4);
    assert!(
        !viewer(&h).checked(Command::Product(ViewerCommand::Ruler)),
        "the next show starts without it"
    );
}

/// The last colour picked is kept for the next show; the tool that was on is not.
#[test]
fn the_next_show_starts_in_the_last_colour_with_no_tool_on() {
    let mut h = shown("rules-tools-kept");
    point(&mut h, pos2(640.0, 360.0));
    h.get_by_label("색과 굵기").click();
    h.run();
    h.get_by_label("파랑").click();
    h.run();
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Pen)),
        "the pen is on in blue"
    );
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    h.state_mut().viewer.set_view(View::Show);
    h.run_steps(4);
    assert!(
        !viewer(&h).checked(Command::Product(ViewerCommand::Pen)),
        "no tool is on in the next show"
    );
    assert_eq!(viewer(&h).settings().pen_colour, InkColour::Blue);
}

/// The sorter and the reading view have no drawing tools and no ink bar.
#[test]
fn the_sorter_and_the_reading_view_have_no_drawing_tools() {
    for view in [View::Sorter, View::Reading] {
        let mut h = shown("rules-tools-no-draw");
        run(&mut h, Command::Product(ViewerCommand::EndShow));
        h.state_mut().viewer.set_view(view);
        h.run_steps(4);
        let ctx = h.ctx.clone();
        assert!(
            !viewer(&h).enabled(Command::Product(ViewerCommand::Draw)),
            "{view:?}: 「그리기」 is off"
        );
        assert!(
            !h.state_mut()
                .viewer
                .run(&ctx, Command::Product(ViewerCommand::Draw)),
            "{view:?}: it runs nothing"
        );
        h.run_steps(4);
        assert!(
            h.query_all_by_label("막대 메뉴").next().is_none(),
            "{view:?}: no bar"
        );
        assert!(!viewer(&h).checked(Command::Product(ViewerCommand::Pen)));
    }
}
