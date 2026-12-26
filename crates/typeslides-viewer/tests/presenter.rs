//! The presenter view (viewer.md 「보기」 발표자 보기, 「두 디스플레이」, 「치수」 발표자 보기) over
//! the canvas's test deck (three slides, the third hidden from the show, notes on the first):
//! the measured layout scaled to the screen, the timer, the notes' size, the slide strip, the
//! displays a show stands on and their swap, how a show
//! ends with 「검은 화면으로 끝내기」 off, and the frames of the mockup's 「뷰어」 group it draws,
//! kept as snapshots under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 발표자 보기」 | `presenter` |
//! | 「뷰어 · 발표자 보기 · 타이머 일시 중지」 | `presenter_paused` |
//! | 「뷰어 · 발표자 보기 · 노트 없는 마지막 슬라이드」 | `presenter_last` |
//! | 「뷰어 · 발표자 보기 · 창」 | `presenter_window` |
//! | 「뷰어 · 설정 · 슬라이드 쇼」 | `settings_show` |
//! | 「뷰어 · 발표자 보기 · 펜」 | `presenter_pen` |
//! | 「뷰어 · 발표자 보기 · 기타 옵션」 | `presenter_more` |
//! | 「뷰어 · 발표자 보기 · 검은 화면」 | `presenter_black` |
//! | 「뷰어 · 발표자 보기 · 모든 슬라이드」 | `presenter_grid` |
#![cfg(not(target_arch = "wasm32"))]

use crate::support;
use typecore_look::fit as pseudo;

use std::path::Path;
use std::sync::Arc;

use egui::{Context, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use support::{Framed, KITTEST_MARGIN, deck_in, framed_stepping, scratch, settle, viewer_in};
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Key, Language, Localizer};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typeslides_panels::keys::{
    VIEWER_PRESENTER_END_LABEL, VIEWER_PRESENTER_NEXT_HEADING, VIEWER_PRESENTER_PAUSED,
};
use typeslides_panels::widgets::PresenterLayout;
use typeslides_viewer::View;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::keys::{
    VIEWER_COMMAND_NEXT, VIEWER_COMMAND_PAUSE_TIMER, VIEWER_COMMAND_RESUME_TIMER,
};
use typeslides_viewer::presenter::{DisplayHost, DisplayInfo, Screens};
use typeslides_viewer::resources;
use typeslides_viewer::settings::ShowDisplay;

/// A computer with the displays `names`, the first the main one.
struct Displays(&'static [&'static str]);

impl DisplayHost for Displays {
    fn displays(&self) -> Vec<DisplayInfo> {
        self.0
            .iter()
            .enumerate()
            .map(|(i, name)| DisplayInfo {
                name: (*name).to_owned(),
                main: i == 0,
            })
            .collect()
    }
}

const TWO: &[&str] = &["Built-in Retina Display", "Projector"];
const ONE: &[&str] = &["Built-in Retina Display"];

/// 오후 2:40, the time of day the mockup's frames show.
fn afternoon() -> Option<u32> {
    Some(14 * 3600 + 40 * 60)
}

fn text(key: Key) -> String {
    Localizer::new(Language::Korean, &resources())
        .text(key)
        .as_str()
        .to_owned()
}

/// The viewer of `dir`'s app data over a copy of the test deck, opened, on a computer with the
/// displays `displays`, its clock at 오후 2:40.
fn opened(dir: &Path, displays: &'static [&'static str]) -> Viewer {
    let mut v = viewer_in(dir);
    v.open_path(&deck_in(dir, "분기 보고"));
    support::opened(&mut v);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.set_display_host(Arc::new(Displays(displays)));
    v.set_time_of_day(afternoon);
    v
}

/// `v` drawn in a window `size` points large, each step a quarter of a second (a press and
/// its release, a step apart, stay a click), settled.
fn drawn(v: Viewer, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut h = framed_stepping(v, Language::Korean, size, 0.25);
    settle(&mut h, |s| &s.viewer);
    h
}

/// The presenter view on the first of two displays, 1600 × 900 as the mockup draws it.
fn presenter(name: &str) -> Harness<'static, Framed> {
    let mut v = opened(&scratch(name), TWO);
    v.set_view(View::Presenter);
    drawn(v, (1600.0, 900.0))
}

/// The timer back at zero and one step on, so a snapshot reads 「00:00」 whatever number of frames
/// the slides took to be drawn.
fn clock_at_zero(h: &mut Harness<'static, Framed>) {
    let ctx = h.ctx.clone();
    h.state_mut()
        .viewer
        .run(&ctx, Command::Product(ViewerCommand::RestartTimer));
    h.step();
}

fn run(h: &mut Harness<'static, Framed>, command: Command) -> bool {
    let ctx = h.ctx.clone();
    let ran = h.state_mut().viewer.run(&ctx, command);
    h.run();
    ran
}

#[test]
fn the_presenter_view_snapshot() {
    let mut h = presenter("presenter-frame");
    assert_eq!(
        h.state().viewer.show_screens(),
        Some(Screens {
            presenter: 0,
            audience: 1
        })
    );
    h.get_by_label(&text(VIEWER_PRESENTER_NEXT_HEADING));
    h.get_by_label("오후 2:40");
    // The slide shown (its picture and the press over it) and its strip preview; a harness
    // opens no window of its own, so the slide show is not embedded in this one.
    assert_eq!(h.get_all_by_label("슬라이드 1").count(), 3);
    clock_at_zero(&mut h);
    h.snapshot("presenter");
}

#[test]
fn the_parts_stand_where_the_measured_layout_puts_them_on_any_screen() {
    for size in [(2560.0, 1440.0), (1600.0, 900.0), (1440.0, 900.0)] {
        let mut v = opened(&scratch("presenter-layout"), TWO);
        v.set_view(View::Presenter);
        let h = drawn(v, size);
        let screen =
            Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)).shrink(KITTEST_MARGIN);
        let l = PresenterLayout::new(screen);
        let heading = h.get_by_label(&text(VIEWER_PRESENTER_NEXT_HEADING)).rect();
        assert!(
            (heading.min - l.next_heading()).length() < 0.5,
            "「다음 슬라이드」 at {:?}, the layout puts it at {:?} on {size:?}",
            heading.min,
            l.next_heading()
        );
        let next = h.get_by_label(&text(VIEWER_COMMAND_NEXT)).rect();
        assert!(
            (next.min - l.next_button().min).length() < 0.5,
            "「다음」 at {next:?} on {size:?}"
        );
        // The slide shown is fitted inside its place, centred.
        let current = h
            .get_all_by_label("슬라이드 1")
            .map(|n| n.rect())
            .max_by(|a, b| a.area().total_cmp(&b.area()))
            .expect("the slide shown");
        assert!(
            l.current().expand(0.5).contains_rect(current),
            "{current:?} on {size:?}"
        );
        assert!((current.center() - l.current().center()).length() < 1.0);
    }
}

#[test]
fn the_timer_pauses_resumes_and_restarts_and_the_show_runs_on() {
    let mut h = presenter("presenter-timer");
    let elapsed = |h: &Harness<'static, Framed>| h.state().viewer.timer().unwrap();
    let (at, running) = elapsed(&h);
    assert!(
        running && at > 0.0,
        "it runs from the show's first frame: {at}"
    );
    assert!(run(&mut h, Command::Product(ViewerCommand::PauseTimer)));
    let (paused, running) = elapsed(&h);
    assert!(!running);
    for _ in 0..8 {
        h.step();
    }
    assert_eq!(elapsed(&h).0, paused, "a paused timer stands");
    h.get_by_label(&text(VIEWER_PRESENTER_PAUSED));
    h.get_by_label(&text(VIEWER_COMMAND_RESUME_TIMER));
    assert!(
        !h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::PauseTimer))
    );
    // The show steps on while the timer is paused.
    assert!(run(&mut h, Command::Product(ViewerCommand::Next)));
    assert_eq!(h.state().viewer.showing(), Some(1));
    assert!(run(&mut h, Command::Product(ViewerCommand::ResumeTimer)));
    for _ in 0..4 {
        h.step();
    }
    assert!(elapsed(&h).0 > paused);
    h.get_by_label(&text(VIEWER_COMMAND_PAUSE_TIMER));
    assert!(run(&mut h, Command::Product(ViewerCommand::RestartTimer)));
    assert!(elapsed(&h).0 <= 1.0, "back to zero and running");
}

#[test]
fn the_paused_timer_snapshot() {
    let mut h = presenter("presenter-paused");
    clock_at_zero(&mut h);
    assert!(run(&mut h, Command::Product(ViewerCommand::PauseTimer)));
    h.snapshot("presenter_paused");
}

#[test]
fn with_the_timer_setting_off_it_waits_at_zero() {
    let dir = scratch("presenter-timer-off");
    let mut v = opened(&dir, TWO);
    v.change_settings(|s| s.timer_starts = false);
    v.set_view(View::Presenter);
    let mut h = drawn(v, (1600.0, 900.0));
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(h.state().viewer.timer(), Some((0.0, false)));
    h.get_by_label("00:00");
}

#[test]
fn the_notes_grow_and_shrink_within_their_bounds() {
    let mut h = presenter("presenter-notes");
    let size = |h: &Harness<'static, Framed>| h.state().viewer.notes_size().unwrap();
    assert_eq!(size(&h), 22.0);
    assert!(run(&mut h, Command::Product(ViewerCommand::NotesLarger)));
    assert_eq!(size(&h), 26.0);
    while h
        .state()
        .viewer
        .enabled(Command::Product(ViewerCommand::NotesSmaller))
    {
        run(&mut h, Command::Product(ViewerCommand::NotesSmaller));
    }
    assert_eq!(size(&h), 10.0);
    assert!(
        !run(&mut h, Command::Product(ViewerCommand::NotesSmaller)),
        "no smaller than the least"
    );
    while h
        .state()
        .viewer
        .enabled(Command::Product(ViewerCommand::NotesLarger))
    {
        run(&mut h, Command::Product(ViewerCommand::NotesLarger));
    }
    assert_eq!(size(&h), 58.0);
}

#[test]
fn the_last_slide_shows_the_end_of_the_show_next_and_no_notes() {
    let mut h = presenter("presenter-last");
    assert!(run(&mut h, Command::Product(ViewerCommand::Next)));
    assert_eq!(
        h.state().viewer.showing(),
        Some(1),
        "the hidden third is skipped"
    );
    settle(&mut h, |s| &s.viewer);
    h.get_by_label(&text(VIEWER_PRESENTER_END_LABEL));
    h.get_by_label("이 슬라이드에는 발표자 노트가 없습니다.");
    clock_at_zero(&mut h);
    h.snapshot("presenter_last");
    assert!(run(&mut h, Command::Product(ViewerCommand::Next)));
    assert_eq!(h.state().viewer.showing(), None, "the end screen");
    h.get_by_label("쇼 끝");
}

#[test]
fn a_press_on_the_strip_goes_to_its_slide_hidden_too() {
    let mut h = presenter("presenter-strip");
    // The strip's preview of the hidden third slide; the slide shown is named so too.
    let tile = h
        .get_all_by_label("슬라이드 3")
        .min_by(|a, b| a.rect().area().total_cmp(&b.rect().area()))
        .expect("the strip's preview");
    tile.click();
    h.run();
    assert_eq!(h.state().viewer.showing(), Some(2));
}

#[test]
fn the_displays_swap_and_the_slide_show_takes_both() {
    let mut h = presenter("presenter-swap");
    assert!(run(&mut h, Command::Product(ViewerCommand::SwapDisplays)));
    let on = Some(Screens {
        presenter: 1,
        audience: 0,
    });
    assert_eq!(h.state().viewer.show_screens(), on);
    assert!(run(&mut h, Command::Product(ViewerCommand::Next)));
    assert!(run(&mut h, Command::Product(ViewerCommand::UseSlideShow)));
    assert_eq!(h.state().viewer.view(), View::Show);
    assert_eq!(h.state().viewer.showing(), Some(1), "the show runs on");
    assert_eq!(
        h.state().viewer.show_screens(),
        on,
        "each window on its display"
    );
    assert!(
        !h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::SwapDisplays))
    );
}

#[test]
fn a_show_starts_with_the_presenter_view_on_two_displays_as_the_settings_say() {
    let ctx = Context::default();
    let dir = scratch("presenter-start");
    let mut v = opened(&dir, TWO);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::FromStart)));
    assert_eq!(
        v.view(),
        View::Presenter,
        "two displays: the presenter view here"
    );
    v.end_show();
    v.change_settings(|s| s.presenter_view = false);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::FromStart)));
    assert_eq!(
        v.view(),
        View::Show,
        "「발표자 보기 사용」 off: the show alone"
    );
    assert_eq!(
        v.show_screens(),
        Some(Screens {
            presenter: 0,
            audience: 1
        })
    );
    v.end_show();
    v.change_settings(|s| s.show_display = ShowDisplay::Named("Built-in Retina Display".into()));
    assert!(v.run(&ctx, Command::Product(ViewerCommand::Presenter)));
    assert_eq!(
        v.show_screens(),
        Some(Screens {
            presenter: 1,
            audience: 0
        }),
        "the display named takes the show"
    );
    v.end_show();
    let mut one = opened(&scratch("presenter-start-one"), ONE);
    assert!(one.run(&ctx, Command::Product(ViewerCommand::FromStart)));
    assert_eq!(one.view(), View::Show, "one display: the show alone");
    assert_eq!(one.show_screens(), None);
}

#[test]
fn the_presenter_view_in_a_window_has_its_own_title_bar_snapshot() {
    let mut v = opened(&scratch("presenter-window"), ONE);
    v.set_view(View::Presenter);
    let mut h = drawn(v, (1280.0, 800.0));
    assert_eq!(h.state().viewer.show_screens(), None);
    h.get_by_label("발표자 보기 - [분기 보고]");
    clock_at_zero(&mut h);
    h.snapshot("presenter_window");
}

#[test]
fn with_the_black_end_off_the_show_ends_after_its_last_slide() {
    let ctx = Context::default();
    let mut v = opened(&scratch("presenter-black-off"), ONE);
    v.change_settings(|s| s.end_black = false);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::FromStart)));
    let mut h = drawn(v, (1280.0, 800.0));
    assert!(run(&mut h, Command::Product(ViewerCommand::Next)));
    assert_eq!(h.state().viewer.showing(), Some(1));
    assert!(run(&mut h, Command::Product(ViewerCommand::Next)));
    assert_eq!(
        h.state().viewer.view(),
        View::Normal,
        "no end screen: the show ended"
    );
}

#[test]
fn the_slide_show_settings_snapshot() {
    let dir = scratch("settings-show");
    let mut v = opened(&dir, TWO);
    v.open_page(Page::Settings(typeslides_viewer::settings::SHOW_SECTION));
    let mut h = drawn(v, (1280.0, 800.0));
    h.snapshot("settings_show");
    h.get_by_label("쇼를 띄울 디스플레이");
}

#[test]
fn every_presenter_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for (size, displays) in [((1600.0, 900.0), TWO), ((1280.0, 800.0), ONE)] {
            let mut v = opened(&scratch("presenter-fit"), displays);
            v.set_view(View::Presenter);
            let mut h = framed_stepping(v, language, size, 1.0);
            settle(&mut h, |s| &s.viewer);
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            let label = format!("presenter, {language:?}, {size:?}");
            pseudo::assert_fits_scrolled(h.output(), screen, &label);
        }
    });
}

/// The presenter view of the frames' presentation on its third slide, on the frame's display, a
/// computer with two displays.
fn presenter_of_frames(name: &str, frame: &str) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    v.open_path(&support::frame_deck(&dir, "분기 보고"));
    support::opened(&mut v);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.set_display_host(Arc::new(Displays(TWO)));
    v.set_time_of_day(afternoon);
    v.go_to(2);
    v.set_view(View::Presenter);
    drawn(v, support::board::window(frame))
}

/// What the frames say as examples: the elapsed time of their timer.
fn presenter_options() -> support::board::Options {
    support::board::Options::new().ignore(&["12:34", "00:*"])
}

#[test]
fn the_pen_menu_opens_over_the_pen_button_snapshot() {
    let frame = "뷰어 · 발표자 보기 · 펜";
    let mut h = presenter_of_frames("presenter-pen", frame);
    h.query_all_by_label("펜")
        .last()
        .expect("the pen button")
        .click();
    h.run();
    assert!(
        h.query_all_by_label("형광펜").next().is_some(),
        "the pen menu is open"
    );
    support::board::hold(&mut h, frame, &presenter_options());
    clock_at_zero(&mut h);
    h.snapshot("presenter_pen");
}

#[test]
fn the_more_options_menu_opens_over_its_button_snapshot() {
    let frame = "뷰어 · 발표자 보기 · 기타 옵션";
    let mut h = presenter_of_frames("presenter-more", frame);
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    assert!(
        h.query_all_by_label("검은 화면").next().is_some(),
        "the menu is open"
    );
    support::board::hold(&mut h, frame, &presenter_options());
    clock_at_zero(&mut h);
    h.snapshot("presenter_more");
}

/// 「모든 슬라이드」, the all-slides grid's heading.
const GRID_HEADING: &str = "모든 슬라이드";

#[test]
fn the_all_slides_button_opens_the_grid_in_the_presenter_view_and_a_slide_pressed_goes_there() {
    let mut h = presenter("presenter-grid");
    assert!(h.query_all_by_label(GRID_HEADING).next().is_none());
    h.get_by_label("모든 슬라이드 보기").click();
    h.run();
    h.get_by_label(GRID_HEADING);
    // The grid takes the presenter view's place: its tools are not drawn under it.
    assert!(
        h.query_all_by_label(&text(VIEWER_PRESENTER_NEXT_HEADING))
            .next()
            .is_none(),
        "the presenter view's parts stand under the grid"
    );
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.query_all_by_label(GRID_HEADING).next().is_none());
    h.get_by_label(&text(VIEWER_PRESENTER_NEXT_HEADING));
    // A slide pressed in the grid is the one the show goes to.
    h.get_by_label("모든 슬라이드 보기").click();
    h.run();
    h.get_by_label("2").click();
    h.run();
    assert!(h.query_all_by_label(GRID_HEADING).next().is_none());
    h.get_by_label("슬라이드 2/3");
}

#[test]
fn the_black_and_white_screens_cover_the_slide_shown_in_the_presenter_view_until_pressed() {
    for (command, name) in [
        (Command::Product(ViewerCommand::BlackScreen), "검은 화면"),
        (Command::Product(ViewerCommand::WhiteScreen), "흰 화면"),
    ] {
        let mut h = presenter("presenter-cover");
        assert!(run(&mut h, command));
        h.get_by_label(name).click();
        h.run();
        assert!(
            h.query_all_by_label(name).next().is_none(),
            "the {name} stays after a press on it"
        );
        // The rest of the view is there under the cover and after it.
        h.get_by_label(&text(VIEWER_PRESENTER_NEXT_HEADING));
    }
}

#[test]
fn the_cover_leaves_the_presenter_views_tools_pressable() {
    let mut h = presenter("presenter-cover-tools");
    assert!(run(&mut h, Command::Product(ViewerCommand::BlackScreen)));
    h.get_by_label(&text(VIEWER_COMMAND_NEXT)).click();
    h.run();
    h.get_by_label("슬라이드 2/3");
}

#[test]
fn the_black_screen_covers_the_slide_shown_in_the_presenter_view_snapshot() {
    let frame = "뷰어 · 발표자 보기 · 검은 화면";
    let mut h = presenter_of_frames("presenter-black", frame);
    assert!(run(&mut h, Command::Product(ViewerCommand::BlackScreen)));
    h.get_by_label("검은 화면");
    support::board::hold(&mut h, frame, &presenter_options());
    clock_at_zero(&mut h);
    h.snapshot("presenter_black");
}

#[test]
fn the_all_slides_grid_takes_the_presenter_views_place_snapshot() {
    let frame = "뷰어 · 발표자 보기 · 모든 슬라이드";
    let mut h = presenter_of_frames("presenter-grid-frame", frame);
    h.get_by_label("모든 슬라이드 보기").click();
    h.run();
    settle(&mut h, |s| &s.viewer);
    h.get_by_label("2");
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("presenter_grid");
}
