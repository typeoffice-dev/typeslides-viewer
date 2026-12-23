//! Rules of drawing in the normal view (viewer.md 「기본 보기에서 그리기」): what a drawing tool
//! does to the selection and to the presses, the ruler, the slide area's name and the warnings
//! a write gives, driven through the window as a person drives it.

use crate::support;

use egui::accesskit::Role;
use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::draw::{WINDOW, drawing, run, traces, until};
use support::pointer::{button, drag, line};
use support::show::viewer;
use support::{Framed, deck_in, framed, scratch, settle, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::hosts::HostsCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Args, Language, Localizer};
use typecore_look::widgets::MessageKind;
use typeslides_panels::keys::VIEWER_SLIDES_SHOWN;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::{ViewerCommand, ViewerCommands};
use typeslides_viewer::keys::{
    VIEWER_COMMAND_RULER, VIEWER_DRAW_AREA_HIGHLIGHTER, VIEWER_DRAW_AREA_PEN,
    VIEWER_SIGNATURE_DROPPED,
};
use typeslides_viewer::resources;

fn l10n() -> Localizer {
    Localizer::new(Language::Korean, &resources())
}

/// The name the screen reader gives slide `number` with the tool `key` on and `count` strokes.
fn area_name(key: typecore_l10n::Key, number: usize, count: usize) -> String {
    l10n()
        .text_with(
            key,
            &Args::new()
                .number("number", number as f64)
                .number("count", count as f64),
        )
        .as_str()
        .to_owned()
}

/// The slide's name with no tool on.
fn plain_name(number: usize) -> String {
    l10n()
        .text_with(
            VIEWER_SLIDES_SHOWN,
            &Args::new().number("number", number as f64),
        )
        .as_str()
        .to_owned()
}

/// The slide area of the window, whatever tool is on, by the name it carries for `number`.
fn area(h: &Harness<'static, Framed>, key: typecore_l10n::Key, count: usize) -> Rect {
    h.get_by_label(&area_name(key, 1, count)).rect()
}

/// The slide area's name says the tool on and how many strokes the slide holds, and takes the
/// new count when a stroke is written or taken back.
#[test]
fn the_slide_area_names_the_tool_and_the_strokes_it_holds() {
    let (mut h, _, _) = drawing("rules-draw-name");
    let slide = area(&h, VIEWER_DRAW_AREA_PEN, 0);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    settle(&mut h, |s| &s.viewer);
    area(&h, VIEWER_DRAW_AREA_PEN, 1);
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    area(&h, VIEWER_DRAW_AREA_HIGHLIGHTER, 1);
    assert!(
        h.query_by_label(&plain_name(1)).is_none(),
        "with a tool on the slide is not named as with none"
    );
    run(&mut h, Command::Product(ViewerCommand::Pen));
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    until(&mut h, |v| traces(v).is_empty());
    settle(&mut h, |s| &s.viewer);
    area(&h, VIEWER_DRAW_AREA_PEN, 0);
}

/// The note's box of the canvas's test deck: a point under its words, in slide px.
const BELOW_WORDS: (f32, f32) = (380.0, 395.0);

/// A press on the element of the test deck's first slide, `(x, y)` slide px.
fn press_on_slide(h: &mut Harness<'static, Framed>, slide: Rect, at: (f32, f32)) {
    let p = slide.min + vec2(at.0, at.1) * (slide.width() / 1280.0);
    h.hover_at(p);
    h.run();
    for pressed in [true, false] {
        h.event(button(p, pressed));
        h.run();
    }
}

/// With no tool on the normal view selects elements; turning a tool on drops the selection, and
/// while it is on a press selects nothing.
#[test]
fn a_drawing_tool_drops_the_selection_and_takes_the_press_from_the_element() {
    let dir = scratch("rules-draw-select");
    let deck = deck_in(&dir, "분기 보고");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, (1296.0, 816.0));
    settle(&mut h, |s| &s.viewer);
    let slide = h.get_by_label(&plain_name(1)).rect();
    press_on_slide(&mut h, slide, BELOW_WORDS);
    assert_eq!(
        viewer_selected(&h),
        1,
        "with no tool the press selects the element"
    );

    run(&mut h, Command::Product(ViewerCommand::Draw));
    assert_eq!(
        viewer_selected(&h),
        0,
        "the tool turned on drops the selection"
    );
    let slide = area(&h, VIEWER_DRAW_AREA_PEN, 0);
    press_on_slide(&mut h, slide, BELOW_WORDS);
    assert_eq!(
        viewer_selected(&h),
        0,
        "with the pen on the press selects nothing"
    );

    run(&mut h, Command::Product(ViewerCommand::PenOff));
    let slide = h.get_by_label(&plain_name(1)).rect();
    press_on_slide(&mut h, slide, BELOW_WORDS);
    assert_eq!(
        viewer_selected(&h),
        1,
        "with the tool off the normal view is the plain one again"
    );
}

fn viewer_selected(h: &Harness<'static, Framed>) -> usize {
    viewer(h).canvas().edit.selected.len()
}

/// Gives the session's thread the time it takes to write a stroke, which a stroke that was
/// drawn would be written within.
fn wait(h: &mut Harness<'static, Framed>) {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(1500);
    while std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(20));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
}

/// A stroke starts on the slide: a press beside it that drags onto it draws nothing, where the
/// same drag from the slide's edge draws a stroke.
#[test]
fn a_stroke_starts_on_the_slide_and_a_press_beside_it_draws_nothing() {
    let (mut h, _, slide) = drawing("rules-draw-outside");
    let beside = pos2(slide.center().x, slide.top() - 6.0);
    let mut from_beside = vec![beside];
    from_beside.extend(line(slide, 0.05, 0.6, 0.5));
    drag(&mut h, &from_beside);
    area(&h, VIEWER_DRAW_AREA_PEN, 0);
    wait(&mut h);
    assert!(
        traces(viewer(&h)).is_empty(),
        "a press beside the slide started no stroke"
    );
    area(&h, VIEWER_DRAW_AREA_PEN, 0);
    drag(&mut h, &line(slide, 0.05, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
}

/// The Settings page over the window leaves the tool on and takes no input, and the window
/// takes it again once the page is closed.
#[test]
fn a_page_over_the_window_leaves_the_tool_on_and_takes_no_stroke() {
    let (mut h, _, slide) = drawing("rules-draw-page");
    h.state_mut()
        .viewer
        .open_page(Page::Settings(typecore_app::settings::Section::General));
    h.run();
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Pen)),
        "the tool stays on"
    );
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    wait(&mut h);
    assert!(traces(viewer(&h)).is_empty(), "the page took no stroke");
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(viewer(&h).page(), None);
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Pen)),
        "the tool is on after the page"
    );
    settle(&mut h, |s| &s.viewer);
    area(&h, VIEWER_DRAW_AREA_PEN, 0);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
}

/// The ruler's place and angle (its value, which the screen reader reads), when it is on the
/// slide: its node is named as the ruler and is a slider.
fn ruler(h: &Harness<'static, Framed>) -> Option<(Rect, f64)> {
    let name = l10n().text(VIEWER_COMMAND_RULER).as_str().to_owned();
    h.query_all_by_role_and_label(Role::Slider, &name)
        .next()
        .map(|node| {
            (
                node.rect(),
                node.accesskit_node().numeric_value().unwrap_or(f64::NAN),
            )
        })
}

/// The ruler is the window's: it stands where it stood when the window goes to another slide,
/// and the ink tools bar closed takes it away.
#[test]
fn the_ruler_stays_across_slides_and_goes_with_the_ink_bar() {
    let (mut h, _, _) = drawing("rules-draw-ruler");
    run(&mut h, Command::Product(ViewerCommand::Ruler));
    assert!(viewer(&h).checked(Command::Product(ViewerCommand::Ruler)));
    let before = ruler(&h).expect("the ruler is on the slide").0;
    for slide in [1, 2, 0] {
        h.state_mut().viewer.go_to(slide);
        settle(&mut h, |s| &s.viewer);
        assert_eq!(
            ruler(&h).expect("the ruler follows the window").0,
            before,
            "slide {slide}"
        );
    }
    run(&mut h, Command::Product(ViewerCommand::InkBar));
    assert!(!viewer(&h).checked(Command::Product(ViewerCommand::InkBar)));
    assert!(
        !viewer(&h).checked(Command::Product(ViewerCommand::Ruler)),
        "the ruler went with the bar"
    );
    assert!(ruler(&h).is_none());
}

/// A notch of the wheel with the pointer at `at`.
fn wheel_at(h: &mut Harness<'static, Framed>, at: egui::Pos2, dy: f32) {
    use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};
    h.input_mut().events.push(Event::PointerMoved(at));
    h.step();
    h.input_mut().events.push(Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, dy),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

/// With the pointer over the ruler the wheel turns the ruler and no slide; over the rest of the
/// slide the same notch turns the slide, as with no tool.
#[test]
fn the_wheel_over_the_ruler_turns_the_ruler_and_no_slide() {
    let (mut h, _, slide) = drawing("rules-draw-ruler-wheel");
    run(&mut h, Command::Product(ViewerCommand::Ruler));
    let (body, angle) = ruler(&h).expect("the ruler is on the slide");
    // A point of the slide the ruler is not over.
    let off = pos2(slide.center().x, slide.min.y + 8.0);
    assert!(!body.contains(off));
    assert_eq!(h.state().viewer.slide(), 0);
    // A notch down turns to the next slide.
    wheel_at(&mut h, off, -1.0);
    assert_eq!(
        h.state().viewer.slide(),
        1,
        "elsewhere the notch turns the slide"
    );
    let body = ruler(&h).expect("the ruler stays").0;
    // Five notches turn the ruler five degrees, which the 15 degree magnet does not take back.
    wheel_at(&mut h, body.center(), -5.0);
    assert_eq!(h.state().viewer.slide(), 1, "over the ruler no slide turns");
    let turned = ruler(&h).expect("the ruler stays").1;
    assert_ne!(turned, angle, "the wheel turned the ruler");
}

/// A write whose answer carries a warning says it in a bar and leaves the tool on.
#[test]
fn a_warning_of_a_write_is_told_in_a_bar_and_the_tool_stays_on() {
    let dir = scratch("rules-draw-warning");
    let file = support::signed_pptx_in(&dir, "분기 보고.pptx");
    let mut opened = viewer_in(&dir);
    opened.open_path(&file);
    support::opened(&mut opened);
    let mut h = framed(opened, Language::Korean, WINDOW);
    settle(&mut h, |s| &s.viewer);
    let slide = h.get_by_label(&plain_name(1)).rect();
    run(&mut h, Command::Product(ViewerCommand::Draw));
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| v.bar().is_some());
    let bar = viewer(&h).bar().expect("a bar");
    assert_eq!(
        (bar.kind, bar.message.key),
        (MessageKind::Warning, VIEWER_SIGNATURE_DROPPED)
    );
    assert!(
        viewer(&h).checked(Command::Product(ViewerCommand::Pen)),
        "the tool is still on"
    );
    assert!(viewer(&h).checked(Command::Product(ViewerCommand::Draw)));
}

/// The ink tools bar covers the slide, so a stroke cannot start under it: a drag that starts on
/// one of its buttons and crosses the slide draws nothing.
#[test]
fn a_stroke_cannot_start_under_the_bar() {
    let (mut h, _, slide) = drawing("rules-draw-under-bar");
    let pen = l10n()
        .text(Command::Product(ViewerCommand::Pen).spec().label)
        .as_str()
        .to_owned();
    let button = h.get_by_label(&pen).rect();
    assert!(
        slide.contains(button.center()),
        "the bar stands over the slide: {button:?} {slide:?}"
    );
    let mut points = vec![button.center()];
    points.extend(line(slide, 0.3, 0.7, 0.5));
    drag(&mut h, &points);
    area(&h, VIEWER_DRAW_AREA_PEN, 0);
    wait(&mut h);
    assert!(
        traces(viewer(&h)).is_empty(),
        "a drag that started under the bar drew a stroke"
    );
    // The same stroke from a point of the slide the bar does not cover draws.
    drag(&mut h, &line(slide, 0.3, 0.7, 0.5));
    until(&mut h, |v| traces(v) == [1]);
}

/// How many pixels of the frame inside `r` lean to red: the pen's colour, antialiased.
fn reddish(h: &mut Harness<'static, Framed>, r: Rect) -> usize {
    let image = h.render().expect("the frame renders");
    let mut n = 0;
    for y in (r.top() as u32)..(r.bottom() as u32) {
        for x in (r.left() as u32)..(r.right() as u32) {
            let [red, green, blue, _] = image.get_pixel(x, y).0;
            if i32::from(red) > i32::from(green) + 40 && i32::from(red) > i32::from(blue) + 40 {
                n += 1;
            }
        }
    }
    n
}

/// The slide list's preview draws the ink the build holds: not the stroke on its way to the
/// session, which only the slide area draws, and the preview of the slide takes the stroke
/// when the session's answer comes.
#[test]
fn the_slide_list_draws_built_ink_and_not_the_stroke_on_its_way() {
    let (mut h, _, slide) = drawing("rules-draw-list-ink");
    let tile = h
        .query_all_by_role(Role::ListItem)
        .next()
        .expect("the list's first preview")
        .rect();
    let base = reddish(&mut h, tile);
    drag(&mut h, &line(slide, 0.1, 0.9, 0.5));
    if traces(viewer(&h)).is_empty() {
        assert_eq!(
            reddish(&mut h, tile),
            base,
            "the preview drew the stroke the session had not answered for"
        );
    }
    until(&mut h, |v| traces(v) == [1]);
    settle(&mut h, |s| &s.viewer);
    assert!(
        reddish(&mut h, tile) > base,
        "the preview took the stroke once the session answered"
    );
}
