//! The frame of a presentation whose first build runs, drawn by the viewer in the state the
//! frame shows and kept as a snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes it
//! again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 프레젠테이션을 빌드하는 중」 | `build_building` |
//!
//! The build's step is what the session's thread reports while it runs, which no frame can
//! wait for at a fixed count, so the state is given as the thread reports it: three of five
//! slides made.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_l10n::Language;
use slideglance_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use slideglance_session::{BuildPhase, BuildState};

use crate::Viewer;
use crate::components::test_app_fonts;
use crate::recent::RecentKind;
use crate::refusal::Reading;

struct State {
    viewer: Viewer,
    ready: bool,
}

#[test]
fn building() {
    let mut viewer = Viewer::default();
    viewer.set_language(Language::Korean);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer.reading = Some(Reading {
        name: "분기 보고".to_owned(),
        kind: RecentKind::Folder,
        read: 0,
        total: 0,
        making: true,
        progress: Some(BuildState::Building {
            phase: BuildPhase::BuildingSlides,
            done: 3,
            total: 5,
        }),
    });
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(1280.0, 800.0))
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
    h.get_by_label("프레젠테이션을 만드는 중입니다");
    h.get_by_label("슬라이드를 만드는 중 · 3/5");
    assert_eq!(h.get_all_by_label("5").count(), 1);
    h.snapshot("build_building");
}
