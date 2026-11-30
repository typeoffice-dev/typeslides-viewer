//! Rules of the show's pen menu and of the presenter view's hiding (viewer.md 「보기」 펜 보조
//! 기능, 발표자 보기), each driven through the window as a person drives it.

mod support;

use egui::{Event, Role, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::resources;
use support::Framed;
use support::show::{point, press, run, show_in, viewer};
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

/// A touch screen has no ⇧: the pen menu's 「직선」 turns the straight line on in its place.
#[test]
fn a_touch_screen_turns_the_straight_line_on_in_the_pen_menu() {
    let mut h = shown("rules-b-touch-straight");
    h.state_mut().viewer.set_touch_input(true);
    point(&mut h, pos2(640.0, 360.0));
    let straight = name_of(Command::Product(ViewerCommand::StraightLine));
    let before = h.query_all_by_label(&straight).count();
    h.query_all_by_label(&name_of(Command::Product(ViewerCommand::Pen)))
        .last()
        .expect("the show tools bar's pen")
        .click();
    h.run();
    assert!(!viewer(&h).checked(Command::Product(ViewerCommand::StraightLine)));
    assert_eq!(
        h.query_all_by_label(&straight).count(),
        before + 1,
        "the pen menu lists 「직선」"
    );
    h.query_all_by_label(&straight)
        .last()
        .expect("the menu's row")
        .click();
    h.run();
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::StraightLine)),
        "the menu's 「직선」 is on without ⇧"
    );
}

/// The question that ends a show with ink on it is a sheet on a touch screen the width of a
/// phone, with the same sentences and buttons; 「예」 keeps the ink in the presentation.
#[test]
fn a_phone_asks_whether_to_keep_the_ink_in_a_sheet_with_the_same_words() {
    let mut h = show_in("rules-b-keep-sheet", (400.0, 860.0), 0.25, 0);
    h.state_mut().viewer.set_touch_input(true);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    let from = pos2(100.0, 420.0);
    point(&mut h, from);
    press(&mut h, from, true);
    for i in 1..=6 {
        h.event(Event::PointerMoved(pos2(
            100.0 + 30.0 * i as f32,
            420.0 + 3.0 * (i % 2) as f32,
        )));
        h.step();
    }
    press(&mut h, pos2(280.0, 420.0), false);
    h.run();
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    let title = h.get_by_role_and_label(Role::Label, "잉크 주석을 유지하시겠습니까?");
    h.get_by_label("「예」는 쇼에서 그린 잉크를 프레젠테이션에 저장하고, 「아니요」는 버립니다.");
    h.get_by_label("아니요");
    let yes = h.get_by_label("예");
    assert!(
        title.rect().min.y > 860.0 / 2.0 && yes.rect().max.y <= 860.0,
        "a sheet along the bottom of the window: {:?} {:?}",
        title.rect(),
        yes.rect()
    );
}
