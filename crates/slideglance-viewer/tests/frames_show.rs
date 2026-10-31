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
//!
//! The show is the canvas's test deck on a 1280 by 720 screen, standing on its second slide.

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

/// The canvas's test deck's show on its second slide, settled.
fn show(name: &str) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let deck = deck_in(&dir, "deck");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, SCREEN);
    settle(&mut h, |s| &s.viewer);
    h.state_mut().viewer.go_to(1);
    h.state_mut().viewer.set_view(View::Show);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.showing(), Some(1));
    h
}

fn run(h: &mut Harness<'static, Framed>, command: Command) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(&ctx, command), "{command:?} ran");
    h.run();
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
    h.snapshot("show_tools_bar");
}

#[test]
fn grid() {
    let mut h = show("frames-show-grid");
    run(&mut h, Command::AllSlides);
    settle(&mut h, |s| &s.viewer);
    h.get_by_label("2");
    h.snapshot("show_grid");
    // The deck hides its third slide; the grid goes to it.
    h.get_by_label("3 · 숨긴 슬라이드").click();
    h.run();
    assert_eq!(viewer(&h).showing(), Some(2));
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
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, SCREEN);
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
        "the wheel steps no slide"
    );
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
    h.snapshot("show_black");
    run(&mut h, Command::BlackScreen);
    run(&mut h, Command::WhiteScreen);
    h.snapshot("show_white");
    assert!(viewer(&h).checked(Command::WhiteScreen));
}

#[test]
fn laser() {
    let mut h = show("frames-show-laser");
    run(&mut h, Command::Laser);
    point(&mut h, pos2(900.0, 500.0));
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
        Some(1),
        "the zoom's press stepped the show"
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
    assert_eq!(viewer(&h).showing(), Some(1), "the stroke stepped the show");
    assert!(
        viewer(&h).enabled(Command::ClearInk),
        "the stroke left no ink"
    );
    h.get_by_role_and_label(Role::Button, "펜").click();
    h.run();
    h.get_by_label("형광펜");
    h.snapshot("show_pen");
}

#[test]
fn more() {
    let mut h = show("frames-show-more");
    point(&mut h, pos2(640.0, 360.0));
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    h.get_by_label("흰 화면");
    h.snapshot("show_more");
    h.get_by_label("검은 화면").click();
    h.run();
    assert!(viewer(&h).checked(Command::BlackScreen));
}

/// The show tools bar, the pen menu, the 「기타 슬라이드 쇼 옵션」 menu and the grid fit in the
/// pseudo language, Korean and English.
#[test]
fn every_show_frame_fits_in_every_language() {
    let screen = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(SCREEN.0, SCREEN.1));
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
        h.get_by_role_and_label(Role::Button, &label(Command::Pen))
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
