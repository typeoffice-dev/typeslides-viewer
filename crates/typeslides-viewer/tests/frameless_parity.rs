//! A frameless viewer does what the viewer does in the slide area. The same scripted input goes
//! to a framed viewer and a frameless one on the same presentation, and what each did is
//! compared: the state the viewer holds after each step, and the pixels of the slide area. The
//! show fills the whole window in both, so its frames are compared whole; the normal view stands
//! beside a list and bars in the framed viewer, so the slide drawn at one scale, with its
//! surround, is cut out of each and compared.

use crate::support;
use typecore_look::fit as pseudo;

use egui::{Event, Key, Modifiers, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use image::RgbaImage;
use support::{Framed, deck_in, framed, scratch, viewer_in};
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Args, Language, Localizer};
use typeslides_panels::keys::VIEWER_SLIDES_SHOWN;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::{View, Viewer, resources};

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// A viewer showing the canvas's test deck, frameless or not.
fn opened(name: &str, frameless: bool) -> Viewer {
    let dir = scratch(name);
    let deck = deck_in(&dir, "분기 보고");
    let mut v = viewer_in(&dir);
    v.set_frameless(frameless);
    v.open_path(&deck);
    support::opened(&mut v);
    v
}

fn drawn(name: &str, frameless: bool) -> Harness<'static, Framed> {
    framed(opened(name, frameless), Language::Korean, WINDOW)
}

/// What the viewer holds of the slide area, which both must hold alike.
fn held(v: &Viewer) -> (usize, View, Option<usize>, bool) {
    let state = v.frame_state();
    (v.slide(), v.view(), v.showing(), state.zoom.fit)
}

fn image(h: &mut Harness<'static, Framed>) -> RgbaImage {
    h.render().expect("the harness renders")
}

/// The slide shown in the normal view, as the screen reader finds it.
fn slide_rect(h: &Harness<'static, Framed>) -> Rect {
    let name = Localizer::new(Language::Korean, &resources())
        .text_with(
            VIEWER_SLIDES_SHOWN,
            &Args::new().number("number", (h.state().viewer.slide() + 1) as f64),
        )
        .as_str()
        .to_owned();
    h.get_by_label(&name).rect()
}

/// The pixels of `from` in `image`, cut out around `slide` grown by `around` points.
fn cut(image: &RgbaImage, slide: Rect, around: f32) -> RgbaImage {
    let area = slide.expand(around);
    let (x, y) = (area.min.x.round() as u32, area.min.y.round() as u32);
    let (w, h) = (area.width().round() as u32, area.height().round() as u32);
    image::imageops::crop_imm(image, x, y, w, h).to_image()
}

fn key(h: &mut Harness<'static, Framed>, key: Key) {
    h.key_press(key);
    h.run();
}

fn settle(h: &mut Harness<'static, Framed>) {
    support::settle(h, |s| &s.viewer);
}

fn assert_same(a: &RgbaImage, b: &RgbaImage, what: &str) {
    assert_eq!(a.dimensions(), b.dimensions(), "{what}: the sizes");
    let differ = a.pixels().zip(b.pixels()).filter(|(p, q)| p != q).count();
    assert_eq!(differ, 0, "{what}: {differ} pixels differ");
}

/// Whether every channel of every pixel of `a` is within `levels` of `b`'s.
fn assert_close(a: &RgbaImage, b: &RgbaImage, levels: u8, what: &str) {
    assert_eq!(a.dimensions(), b.dimensions(), "{what}: the sizes");
    let far = a
        .pixels()
        .zip(b.pixels())
        .filter(|(p, q)| p.0.iter().zip(q.0).any(|(x, y)| x.abs_diff(y) > levels))
        .count();
    assert_eq!(
        far, 0,
        "{what}: {far} pixels are more than {levels} levels apart"
    );
}

#[test]
fn the_normal_views_slide_is_drawn_as_the_framed_viewer_draws_it() {
    let (mut framed, mut bare) = (drawn("parity-n-a", false), drawn("parity-n-b", true));
    for h in [&mut framed, &mut bare] {
        h.state_mut().viewer.set_zoom(Some(0.5));
        settle(h);
    }
    assert_eq!(held(&framed.state().viewer), held(&bare.state().viewer));
    let (a, b) = (slide_rect(&framed), slide_rect(&bare));
    // The two slides stand at different places, which leaves its rounding in a size taken from edges.
    assert!(
        (a.size() - b.size()).length() < 0.01,
        "the slide at one scale is one size: {:?} and {:?}",
        a.size(),
        b.size()
    );
    let (framed_image, bare_image) = (image(&mut framed), image(&mut bare));
    // The slide itself is drawn the same, pixel for pixel.
    assert_same(
        &cut(&framed_image, a, 0.0),
        &cut(&bare_image, b, 0.0),
        "the slide",
    );
    // Its shadow stands at a fraction of a pixel where the framed viewer's list leaves one, so
    // the surround may differ by a level of one channel.
    assert_close(
        &cut(&framed_image, a, 24.0),
        &cut(&bare_image, b, 24.0),
        1,
        "the slide with its surround",
    );
}

/// The slide area drawn without the frame holds its texts whole in every language, as the framed
/// viewer's window does.
#[test]
fn the_frameless_slide_area_fits_in_every_language() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1));
    pseudo::every_language(|language| {
        let name = format!("parity-fits-{language:?}");
        let mut h = framed(opened(&name, true), language, WINDOW);
        pseudo::assert_fits(h.output(), screen, &format!("normal, {language:?}"));
        h.state_mut().viewer.set_view(View::Show);
        settle(&mut h);
        pseudo::assert_fits(h.output(), screen, &format!("show, {language:?}"));
    });
}

#[test]
fn the_same_keys_turn_the_slide_alike_in_the_normal_view() {
    let (mut framed, mut bare) = (drawn("parity-k-a", false), drawn("parity-k-b", true));
    for step in [
        Key::ArrowRight,
        Key::ArrowRight,
        Key::ArrowLeft,
        Key::End,
        Key::Home,
    ] {
        key(&mut framed, step);
        key(&mut bare, step);
        assert_eq!(
            held(&framed.state().viewer),
            held(&bare.state().viewer),
            "after {step:?}"
        );
    }
}

#[test]
fn a_show_is_drawn_whole_alike_through_the_same_input() {
    let (mut framed, mut bare) = (drawn("parity-s-a", false), drawn("parity-s-b", true));
    for h in [&mut framed, &mut bare] {
        h.state_mut().viewer.go_to(0);
        h.state_mut().viewer.set_view(View::Show);
        settle(h);
    }
    assert_eq!(held(&framed.state().viewer), held(&bare.state().viewer));
    assert_same(&image(&mut framed), &image(&mut bare), "the first slide");

    let steps = [
        Key::ArrowRight,
        Key::Space,
        Key::ArrowLeft,
        Key::PageDown,
        Key::B,
        Key::B,
        Key::W,
        Key::W,
    ];
    for step in steps {
        key(&mut framed, step);
        key(&mut bare, step);
        settle(&mut framed);
        settle(&mut bare);
        assert_eq!(
            held(&framed.state().viewer),
            held(&bare.state().viewer),
            "after {step:?}"
        );
        assert_same(
            &image(&mut framed),
            &image(&mut bare),
            &format!("after {step:?}"),
        );
    }
}

#[test]
fn a_press_on_the_slide_steps_the_show_alike() {
    let (mut framed, mut bare) = (drawn("parity-p-a", false), drawn("parity-p-b", true));
    for h in [&mut framed, &mut bare] {
        h.state_mut().viewer.set_view(View::Show);
        settle(h);
    }
    let at = pos2(WINDOW.0 / 2.0, WINDOW.1 / 2.0);
    for h in [&mut framed, &mut bare] {
        h.event(Event::PointerMoved(at));
        h.run();
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.run();
        }
        h.event(Event::PointerGone);
        settle(h);
    }
    assert_eq!(held(&framed.state().viewer), held(&bare.state().viewer));
    assert_same(&image(&mut framed), &image(&mut bare), "after the press");
}

/// The start of the first slide's note, its middle down, in slide px (1280 by 720), and a point
/// of the note's box under its words, which selects the element.
const LINE: (f32, f32) = (88.0, 207.0);
const BELOW_WORDS: (f32, f32) = (380.0, 395.0);
/// A point of the slide no element covers.
const NOTHING: (f32, f32) = (1200.0, 700.0);

/// The screen point of the slide px `(x, y)`, the slide as the screen reader finds it.
fn on_slide(h: &Harness<'static, Framed>, (x, y): (f32, f32)) -> egui::Pos2 {
    let rect = slide_rect(h);
    rect.min + egui::vec2(x, y) * (rect.width() / 1280.0)
}

fn press_at(h: &mut Harness<'static, Framed>, at: egui::Pos2) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
}

/// The text the last frame put on the clipboard.
fn copied(h: &Harness<'static, Framed>) -> Option<String> {
    h.output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
}

/// Both viewers at the first slide of the normal view, drawn at half scale so it fits whole.
fn pair(name: &str) -> (Harness<'static, Framed>, Harness<'static, Framed>) {
    let mut pair = (
        drawn(&format!("{name}-a"), false),
        drawn(&format!("{name}-b"), true),
    );
    for h in [&mut pair.0, &mut pair.1] {
        h.state_mut().viewer.set_zoom(Some(0.5));
        settle(h);
    }
    pair
}

#[test]
fn a_press_selects_the_same_element_and_copy_gives_the_same_words() {
    let (mut framed, mut bare) = pair("parity-copy");
    let mut copies = Vec::new();
    for h in [&mut framed, &mut bare] {
        let at = on_slide(h, LINE);
        press_at(h, at);
        let ctx = h.ctx.clone();
        assert!(h.state_mut().viewer.run(
            &ctx,
            typeslides_viewer::commands::Command::Product(ViewerCommand::CopyText)
        ));
        h.step();
        copies.push((h.state().viewer.frame_state().selection, copied(h)));
        h.run();
    }
    assert!(
        copies[0].0.is_some(),
        "a press on the words selects an element"
    );
    assert!(copies[0].1.is_some(), "its words are copied");
    assert_eq!(copies[0], copies[1], "the selection and the copied words");
}

#[test]
fn the_pointer_shows_the_same_cursor_over_text_and_over_nothing() {
    let (mut framed, mut bare) = pair("parity-cursor");
    for point in [LINE, NOTHING, BELOW_WORDS] {
        let mut icons = Vec::new();
        for h in [&mut framed, &mut bare] {
            let at = on_slide(h, point);
            h.hover_at(at);
            h.run();
            icons.push(h.output().platform_output.cursor_icon);
        }
        assert_eq!(icons[0], icons[1], "the cursor at {point:?}");
    }
}

#[test]
fn a_pinch_zooms_the_slide_alike() {
    let (mut framed, mut bare) = pair("parity-pinch");
    for factor in [1.5_f32, 1.5, 0.5] {
        for h in [&mut framed, &mut bare] {
            let at = on_slide(h, (640.0, 360.0));
            h.hover_at(at);
            h.run();
            h.event(Event::Zoom(factor));
            h.run();
        }
        assert_eq!(
            framed.state().viewer.frame_state().zoom,
            bare.state().viewer.frame_state().zoom,
            "after a pinch of {factor}"
        );
    }
}

#[test]
fn a_swipe_and_a_wheel_turn_the_slide_alike() {
    let (mut framed, mut bare) = pair("parity-turn");
    // A finger swiped left turns to the next slide (viewer.md 「터치 제스처」).
    for h in [&mut framed, &mut bare] {
        let from = on_slide(h, (900.0, 360.0));
        let to = on_slide(h, (300.0, 360.0));
        support::touch::finger(h, from, egui::TouchPhase::Start);
        h.step();
        for i in 1..=4 {
            let at = from + (to - from) * (i as f32 / 4.0);
            support::touch::finger(h, at, egui::TouchPhase::Move);
            h.step();
        }
        support::touch::finger(h, to, egui::TouchPhase::End);
        h.run();
    }
    assert_eq!(
        held(&framed.state().viewer),
        held(&bare.state().viewer),
        "after the swipe"
    );
    assert_eq!(framed.state().viewer.slide(), 1, "the swipe turned a slide");
    // A wheel notch down over the slide turns it again.
    for h in [&mut framed, &mut bare] {
        let at = on_slide(h, (640.0, 360.0));
        h.hover_at(at);
        h.run();
        for _ in 0..10 {
            h.event(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -400.0),
                modifiers: Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.step();
        }
        h.run();
    }
    assert_eq!(
        held(&framed.state().viewer),
        held(&bare.state().viewer),
        "after the wheel"
    );
}

#[test]
fn the_hidden_slides_are_the_same_and_a_show_of_them_follows() {
    let (mut framed, mut bare) = pair("parity-hidden");
    assert_eq!(
        framed.state().viewer.frame_state().hidden,
        bare.state().viewer.frame_state().hidden
    );
    for h in [&mut framed, &mut bare] {
        let ctx = h.ctx.clone();
        let viewer = &mut h.state_mut().viewer;
        assert!(viewer.run(
            &ctx,
            typeslides_viewer::commands::Command::Product(ViewerCommand::ShowHidden)
        ));
        assert!(viewer.run(
            &ctx,
            typeslides_viewer::commands::Command::Product(ViewerCommand::FromStart)
        ));
        h.run();
        settle(h);
        key(h, Key::End);
        settle(h);
    }
    assert_eq!(
        held(&framed.state().viewer),
        held(&bare.state().viewer),
        "the hidden slide shown"
    );
    assert_same(
        &image(&mut framed),
        &image(&mut bare),
        "the hidden slide in the show",
    );
}

#[test]
fn transitions_and_animations_are_drawn_alike_frame_by_frame() {
    let mut pair = Vec::new();
    for (name, frameless) in [("framed", false), ("frameless", true)] {
        let dir = scratch(&format!("parity-motion-{name}"));
        let file = support::motion::MotionDeck::default().pptx(&dir, "motion.pptx", "");
        let mut v = viewer_in(&dir);
        v.set_frameless(frameless);
        // The viewer's show tools show for a while after a show starts; the frameless viewer
        // has none, so the viewer's are left out here.
        v.change_settings(|s| s.show_tools = typeslides_viewer::settings::ToolsBar::Never);
        v.open_path(&file);
        support::opened(&mut v);
        let mut h = support::framed_stepping(v, Language::Korean, WINDOW, 0.1);
        h.state_mut().viewer.set_view(View::Show);
        settle(&mut h);
        pair.push(h);
    }
    let (mut framed, mut bare) = (pair.remove(0), pair.remove(0));
    assert_same(&image(&mut framed), &image(&mut bare), "the first slide");
    let mut frames = 0;
    for round in 0..6 {
        for h in [&mut framed, &mut bare] {
            let ctx = h.ctx.clone();
            h.state_mut().viewer.run(
                &ctx,
                typeslides_viewer::commands::Command::Product(ViewerCommand::Next),
            );
        }
        // The show moves through a step's animation or a slide's transition frame by frame.
        for step in 0..14 {
            framed.step();
            bare.step();
            assert_eq!(
                (
                    framed.state().viewer.showing(),
                    framed.state().viewer.show_position().cloned()
                ),
                (
                    bare.state().viewer.showing(),
                    bare.state().viewer.show_position().cloned()
                ),
                "round {round}, frame {step}"
            );
            assert_same(
                &image(&mut framed),
                &image(&mut bare),
                &format!("round {round}, frame {step}"),
            );
            frames += 1;
        }
    }
    assert_eq!(frames, 84);
}
