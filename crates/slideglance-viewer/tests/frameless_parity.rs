//! A frameless viewer does what the viewer does in the slide area. The same scripted input goes
//! to a framed viewer and a frameless one on the same presentation, and what each did is
//! compared: the state the viewer holds after each step, and the pixels of the slide area. The
//! show fills the whole window in both, so its frames are compared whole; the normal view stands
//! beside a list and bars in the framed viewer, so the slide drawn at one scale, with its
//! surround, is cut out of each and compared.

mod support;

use egui::{Event, Key, Modifiers, Rect, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use image::RgbaImage;
use slideglance_l10n::{Args, Language, Localizer};
use slideglance_viewer::keys::VIEWER_SLIDES_SHOWN;
use slideglance_viewer::{View, Viewer, resources};
use support::{Framed, deck_in, framed, scratch, viewer_in};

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

/// The slide on the screen in the normal view, as the screen reader finds it.
fn slide_rect(h: &Harness<'static, Framed>) -> Rect {
    let name = Localizer::new(Language::Korean, &resources())
        .text_with(VIEWER_SLIDES_SHOWN, &Args::new().number("number", 1.0))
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
    assert_eq!(a.size(), b.size(), "the slide at one scale is one size");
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
