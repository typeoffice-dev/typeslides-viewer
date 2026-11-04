//! The slide show frames of the mockup's 「뷰어」 group that the show's tools draw, each drawn by
//! the viewer in the state the frame shows and kept as a snapshot under `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 슬라이드 쇼」 | `show_tools_bar` |
//! | 「뷰어 · 슬라이드 쇼 · 모든 슬라이드」 | `show_grid` |
//! | 「뷰어 · 슬라이드 쇼 · 검은 화면」 | `show_black` |
//! | 「뷰어 · 슬라이드 쇼 · 흰 화면」 | `show_white` |
//! | 「뷰어 · 슬라이드 쇼 · 레이저 포인터」 | `show_laser` |
//! | 「뷰어 · 슬라이드 쇼 · 슬라이드 확대」 | `show_zoom` |
//! | 「뷰어 · 슬라이드 쇼 · 펜」 | `show_pen` |
//! | 「뷰어 · 슬라이드 쇼 · 기타 옵션」 | `show_more` |
//! | 「뷰어 · 슬라이드 쇼 끝」 | `show_end` |
//!
//! The show is the frames' presentation on the 2560 by 1440 reference display, standing on its
//! third slide.

#[path = "../../slideglance-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use egui::accesskit::Role;
use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase, pos2,
    vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_l10n::Language;
use slideglance_viewer::commands::Command;
use slideglance_viewer::{View, Viewer};
use support::{Framed, deck_in, framed, scratch, settle, viewer_in};

const SCREEN: (f32, f32) = (1280.0, 720.0);

/// The reference display the frames draw (viewer.md 「치수」), with the margin kittest leaves.
const FRAME_SCREEN: (f32, f32) = (2576.0, 1456.0);

/// The frames' presentation's show on its third slide, settled.
fn show(name: &str) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let deck = support::frame_deck(&dir, "deck");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, FRAME_SCREEN);
    settle(&mut h, |s| &s.viewer);
    h.state_mut().viewer.go_to(2);
    h.state_mut().viewer.set_view(View::Show);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.showing(), Some(2));
    h
}

/// Runs `command` and settles: the pictures the command asks for land over frames a run would
/// count against its limit.
fn run(h: &mut Harness<'static, Framed>, command: Command) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(&ctx, command), "{command:?} ran");
    settle(h, |s| &s.viewer);
}

/// Moves the pointer to `at`, so the show tools bar shows.
fn point(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(pos2(at.x - 3.0, at.y)));
    h.step();
    h.event(Event::PointerMoved(at));
    h.run();
}

fn press(h: &mut Harness<'static, Framed>, at: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

fn viewer<'h>(h: &'h Harness<'static, Framed>) -> &'h Viewer {
    &h.state().viewer
}

#[test]
fn tools_bar() {
    let mut h = show("frames-show-bar");
    point(&mut h, pos2(640.0, 360.0));
    h.get_by_label("레이저 포인터");
    h.get_by_label("모든 슬라이드 보기");
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼",
        &support::board::Options::new(),
    );
    h.snapshot("show_tools_bar");
}

#[test]
fn grid() {
    let mut h = show("frames-show-grid");
    run(&mut h, Command::AllSlides);
    settle(&mut h, |s| &s.viewer);
    h.get_by_label("2");
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 모든 슬라이드",
        &support::board::Options::new(),
    );
    h.snapshot("show_grid");
    // The deck hides its fourth slide; the grid goes to it.
    h.get_by_label("4 · 숨긴 슬라이드").click();
    h.run();
    assert_eq!(viewer(&h).showing(), Some(3));
    assert!(!viewer(&h).checked(Command::AllSlides));
}

/// The canvas's test deck with its three slides copied eight times under their own keys, 24
/// slides: six rows of the grid, more than a 720 point screen holds. Each copy stands where the
/// slide it copies stands, so every third slide is hidden.
fn long_show(name: &str, at: usize) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let deck = deck_in(&dir, "deck");
    let mut imports = String::new();
    let mut slides = String::new();
    for copy in 0..8 {
        for (file, component, slide) in [
            ("words", "Words", "words"),
            ("columns", "Columns", "columns"),
            ("aside", "Aside", "hidden"),
        ] {
            let source = std::fs::read_to_string(deck.join(format!("slides/{file}.tsx"))).unwrap();
            let key = format!("key=\"{slide}\"");
            assert!(source.contains(&key), "{file} keys its slide");
            let renamed = source
                .replace(&key, &format!("key=\"{slide}-{copy}\""))
                .replace(
                    &format!("function {component}("),
                    &format!("function {component}{copy}("),
                );
            std::fs::write(deck.join(format!("slides/{file}{copy}.tsx")), renamed).unwrap();
            imports.push_str(&format!(
                "import {component}{copy} from \"./slides/{file}{copy}\";\n"
            ));
            slides.push_str(&format!("    <{component}{copy} />\n"));
        }
    }
    let entry = deck.join("deck.tsx");
    let source = std::fs::read_to_string(&entry).unwrap();
    let three = "    <Words />\n    <Columns />\n    <Aside />\n";
    assert!(source.contains(three));
    let source = source.replace(three, &slides).replacen(
        "import Words",
        &format!("{imports}import Words"),
        1,
    );
    std::fs::write(&entry, source).unwrap();
    // The harness settles on the start page first: the 24 slides' pictures landing would count
    // against its first run's frames.
    let mut h = framed(viewer_in(&dir), Language::Korean, SCREEN);
    h.state_mut().viewer.open_path(&deck);
    support::opened(&mut h.state_mut().viewer);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(support::slides(&h.state().viewer), 24);
    h.state_mut().viewer.go_to(at);
    h.state_mut().viewer.set_view(View::Show);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.showing(), Some(at));
    h
}

/// The label of the 24th slide, a repeat of the deck's hidden third slide.
const LAST: &str = "24 · 숨긴 슬라이드";

fn key(h: &mut Harness<'static, Framed>, key: Key) {
    h.key_press(key);
    h.run();
}

/// Whether the grid's slide labelled `label` stands wholly on the screen; a slide in a row off
/// the screen is not drawn at all.
fn on_screen(h: &Harness<'static, Framed>, label: &str) -> bool {
    let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(SCREEN.0, SCREEN.1));
    h.query_by_label(label)
        .is_some_and(|node| screen.contains_rect(node.rect()))
}

#[test]
fn grid_scrolls_past_the_screen() {
    let mut h = long_show("frames-show-grid-scroll", 0);
    run(&mut h, Command::AllSlides);
    settle(&mut h, |s| &s.viewer);
    assert!(on_screen(&h, "1"));
    assert!(!on_screen(&h, LAST), "the last row starts below the screen");
    // The wheel scrolls the rows up to the last one.
    h.event(Event::PointerMoved(pos2(640.0, 360.0)));
    for _ in 0..10 {
        h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -400.0),
            modifiers: Modifiers::NONE,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
        });
        h.step();
    }
    settle(&mut h, |s| &s.viewer);
    assert!(
        on_screen(&h, LAST),
        "the wheel brings the last slide on screen"
    );
    assert!(!on_screen(&h, "1"));
    assert!(
        viewer(&h).checked(Command::AllSlides),
        "the wheel closes no grid"
    );
    assert_eq!(viewer(&h).showing(), Some(0), "the wheel steps no slide");
    // A mouse wheel's notches, which turn the show over its slide, turn nothing over the grid.
    for _ in 0..4 {
        h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            modifiers: Modifiers::NONE,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
        });
        for _ in 0..30 {
            h.step();
        }
    }
    settle(&mut h, |s| &s.viewer);
    assert_eq!(viewer(&h).showing(), Some(0), "a notch steps no slide");
    assert!(viewer(&h).checked(Command::AllSlides));
    // Home chooses the first slide and scrolls back to it; the arrows move the choice, End and
    // Page Down bring the last row back, and Return goes to the slide chosen.
    key(&mut h, Key::Home);
    settle(&mut h, |s| &s.viewer);
    assert!(on_screen(&h, "1"));
    key(&mut h, Key::PageDown);
    key(&mut h, Key::PageDown);
    settle(&mut h, |s| &s.viewer);
    key(&mut h, Key::End);
    settle(&mut h, |s| &s.viewer);
    assert!(on_screen(&h, LAST));
    key(&mut h, Key::ArrowLeft);
    key(&mut h, Key::ArrowUp);
    key(&mut h, Key::Enter);
    settle(&mut h, |s| &s.viewer);
    assert!(!viewer(&h).checked(Command::AllSlides));
    assert_eq!(
        viewer(&h).showing(),
        Some(18),
        "slide 19: one left of 24, one row up"
    );
}

#[test]
fn grid_opens_on_the_slide_shown() {
    let mut h = long_show("frames-show-grid-reveal", 22);
    run(&mut h, Command::AllSlides);
    settle(&mut h, |s| &s.viewer);
    assert!(on_screen(&h, "23"), "the slide shown is scrolled into view");
}

#[test]
fn grid_draws_only_the_rows_on_screen() {
    let mut h = long_show("frames-show-grid-rows", 0);
    run(&mut h, Command::AllSlides);
    settle(&mut h, |s| &s.viewer);
    let previews = |h: &Harness<'static, Framed>| {
        h.query_all_by_role(Role::Button)
            .filter(|node| {
                node.accesskit_node().label().is_some_and(|l| {
                    l.split(' ')
                        .next()
                        .is_some_and(|n| n.parse::<usize>().is_ok())
                })
            })
            .count()
    };
    // Three rows of four meet the 720 point screen, of the six rows the 24 slides make.
    let drawn = previews(&h);
    assert!((4..24).contains(&drawn), "{drawn} of the 24 slides drawn");
    key(&mut h, Key::End);
    settle(&mut h, |s| &s.viewer);
    assert!(on_screen(&h, LAST));
    assert!(
        h.query_by_label("1").is_none(),
        "the first row left the screen"
    );
    assert!((4..24).contains(&previews(&h)));
}

/// A finger drawn from `from` to `to` over a dozen frames, as a browser on a touch screen
/// reports it: once the finger lifts the pointer is gone, as egui's web runner reports.
fn finger_drag(h: &mut Harness<'static, Framed>, from: Pos2, to: Pos2) {
    support::touch::finger(h, from, TouchPhase::Start);
    h.step();
    for i in 1..=12 {
        let at = from + (to - from) * (i as f32 / 12.0);
        support::touch::finger(h, at, TouchPhase::Move);
        h.step();
    }
    support::touch::finger(h, to, TouchPhase::End);
    h.event(Event::PointerGone);
    // The rows coast on after the finger lifts.
    for _ in 0..120 {
        h.step();
    }
}

#[test]
fn grid_owns_finger_drags() {
    let mut h = long_show("frames-show-grid-finger", 22);
    run(&mut h, Command::AllSlides);
    settle(&mut h, |s| &s.viewer);
    assert!(on_screen(&h, "23"));
    // Up and down scroll the rows; left and right, which step the show over its slide, and a
    // slant step nothing over the grid either, nor end the show.
    for (from, to) in [
        (pos2(640.0, 200.0), pos2(640.0, 650.0)),
        (pos2(640.0, 650.0), pos2(640.0, 150.0)),
        (pos2(1000.0, 400.0), pos2(200.0, 380.0)),
        (pos2(200.0, 400.0), pos2(1000.0, 420.0)),
        (pos2(1000.0, 600.0), pos2(300.0, 200.0)),
    ] {
        finger_drag(&mut h, from, to);
        settle(&mut h, |s| &s.viewer);
        assert_eq!(
            viewer(&h).view(),
            View::Show,
            "a drag {from:?} to {to:?} ended the show"
        );
        assert!(
            viewer(&h).checked(Command::AllSlides),
            "a drag {from:?} to {to:?} closed the grid"
        );
        assert_eq!(
            viewer(&h).showing(),
            Some(22),
            "a drag {from:?} to {to:?} stepped the show"
        );
    }
    // The drag down from the last rows brought the first row back.
    finger_drag(&mut h, pos2(640.0, 100.0), pos2(640.0, 700.0));
    finger_drag(&mut h, pos2(640.0, 100.0), pos2(640.0, 700.0));
    settle(&mut h, |s| &s.viewer);
    assert!(
        on_screen(&h, "1"),
        "a finger drawn down scrolls the grid back up"
    );
    // A tap still goes to the slide tapped.
    let one = h.get_by_label("1").rect().center();
    support::touch::tap(&mut h, one);
    settle(&mut h, |s| &s.viewer);
    assert!(!viewer(&h).checked(Command::AllSlides));
    assert_eq!(viewer(&h).showing(), Some(0));
}

#[test]
fn grid_scroll_bar_drags() {
    let mut h = long_show("frames-show-grid-bar", 0);
    run(&mut h, Command::AllSlides);
    settle(&mut h, |s| &s.viewer);
    assert!(!on_screen(&h, LAST));
    // The bar stands at the screen's right edge, its handle at the top while the grid is.
    let x = SCREEN.0 - 3.0;
    point(&mut h, pos2(x, 20.0));
    press(&mut h, pos2(x, 20.0), true);
    for i in 1..=10 {
        h.event(Event::PointerMoved(pos2(x, 20.0 + 69.0 * i as f32)));
        h.step();
    }
    press(&mut h, pos2(x, 710.0), false);
    settle(&mut h, |s| &s.viewer);
    assert!(
        on_screen(&h, LAST),
        "dragging the bar's handle down brings the last row"
    );
    assert!(!on_screen(&h, "1"));
    assert!(viewer(&h).checked(Command::AllSlides));
    assert_eq!(viewer(&h).showing(), Some(0), "the drag steps no slide");
}

#[test]
fn black_and_white() {
    let mut h = show("frames-show-black");
    run(&mut h, Command::BlackScreen);
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 검은 화면",
        &support::board::Options::new(),
    );
    h.snapshot("show_black");
    run(&mut h, Command::BlackScreen);
    run(&mut h, Command::WhiteScreen);
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 흰 화면",
        &support::board::Options::new(),
    );
    h.snapshot("show_white");
    assert!(viewer(&h).checked(Command::WhiteScreen));
}

#[test]
fn laser() {
    let mut h = show("frames-show-laser");
    run(&mut h, Command::Laser);
    point(&mut h, pos2(900.0, 500.0));
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 레이저 포인터",
        &support::board::Options::new(),
    );
    h.snapshot("show_laser");
}

#[test]
fn zoom() {
    let mut h = show("frames-show-zoom");
    run(&mut h, Command::SlideZoom);
    let at = pos2(400.0, 500.0);
    point(&mut h, at);
    press(&mut h, at, true);
    press(&mut h, at, false);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(
        viewer(&h).showing(),
        Some(2),
        "the zoom's press stepped the show"
    );
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 슬라이드 확대",
        &support::board::Options::new(),
    );
    h.snapshot("show_zoom");
}

#[test]
fn pen() {
    let mut h = show("frames-show-pen");
    run(&mut h, Command::Pen);
    point(&mut h, pos2(300.0, 300.0));
    press(&mut h, pos2(300.0, 300.0), true);
    for x in [340.0, 400.0, 480.0, 560.0] {
        h.event(Event::PointerMoved(pos2(x, 300.0 + (x - 300.0) * 0.05)));
        h.step();
    }
    press(&mut h, pos2(560.0, 313.0), false);
    h.run();
    assert_eq!(viewer(&h).showing(), Some(2), "the stroke stepped the show");
    assert!(
        viewer(&h).enabled(Command::ClearInk),
        "the stroke left no ink"
    );
    // The show tools bar's 「펜」, drawn after the ink tools bar's.
    h.query_all_by_role_and_label(Role::Button, "펜")
        .last()
        .expect("the show tools bar's pen")
        .click();
    h.run();
    // The pen menu's 「형광펜」, beside the ink tools bar's button.
    assert!(
        h.query_all_by_label("형광펜").count() >= 2,
        "the pen menu is open"
    );
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 펜",
        &support::board::Options::new(),
    );
    h.snapshot("show_pen");
}

#[test]
fn more() {
    let mut h = show("frames-show-more");
    point(&mut h, pos2(640.0, 360.0));
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    h.get_by_label("흰 화면");
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 기타 옵션",
        &support::board::Options::new(),
    );
    h.snapshot("show_more");
    h.get_by_label("검은 화면").click();
    h.run();
    assert!(viewer(&h).checked(Command::BlackScreen));
}

/// The show tools bar, the pen menu, the 「기타 슬라이드 쇼 옵션」 menu and the grid fit in the
/// pseudo language, Korean and English.
#[test]
fn every_show_frame_fits_in_every_language() {
    let screen =
        egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(FRAME_SCREEN.0, FRAME_SCREEN.1));
    pseudo::every_language(|language| {
        let mut h = show(&format!("frames-show-fits-{language:?}"));
        h.state_mut().viewer.set_language(language);
        h.run();
        point(&mut h, pos2(640.0, 360.0));
        pseudo::assert_fits(h.output(), screen, &format!("show tools, {language:?}"));
        let ctx = h.ctx.clone();
        let label = |c: Command| {
            slideglance_l10n::Localizer::new(language, &slideglance_viewer::resources())
                .text(c.spec().label)
                .as_str()
                .to_owned()
        };
        h.query_all_by_role_and_label(Role::Button, &label(Command::Pen))
            .last()
            .expect("the show tools bar's pen")
            .click();
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("pen menu, {language:?}"));
        h.key_press(egui::Key::Escape);
        h.run();
        point(&mut h, pos2(600.0, 360.0));
        h.get_by_label(&label(Command::MoreOptions)).click();
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("more options, {language:?}"));
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(h.state_mut().viewer.run(&ctx, Command::AllSlides));
        settle(&mut h, |s| &s.viewer);
        pseudo::assert_fits(h.output(), screen, &format!("grid, {language:?}"));
    });
}

#[test]
fn a_menu_keeps_the_tools_bar() {
    let mut h = show("frames-show-menu-rest");
    point(&mut h, pos2(640.0, 360.0));
    // The show tools bar's pen: the ink tools bar has one too, and stands before it.
    h.query_all_by_label("펜")
        .last()
        .expect("the show tools bar's pen")
        .click();
    h.run();
    // The pointer rests on the pen menu's row (the last of the highlighters: the ink tools
    // bar has a button of that name too), off the bar, past the bar's three seconds.
    let row = h
        .query_all_by_label("형광펜")
        .last()
        .expect("the pen menu's highlighter row")
        .rect()
        .center();
    point(&mut h, row);
    for _ in 0..20 {
        h.step();
    }
    assert!(
        h.query_all_by_label("형광펜").next().is_some(),
        "the bar hid and took its open menu with it"
    );
    h.query_all_by_label("형광펜")
        .last()
        .expect("the pen menu's highlighter row")
        .click();
    h.run();
    assert!(viewer(&h).checked(Command::Highlighter));
    // With the menu closed the bar hides after its rest again.
    for _ in 0..20 {
        h.step();
    }
    assert!(
        h.query_all_by_label("펜").next().is_none(),
        "the bar stayed after the menu closed"
    );
}

#[test]
fn end_screen() {
    let mut h = show("frames-show-end");
    // 「다음」 until the show stands past its last slide, at its end screen.
    for _ in 0..12 {
        if viewer(&h).showing().is_none() {
            break;
        }
        run(&mut h, Command::Next);
    }
    assert!(
        h.query_all_by_label("슬라이드 쇼를 마쳤습니다. 클릭하면 끝냅니다.")
            .next()
            .is_some()
    );
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 끝",
        &support::board::Options::new(),
    );
    h.snapshot("show_end");
}
