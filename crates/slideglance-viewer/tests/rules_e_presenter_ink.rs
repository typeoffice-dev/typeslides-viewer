//! The presenter view and the audience's slide show draw the same ink (viewer.md 「보기」 쇼의
//! 잉크): a stroke drawn on one is on the other, as large for the slide it is drawn on.

#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::sync::Arc;

use egui::{Pos2, Rect, Theme, pos2, vec2};
use egui_kittest::Harness;
use slideglance_panels::widgets::PresenterLayout;
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::presenter::{DisplayHost, DisplayInfo};
use slideglance_viewer::{View, Viewer};
use support::pointer::button;
use support::{KITTEST_MARGIN, common, deck_in, scratch, settle, viewer_in};
use typecore_l10n::Language;
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;

struct Displays;

impl DisplayHost for Displays {
    fn displays(&self) -> Vec<DisplayInfo> {
        ["Built-in Retina Display", "Projector"]
            .iter()
            .enumerate()
            .map(|(i, name)| DisplayInfo {
                name: (*name).to_owned(),
                main: i == 0,
            })
            .collect()
    }
}

/// What the harness draws: the presenter view, or the audience's show of the same viewer.
struct Both {
    viewer: Viewer,
    audience: bool,
    ready: bool,
}

const SIZE: (f32, f32) = (1600.0, 900.0);

fn window(name: &str) -> Harness<'static, Both> {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    v.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut v);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.set_display_host(Arc::new(Displays));
    v.set_language(Language::Korean);
    v.set_view(View::Presenter);
    let mut h = Harness::builder()
        .with_step_dt(0.25)
        .with_max_steps(32)
        .with_theme(Theme::Light)
        .with_size(vec2(SIZE.0, SIZE.1))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut Both| {
                if !s.ready {
                    let language = s.viewer.language();
                    s.viewer
                        .look_mut()
                        .set_fonts(ui.ctx(), &common::app_fonts(), language);
                    s.viewer.look().apply(ui.ctx());
                    ui.ctx()
                        .all_styles_mut(|style| style.visuals.text_cursor.blink = false);
                    s.ready = true;
                }
                match s.audience {
                    true => s.viewer.audience(ui),
                    false => s.viewer.show(ui),
                }
            },
            Both {
                viewer: v,
                audience: false,
                ready: false,
            },
        );
    let _ = h.run_ok();
    settle(&mut h, |s: &Both| &s.viewer);
    h
}

/// A drag through `points`: a press, moves and a release in frames.
fn drag(h: &mut Harness<'static, Both>, points: &[Pos2]) {
    h.event(egui::Event::PointerMoved(points[0]));
    h.run();
    h.event(button(points[0], true));
    h.run();
    for p in &points[1..] {
        h.event(egui::Event::PointerMoved(*p));
        h.step();
    }
    h.event(button(points[points.len() - 1], false));
    h.run();
}

/// How many pixels of `area` the pen's red covers.
fn red(h: &mut Harness<'static, Both>, area: Rect) -> usize {
    let image = h.render().expect("the frame renders");
    let mut n = 0;
    for y in area.top() as u32..area.bottom() as u32 {
        for x in area.left() as u32..area.right() as u32 {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            if r > 150 && g < 90 && b < 90 {
                n += 1;
            }
        }
    }
    n
}

/// The slide the audience's show fits to the window.
fn audience_slide() -> Rect {
    let w = SIZE.0 - 2.0 * KITTEST_MARGIN;
    let h = SIZE.1 - 2.0 * KITTEST_MARGIN;
    let height = (w * 9.0 / 16.0).min(h);
    let width = height * 16.0 / 9.0;
    Rect::from_center_size(pos2(SIZE.0 / 2.0, SIZE.1 / 2.0), vec2(width, height))
}

/// A stroke drawn on the presenter's slide is drawn on the audience's, and one drawn on the
/// audience's is on the presenter's, each as large for its slide as the other.
#[test]
fn the_presenter_view_and_the_audience_draw_the_same_ink() {
    let mut h = window("rules-e-presenter-ink");
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(SIZE.0, SIZE.1)).shrink(KITTEST_MARGIN);
    let presenter_slide = PresenterLayout::new(screen).current();
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::Pen))
    );
    h.run();
    let along = |slide: Rect, y: f32| -> Vec<Pos2> {
        (0..=10)
            .map(|i| slide.min + vec2((0.2 + 0.04 * i as f32) * slide.width(), y * slide.height()))
            .collect()
    };
    drag(&mut h, &along(presenter_slide, 0.15));
    h.run();
    let on_presenter = red(&mut h, presenter_slide);
    assert!(
        on_presenter > 100,
        "the stroke is on the presenter's slide: {on_presenter}"
    );
    h.state_mut().audience = true;
    h.run();
    let audience = audience_slide();
    let on_audience = red(&mut h, audience);
    assert!(on_audience > 100, "and on the audience's: {on_audience}");
    let share = |n: usize, slide: Rect| n as f32 / slide.area();
    let (p, a) = (
        share(on_presenter, presenter_slide),
        share(on_audience, audience),
    );
    assert!(
        (p - a).abs() < 0.3 * p.max(a),
        "as much of each slide: {p} against {a}"
    );
    // A stroke drawn on the audience's slide is on the presenter's.
    drag(&mut h, &along(audience, 0.8));
    h.run();
    h.state_mut().audience = false;
    h.run();
    let lower = Rect::from_min_max(
        presenter_slide.min + vec2(0.0, 0.7 * presenter_slide.height()),
        presenter_slide.max,
    );
    assert!(
        red(&mut h, lower) > 50,
        "the audience's stroke is on the presenter's slide"
    );
}
