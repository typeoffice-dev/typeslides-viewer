//! The frame of a presentation whose first build runs, drawn by the viewer in the state the
//! frame shows and kept as a snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes it
//! again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 프레젠테이션을 빌드하는 중」 | `build_building` |
//! | 「뷰어 · 쇼가 슬라이드를 기다리는 중」 | `build_show_waits` |
//! | 「뷰어 태블릿 · 프레젠테이션을 만드는 중」 | `touch_building` |
//! | 「뷰어 태블릿 · 파일을 읽는 중」 | `touch_reading_file` |
//! | 「뷰어 휴대폰 · 프레젠테이션을 만드는 중」 | `phone_building` |
//! | 「뷰어 휴대폰 · 파일을 읽는 중」 | `phone_reading_file` |
//!
//! The build's step is what the session's thread reports while it runs, which no frame can
//! wait for at a fixed count, so the state is given as the thread reports it: three of five
//! slides made.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use typecore_l10n::Language;
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typecore_registry::BuildPhase;
use typecore_session::BuildState;
use typeslides_session::{FOLDER, PPTX};

#[path = "../tests/support/board.rs"]
mod board;

use crate::Viewer;
use crate::components::test_app_fonts;
use typecore_app::AppCore;
use typecore_app::refusal::Reading;

struct State {
    viewer: Viewer,
    ready: bool,
}

/// The desktop window of the frame `frame` while three of five slides are made.
fn window_building(frame: &str) -> Harness<'static, State> {
    let (w, h) = board::window(frame);
    let mut viewer = Viewer::default();
    viewer.set_language(Language::Korean);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    *viewer.app.reading_mut() = Some(Reading {
        name: "분기 보고".to_owned(),
        kind: FOLDER,
        read: 0,
        total: 0,
        making: true,
        progress: Some(BuildState::Building {
            phase: BuildPhase::BuildingParts,
            done: 3,
            total: 5,
        }),
    });
    Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(w, h))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let language = s.viewer.language();
                    s.viewer
                        .look_mut()
                        .set_fonts(ui.ctx(), &test_app_fonts(), language);
                    s.viewer.look().apply(ui.ctx());
                    s.ready = true;
                }
                s.viewer.show(ui);
            },
            State {
                viewer,
                ready: false,
            },
        )
}

#[test]
fn building() {
    const FRAME: &str = "뷰어 · 프레젠테이션을 빌드하는 중";
    let mut h = window_building(FRAME);
    h.run();
    h.get_by_label("프레젠테이션을 만드는 중입니다");
    h.get_by_label("슬라이드를 만드는 중 · 3/5");
    // The list holds one hatched preview for each slide the build will make.
    for n in 1..=5 {
        assert_eq!(h.get_all_by_label(&n.to_string()).count(), 1, "preview {n}");
    }
    assert_eq!(h.query_all_by_label("6").count(), 0, "no sixth preview");
    board::hold(&mut h, FRAME, &board::Options::new());
    h.snapshot("build_building");
}

/// 「처음부터」 pressed meanwhile: the show waits, and the notice says that it starts next.
#[test]
fn a_show_waits() {
    const FRAME: &str = "뷰어 · 쇼가 슬라이드를 기다리는 중";
    let mut h = window_building(FRAME);
    h.run();
    h.get_by_label("처음부터").click();
    h.run();
    // The notice's sentence describes its title to a screen reader.
    let notice = h.get_by_label("프레젠테이션을 만드는 중입니다");
    assert_eq!(
        notice.accesskit_node().description().as_deref(),
        Some("슬라이드를 다 만들면 슬라이드 쇼를 시작합니다.")
    );
    h.get_by_label("슬라이드를 만드는 중 · 3/5");
    board::hold(&mut h, FRAME, &board::Options::new());
    h.snapshot("build_show_waits");
}

/// The first build or the file being read, in a touch window of `size` (the touch frames' page
/// sizes): `making` the build's step, else 12.4 of 31.0 MB of the PPTX file read.
fn touch_frame(making: bool, size: (f32, f32)) -> Harness<'static, State> {
    let mut viewer = Viewer::default();
    viewer.set_language(Language::Korean);
    viewer.set_touch_input(true);
    *viewer.app.reading_mut() = Some(Reading {
        // The web page reads a file the browser names, with its extension.
        name: "2026 사업계획.pptx".to_owned(),
        kind: PPTX,
        read: if making { 0 } else { 12_400_000 },
        total: if making { 0 } else { 31_000_000 },
        making,
        progress: making.then_some(BuildState::Building {
            phase: BuildPhase::BuildingParts,
            done: 3,
            total: 5,
        }),
    });
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(size.0, size.1))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let language = s.viewer.language();
                    s.viewer
                        .look_mut()
                        .set_fonts(ui.ctx(), &test_app_fonts(), language);
                    s.viewer.look().apply(ui.ctx());
                    s.ready = true;
                }
                s.viewer.show(ui);
            },
            State {
                viewer,
                ready: false,
            },
        );
    h.run();
    h
}

#[test]
fn touch_building() {
    let frame = "뷰어 태블릿 · 프레젠테이션을 만드는 중";
    let mut h = touch_frame(true, board::window(frame));
    h.get_by_label("프레젠테이션을 만드는 중입니다");
    board::hold(&mut h, frame, &board::Options::new());
    h.snapshot("touch_building");
}

#[test]
fn touch_reading_file() {
    let frame = "뷰어 태블릿 · 파일을 읽는 중";
    let mut h = touch_frame(false, board::window(frame));
    h.get_by_label("프레젠테이션을 여는 중입니다");
    board::hold(&mut h, frame, &board::Options::new());
    h.snapshot("touch_reading_file");
}

#[test]
fn phone_building() {
    let frame = "뷰어 휴대폰 · 프레젠테이션을 만드는 중";
    let mut h = touch_frame(true, board::window(frame));
    board::hold(&mut h, frame, &board::Options::new());
    h.snapshot("phone_building");
}

#[test]
fn phone_reading_file() {
    let frame = "뷰어 휴대폰 · 파일을 읽는 중";
    let mut h = touch_frame(false, board::window(frame));
    board::hold(&mut h, frame, &board::Options::new());
    h.snapshot("phone_reading_file");
}
