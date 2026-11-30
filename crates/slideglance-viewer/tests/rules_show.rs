//! The slide show's rules about typed slide numbers, the show tools bars and the menu of more
//! options (viewer.md 「보기」 슬라이드 쇼), each driven through the window as a person drives
//! it. The show is the frames' presentation: five slides, the fourth hidden.

mod support;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_panels::keys::{VIEWER_SHOW_BAR_CLOSE, VIEWER_SHOW_BAR_FOLD, VIEWER_SHOW_BAR_PIN};
use slideglance_panels::tokens::show::TOOLS_SHOWN;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::resources;
use support::Framed;
use support::show::{key, run, show_in, viewer};
use typecore_l10n::{Language, Localizer};

const SCREEN: (f32, f32) = (1296.0, 736.0);

fn l10n() -> Localizer {
    Localizer::new(Language::Korean, &resources())
}

/// The name of the command `command` on the screen.
fn name_of(command: Command) -> String {
    l10n().text(command.spec().label).as_str().to_owned()
}

/// The show on its slide `at` with its clock at `step` seconds a frame.
fn shown(name: &str, step: f32, at: usize) -> Harness<'static, Framed> {
    show_in(name, SCREEN, step, at)
}

/// A digit then a key that is not Return drops the digits and does what the key does; Backspace
/// after a digit does nothing, so the digits stay for Return.
#[test]
fn a_key_after_digits_drops_them_and_backspace_leaves_them() {
    let mut h = shown("rules-show-digits-key", 0.25, 0);
    key(&mut h, Key::Num4);
    key(&mut h, Key::ArrowRight);
    assert_eq!(
        viewer(&h).showing(),
        Some(1),
        "the arrow stepped the show, the digit was dropped"
    );
    key(&mut h, Key::Enter);
    assert_ne!(
        viewer(&h).showing(),
        Some(3),
        "Return found no digits to go to"
    );

    let mut h = shown("rules-show-digits-backspace", 0.25, 2);
    key(&mut h, Key::Num2);
    key(&mut h, Key::Backspace);
    assert_eq!(
        viewer(&h).showing(),
        Some(2),
        "Backspace after a digit does not step back"
    );
    key(&mut h, Key::Enter);
    assert_eq!(
        viewer(&h).showing(),
        Some(1),
        "the digit stayed through Backspace"
    );
}

/// A typed number waits as long as it takes: minutes between the digit and Return change
/// nothing.
#[test]
fn typed_digits_are_never_dropped_by_the_time_that_passes() {
    let mut h = shown("rules-show-digits-time", 30.0, 0);
    key(&mut h, Key::Num3);
    for _ in 0..40 {
        h.step();
    }
    key(&mut h, Key::Enter);
    assert_eq!(
        viewer(&h).showing(),
        Some(2),
        "the number typed twenty minutes earlier went to its slide"
    );
}

/// Over a black screen and over a white one the digits and Return still go to their slide.
#[test]
fn digits_and_return_go_to_their_slide_over_a_blank_screen() {
    for (name, command) in [
        (
            "rules-show-digits-black",
            Command::Product(ViewerCommand::BlackScreen),
        ),
        (
            "rules-show-digits-white",
            Command::Product(ViewerCommand::WhiteScreen),
        ),
    ] {
        let mut h = shown(name, 0.25, 0);
        run(&mut h, command);
        assert!(viewer(&h).checked(command), "{command:?} covers the slide");
        key(&mut h, Key::Num3);
        key(&mut h, Key::Enter);
        assert_eq!(
            viewer(&h).showing(),
            Some(2),
            "{command:?}: the number went to its slide"
        );
    }
}

/// The show tools bar and the ink bar appear and disappear in one frame: no frame between the
/// two states is drawn.
#[test]
fn the_bars_change_in_one_frame_without_fading() {
    // Every step of the clock is 0.02 seconds, so a fade would stand over many frames.
    let mut h = shown("rules-show-no-fade", 0.02, 0);
    let steps = (TOOLS_SHOWN / 0.02) as usize;
    // The pointer rests until the bars are gone.
    for _ in 0..steps + 30 {
        h.step();
    }
    let laser = name_of(Command::Product(ViewerCommand::Laser));
    assert!(h.query_by_label(&laser).is_none(), "the bars rested away");
    let mut frames = Vec::new();
    fn picture(h: &mut Harness<'static, Framed>, frames: &mut Vec<image::RgbaImage>) {
        frames.push(h.render().expect("the frame renders"));
    }
    // The pointer moves: the bars show in one frame.
    h.event(egui::Event::PointerMoved(pos2(300.0, 300.0)));
    h.step();
    h.event(egui::Event::PointerMoved(pos2(302.0, 300.0)));
    for _ in 0..20 {
        h.step();
        picture(&mut h, &mut frames);
    }
    assert!(h.query_by_label(&laser).is_some(), "the bars showed");
    let changes = |frames: &[image::RgbaImage]| frames.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(
        changes(&frames),
        0,
        "the bars were whole in the first frame they were drawn in"
    );
    // They rest away: from just before the idle time to just after it, one change.
    frames.clear();
    for _ in 0..steps - 40 {
        h.step();
    }
    for _ in 0..60 {
        h.step();
        picture(&mut h, &mut frames);
    }
    assert!(h.query_by_label(&laser).is_none(), "the bars hid");
    assert_eq!(
        changes(&frames),
        1,
        "the bars went in one frame, with no frame between"
    );
}

/// The bar named by `command`'s button shows on the screen.
fn shows(h: &Harness<'static, Framed>, command: Command) -> bool {
    h.query_by_label(&name_of(command)).is_some()
}

/// Moves the pointer so the bars that hide show, and rests it for longer than they stay.
fn stir_and_rest(h: &mut Harness<'static, Framed>) {
    for at in [pos2(300.0, 300.0), pos2(302.0, 302.0)] {
        h.event(Event::PointerMoved(at));
        h.run();
    }
    assert!(
        shows(h, Command::Product(ViewerCommand::Laser)),
        "the show tools bar shows"
    );
    assert!(
        shows(h, Command::Product(ViewerCommand::Highlighter)),
        "the ink bar shows"
    );
    for _ in 0..20 {
        h.step();
    }
}

/// A bar pinned with 「고정」 stays when the pointer rests; one that is not pinned goes with the
/// show tools bar.
#[test]
fn a_pinned_bar_stays_when_the_pointer_rests_and_the_other_goes() {
    let mut h = shown("rules-show-pin", 0.25, 0);
    stir_and_rest(&mut h);
    assert!(
        !shows(&h, Command::Product(ViewerCommand::Laser)),
        "the show tools bar went"
    );
    assert!(
        !shows(&h, Command::Product(ViewerCommand::Highlighter)),
        "the unpinned ink bar went"
    );

    for at in [pos2(300.0, 300.0), pos2(302.0, 302.0)] {
        h.event(Event::PointerMoved(at));
        h.run();
    }
    // The first grip is the ink bar's.
    let grip = h.query_all_by_label("막대 메뉴").next().expect("a grip");
    grip.click();
    h.run();
    h.get_by_label(l10n().text(VIEWER_SHOW_BAR_PIN).as_str())
        .click();
    h.run();
    assert!(h.state().viewer.settings().show_bars.ink.pinned);
    for _ in 0..20 {
        h.step();
    }
    assert!(
        !shows(&h, Command::Product(ViewerCommand::Laser)),
        "the show tools bar went again"
    );
    assert!(
        shows(&h, Command::Product(ViewerCommand::Highlighter)),
        "the pinned ink bar stays while the pointer rests"
    );
}

/// A secondary press on the show at `at`.
fn secondary_press(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
}

/// The slide zoom and 「잉크 선택」 use the secondary click themselves, so with the show tools bar
/// closed it opens no menu of more options over them.
#[test]
fn the_slide_zoom_and_the_ink_selection_keep_the_secondary_click() {
    let at = pos2(640.0, 360.0);
    let black = name_of(Command::Product(ViewerCommand::BlackScreen));
    for command in [
        Command::Product(ViewerCommand::SlideZoom),
        Command::Product(ViewerCommand::InkSelect),
    ] {
        let mut h = shown("rules-show-secondary", 0.25, 0);
        run(&mut h, Command::Product(ViewerCommand::ToolsBar));
        assert!(!viewer(&h).checked(Command::Product(ViewerCommand::ToolsBar)));
        run(&mut h, command);
        assert!(viewer(&h).checked(command), "{command:?} is on");
        secondary_press(&mut h, at);
        assert!(
            h.query_by_label(&black).is_none(),
            "{command:?} took the secondary click: no menu opened"
        );
    }
    // With a pen the click opens the menu, so the refusal above is the two tools'.
    let mut h = shown("rules-show-secondary-pen", 0.25, 0);
    run(&mut h, Command::Product(ViewerCommand::ToolsBar));
    run(&mut h, Command::Product(ViewerCommand::Pen));
    secondary_press(&mut h, at);
    h.get_by_label(&black);
}

/// With touch input the show tools bar folds and cannot be closed, the ink bar closes.
#[test]
fn a_touch_screen_folds_the_show_tools_bar_and_never_closes_it() {
    let close = l10n().text(VIEWER_SHOW_BAR_CLOSE).as_str().to_owned();
    let fold = l10n().text(VIEWER_SHOW_BAR_FOLD).as_str().to_owned();
    let closing = |touch: bool| {
        let mut h = shown("rules-show-touch-close", 0.25, 0);
        h.state_mut().viewer.set_touch_input(touch);
        for at in [pos2(300.0, 300.0), pos2(302.0, 302.0)] {
            h.event(Event::PointerMoved(at));
            h.run();
        }
        let grips = h.query_all_by_label("막대 메뉴").count();
        assert_eq!(grips, 2, "both bars show with their grips");
        let mut closable = Vec::new();
        for i in 0..grips {
            let grip = h.query_all_by_label("막대 메뉴").nth(i).unwrap();
            match touch {
                // A touch screen opens the bar menu by a long press (viewer.md 「보기」).
                true => {
                    let at = grip.rect().center();
                    support::touch::long_press(&mut h, at);
                }
                false => {
                    grip.click();
                    h.run();
                }
            }
            h.get_by_label(&fold);
            closable.push(h.query_by_label(&close).is_some());
            h.key_press(Key::Escape);
            h.run();
        }
        closable
    };
    let pointer = closing(false);
    assert_eq!(pointer, [true, true], "with a pointer both bars close");
    let touch = closing(true);
    assert_eq!(
        touch.iter().filter(|c| **c).count(),
        1,
        "with touch input one bar, the show tools bar, cannot be closed: {touch:?}"
    );
}
