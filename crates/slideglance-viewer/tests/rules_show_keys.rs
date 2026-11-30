//! The slide show's rules about the hidden slide a typed number reaches, the blank screens, the
//! show tools bar's rest and the end screen (viewer.md 「보기」 슬라이드 쇼), each driven through
//! the window. The show is the frames' presentation: five slides, the fourth hidden.

mod support;

use egui::accesskit::Role;
use egui::{Key, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::{View, resources};
use support::Framed;
use support::settle;
use support::show::{key, long_show, point, press, run, show_in, viewer};
use typecore_l10n::{Language, Localizer};

const SCREEN: (f32, f32) = (1296.0, 736.0);

fn name_of(command: Command) -> String {
    Localizer::new(Language::Korean, &resources())
        .text(command.spec().label)
        .as_str()
        .to_owned()
}

fn shown(name: &str, at: usize) -> Harness<'static, Framed> {
    show_in(name, SCREEN, 0.25, at)
}

/// A number then Return goes to the slide of that number even when it is hidden (the fourth),
/// and 0 goes to the first and a number past the deck to the last.
#[test]
fn a_typed_number_reaches_the_hidden_slide() {
    let mut h = shown("rules-keys-hidden", 0);
    key(&mut h, Key::Num4);
    key(&mut h, Key::Enter);
    assert_eq!(viewer(&h).showing(), Some(3), "the hidden fourth slide");
    key(&mut h, Key::Num9);
    key(&mut h, Key::Enter);
    assert_eq!(
        viewer(&h).showing(),
        Some(4),
        "past the deck: the last slide"
    );
    key(&mut h, Key::Num0);
    key(&mut h, Key::Enter);
    assert_eq!(viewer(&h).showing(), Some(0), "0: the first slide");
}

/// Every key and every press over a black or white screen takes the cover away and goes no
/// further: the show stays on its slide.
#[test]
fn any_key_or_press_over_a_blank_screen_only_uncovers_the_slide() {
    for command in [
        Command::Product(ViewerCommand::BlackScreen),
        Command::Product(ViewerCommand::WhiteScreen),
    ] {
        let mut h = shown("rules-keys-blank", 1);
        for pressed in [
            Some(Key::B),
            Some(Key::W),
            Some(Key::ArrowRight),
            Some(Key::ArrowLeft),
            Some(Key::Space),
            Some(Key::Escape),
            None,
        ] {
            run(&mut h, command);
            let what = format!("{command:?} then {pressed:?}");
            assert!(viewer(&h).checked(command), "{what}: the cover is on");
            match pressed {
                Some(k) => key(&mut h, k),
                None => {
                    let at = pos2(640.0, 360.0);
                    press(&mut h, at, true);
                    press(&mut h, at, false);
                    h.run();
                }
            }
            assert_eq!(viewer(&h).view(), View::Show, "{what}: the show went on");
            assert_eq!(viewer(&h).showing(), Some(1), "{what}: the slide stayed");
            let covered = [
                Command::Product(ViewerCommand::BlackScreen),
                Command::Product(ViewerCommand::WhiteScreen),
            ]
            .into_iter()
            .any(|c| viewer(&h).checked(c));
            assert!(!covered, "{what}: the cover went");
        }
    }
}

/// Neither bar shows over a black or a white screen, however the pointer moves, and both show
/// again once the slide is back.
#[test]
fn no_show_bar_shows_over_a_blank_screen() {
    let pen = name_of(Command::Product(ViewerCommand::Laser));
    let highlighter = name_of(Command::Product(ViewerCommand::Highlighter));
    for command in [
        Command::Product(ViewerCommand::BlackScreen),
        Command::Product(ViewerCommand::WhiteScreen),
    ] {
        let mut h = shown("rules-keys-blank-bars", 0);
        run(&mut h, command);
        point(&mut h, pos2(300.0, 300.0));
        point(&mut h, pos2(310.0, 305.0));
        assert!(
            h.query_by_label(&pen).is_none(),
            "{command:?}: the show tools bar"
        );
        assert!(
            h.query_by_label(&highlighter).is_none(),
            "{command:?}: the ink bar"
        );
        run(&mut h, command);
        point(&mut h, pos2(300.0, 300.0));
        point(&mut h, pos2(310.0, 305.0));
        assert!(
            h.query_by_label(&pen).is_some(),
            "{command:?}: the show tools bar is back"
        );
        assert!(
            h.query_by_label(&highlighter).is_some(),
            "{command:?}: the ink bar is back"
        );
    }
}

/// The menu of 「기타 슬라이드 쇼 옵션」 keeps the bar from hiding while it is open, however long
/// the pointer rests.
#[test]
fn the_more_options_menu_keeps_the_bar_past_its_rest() {
    let mut h = shown("rules-keys-more-menu", 0);
    point(&mut h, pos2(640.0, 360.0));
    h.query_all_by_label(&name_of(Command::Product(ViewerCommand::MoreOptions)))
        .last()
        .expect("the show tools bar's 「기타 슬라이드 쇼 옵션」")
        .click();
    h.run();
    let black = name_of(Command::Product(ViewerCommand::BlackScreen));
    let row = h.get_by_label(&black).rect().center();
    point(&mut h, row);
    for _ in 0..40 {
        h.step();
    }
    assert!(h.query_by_label(&black).is_some(), "the open menu stays");
    assert!(
        h.query_by_label(&name_of(Command::Product(ViewerCommand::Laser)))
            .is_some(),
        "the bar hid under its open menu"
    );
}

/// After the last slide comes the end screen: back shows the last slide again, next ends the
/// show and so does a press, on the default view.
#[test]
fn the_end_screen_goes_back_to_the_last_slide_and_forward_out_of_the_show() {
    let mut h = shown("rules-keys-end-back", 4);
    key(&mut h, Key::ArrowRight);
    assert_eq!(viewer(&h).showing(), None, "the end screen");
    assert_eq!(viewer(&h).view(), View::Show);
    key(&mut h, Key::ArrowLeft);
    assert_eq!(viewer(&h).showing(), Some(4), "back: the last slide again");

    for (name, by_key) in [
        ("rules-keys-end-next", true),
        ("rules-keys-end-press", false),
    ] {
        let mut h = shown(name, 4);
        key(&mut h, Key::ArrowRight);
        assert_eq!(viewer(&h).showing(), None, "the end screen");
        if by_key {
            key(&mut h, Key::ArrowRight);
        } else {
            let at = pos2(640.0, 360.0);
            press(&mut h, at, true);
            press(&mut h, at, false);
            h.run();
        }
        assert_eq!(viewer(&h).view(), View::Normal, "{name}: the show ended");
    }
}

/// The slide the grid's selection stands on, found by pressing Return, which goes to it and
/// closes the grid; the grid is opened again on that slide.
fn chosen(h: &mut Harness<'static, Framed>) -> usize {
    key(h, Key::Enter);
    settle(h, |s| &s.viewer);
    assert!(
        !viewer(h).checked(Command::Product(ViewerCommand::AllSlides)),
        "Return closed the grid"
    );
    let at = viewer(h).showing().expect("Return went to a slide");
    run(h, Command::Product(ViewerCommand::AllSlides));
    settle(h, |s| &s.viewer);
    at
}

/// In the all-slides grid (four a row) the arrows move the selection a cell or a row, Page Down
/// and Page Up as many rows as fit the screen with the column kept, Home and End to the first
/// and last slide, and Return goes to the selected slide.
#[test]
fn the_grid_keys_move_the_selection_and_return_goes_to_it() {
    let mut h = long_show("rules-keys-grid", 0);
    run(&mut h, Command::Product(ViewerCommand::AllSlides));
    settle(&mut h, |s| &s.viewer);
    assert_eq!(chosen(&mut h), 0, "the selection starts on the slide shown");
    key(&mut h, Key::ArrowRight);
    assert_eq!(chosen(&mut h), 1, "right: one cell");
    key(&mut h, Key::ArrowDown);
    assert_eq!(chosen(&mut h), 5, "down: one row");
    key(&mut h, Key::ArrowLeft);
    assert_eq!(chosen(&mut h), 4, "left: one cell");
    key(&mut h, Key::ArrowUp);
    assert_eq!(chosen(&mut h), 0, "up: one row");

    // The rows that fit the screen, counted in the column of the second slide.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let second = h.get_by_label("2").rect().center().x;
    let rows = h
        .query_all_by_role(Role::Button)
        .filter(|n| {
            n.accesskit_node().label().is_some_and(|l| {
                l.split(' ')
                    .next()
                    .is_some_and(|w| w.parse::<usize>().is_ok())
            }) && (n.rect().center().x - second).abs() < 1.0
                && screen.contains_rect(n.rect())
        })
        .count();
    assert!((2..6).contains(&rows), "{rows} rows fit the screen");
    key(&mut h, Key::ArrowRight);
    key(&mut h, Key::PageDown);
    assert_eq!(
        chosen(&mut h),
        1 + 4 * rows,
        "Page Down: the rows of a screen, the column kept"
    );
    key(&mut h, Key::PageUp);
    assert_eq!(chosen(&mut h), 1, "Page Up: back the same rows");
    key(&mut h, Key::End);
    assert_eq!(chosen(&mut h), 23, "End: the last slide");
    key(&mut h, Key::Home);
    assert_eq!(chosen(&mut h), 0, "Home: the first slide");
}
