//! Rules of the presenter view's hiding (viewer.md 「보기」 발표자 보기).

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_panels::keys::VIEWER_PRESENTER_NEXT_HEADING;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::presenter::{DisplayHost, DisplayInfo, Screens};
use slideglance_viewer::{View, resources};
use support::{Framed, deck_in, framed_stepping, scratch, settle, viewer_in};
use typecore_l10n::{Language, Localizer};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;

/// A computer with two displays, the first the main one.
struct Two;

impl DisplayHost for Two {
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

fn text(key: typecore_l10n::Key) -> String {
    Localizer::new(Language::Korean, &resources())
        .text(key)
        .as_str()
        .to_owned()
}

/// The presenter view on the first of two displays.
fn presenter(name: &str) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    v.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut v);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.set_display_host(Arc::new(Two));
    v.set_view(View::Presenter);
    let mut h = framed_stepping(v, Language::Korean, (1600.0, 900.0), 0.25);
    settle(&mut h, |s| &s.viewer);
    h
}

/// Presses the 「기타 슬라이드 쇼 옵션」 menu's row `row`.
fn more_row(h: &mut Harness<'static, Framed>, row: &str) {
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    h.get_by_label(row).click();
    h.run();
}

/// 「발표자 보기 숨기기」 puts the slide show on this display too, and the same menu of the show
/// tools then offers 「발표자 보기 표시」, which brings the presenter view back.
#[test]
fn hiding_the_presenter_view_shows_the_show_here_and_the_same_menu_shows_it_again() {
    let hide = text(Command::Product(ViewerCommand::HidePresenter).spec().label);
    let show = text(Command::Product(ViewerCommand::ShowPresenter).spec().label);
    let next = text(VIEWER_PRESENTER_NEXT_HEADING);
    let mut h = presenter("rules-b-presenter-hide");
    assert!(h.query_by_label(&next).is_some(), "the presenter view");
    assert!(h.query_by_label(&show).is_none());
    more_row(&mut h, &hide);
    assert!(h.state().viewer.presenter_hidden());
    assert!(
        h.query_by_label(&next).is_none(),
        "the presenter view's parts are gone, the show is drawn in their place"
    );
    assert_eq!(
        h.state().viewer.show_screens(),
        Some(Screens {
            presenter: 0,
            audience: 1
        }),
        "the other display keeps the show"
    );
    // The show tools of the shown slide offer the presenter view back in the same menu.
    support::show::point(&mut h, egui::pos2(800.0, 450.0));
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    assert!(h.query_by_label(&hide).is_none(), "nothing left to hide");
    h.get_by_label(&show).click();
    h.run();
    assert!(!h.state().viewer.presenter_hidden());
    assert!(
        h.query_by_label(&next).is_some(),
        "the presenter view is back"
    );
}

/// Displays read through a count of the reads, listed as the system lists them: the main one
/// last.
struct Counting(Arc<AtomicUsize>);

impl DisplayHost for Counting {
    fn displays(&self) -> Vec<DisplayInfo> {
        self.0.fetch_add(1, Ordering::SeqCst);
        vec![
            DisplayInfo {
                name: "Projector".to_owned(),
                main: false,
            },
            DisplayInfo {
                name: "Built-in Retina Display".to_owned(),
                main: true,
            },
        ]
    }
}

/// The list of displays is read once as a show starts and not again while it runs; the number a
/// screen has is its place in the list the host gives.
#[test]
fn the_displays_are_read_once_as_a_show_starts_in_the_order_the_host_lists_them() {
    let reads = Arc::new(AtomicUsize::new(0));
    let dir = scratch("rules-b-displays-once");
    let mut v = viewer_in(&dir);
    v.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut v);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.set_display_host(Arc::new(Counting(reads.clone())));
    let mut h = framed_stepping(v, Language::Korean, (1600.0, 900.0), 0.25);
    settle(&mut h, |s| &s.viewer);
    let before = reads.load(Ordering::SeqCst);
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::FromStart))
    );
    h.run();
    assert_eq!(
        reads.load(Ordering::SeqCst) - before,
        1,
        "one read for the whole start"
    );
    assert_eq!(h.state().viewer.view(), View::Presenter);
    assert_eq!(
        h.state().viewer.show_screens(),
        Some(Screens {
            presenter: 1,
            audience: 0
        }),
        "a screen's number is its place in the host's list"
    );
    for command in [
        Command::Product(ViewerCommand::Next),
        Command::Product(ViewerCommand::SwapDisplays),
        Command::Product(ViewerCommand::Next),
    ] {
        assert!(h.state_mut().viewer.run(&ctx, command), "{command:?}");
        h.run();
    }
    assert_eq!(
        reads.load(Ordering::SeqCst) - before,
        1,
        "none while the show runs"
    );
}

/// A system whose displays are not read: it lists none.
struct Unread;

impl DisplayHost for Unread {
    fn displays(&self) -> Vec<DisplayInfo> {
        Vec::new()
    }
}

/// The viewport commands the window sent over the next `frames` frames.
fn commands(h: &mut Harness<'static, Framed>, frames: usize) -> Vec<egui::ViewportCommand> {
    let mut all = Vec::new();
    for _ in 0..frames {
        h.step();
        if let Some(out) = h.output().viewport_output.get(&egui::ViewportId::ROOT) {
            all.extend(out.commands.iter().cloned());
        }
    }
    all
}

/// Where the displays are not read, the presenter view stays in the window and the show takes
/// the whole of the window's display; with the displays read each goes to its monitor, and a
/// harness that opens no window of its own gets no viewport for the show.
#[test]
fn without_a_display_list_the_show_takes_the_windows_display_and_the_presenter_view_the_window() {
    let start = |name: &str, host: Arc<dyn DisplayHost>| {
        let dir = scratch(name);
        let mut v = viewer_in(&dir);
        v.open_path(&deck_in(&dir, "분기 보고"));
        support::opened(&mut v);
        v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
        v.set_display_host(host);
        let mut h = framed_stepping(v, Language::Korean, (1600.0, 900.0), 0.25);
        settle(&mut h, |s| &s.viewer);
        h
    };
    let mut h = start("rules-b-displays-unread", Arc::new(Unread));
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::FromStart))
    );
    let sent = commands(&mut h, 3);
    assert_eq!(h.state().viewer.view(), View::Show);
    assert!(
        sent.contains(&egui::ViewportCommand::Fullscreen(true)),
        "the show fills the window's display: {sent:?}"
    );
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::SetMonitor(_))),
        "no monitor is named: {sent:?}"
    );
    // The presenter view of such a system stays in the window.
    h.state_mut().viewer.end_show();
    h.state_mut().viewer.set_view(View::Presenter);
    let sent = commands(&mut h, 3);
    assert_eq!(h.state().viewer.view(), View::Presenter);
    assert!(
        sent.contains(&egui::ViewportCommand::Fullscreen(false)),
        "the presenter view is in the window: {sent:?}"
    );

    let mut h = start("rules-b-displays-read", Arc::new(Two));
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::FromStart))
    );
    let sent = commands(&mut h, 3);
    assert!(
        sent.contains(&egui::ViewportCommand::SetMonitor(0)),
        "the presenter view goes to its monitor: {sent:?}"
    );
    assert_eq!(
        h.output().viewport_output.len(),
        1,
        "a harness that cannot open a window gets no viewport for the show"
    );
}
