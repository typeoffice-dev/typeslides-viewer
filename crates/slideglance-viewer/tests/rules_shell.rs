//! The window shell's rules (viewer.md 「창 구성」): the status bar's cells stand one size on its
//! centre line at every height, the bar draws no diagnostic count, the toolbar's narrow-window
//! steps name what they hide in a tooltip and keep 「열기」 and 「설정」 in the row.

mod support;

use egui::{Pos2, Rect, Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::resources;
use support::{Framed, KITTEST_MARGIN, deck_in, framed, scratch, settle, status_right, viewer_in};
use typecore_commands::CoreCommand;
use typecore_l10n::{Language, Localizer};
use typecore_look::form::{InputKind, StatusBarSize};
use typecore_look::keys::LOOK_TOOLBAR_MORE;
use typecore_look::tokens::toolbar::TOOLBAR_HEIGHT;
use typecore_look::tokens::window::{TITLE_BAR_HEIGHT, WINDOW_BUTTONS_WIDTH};

fn l10n() -> Localizer {
    Localizer::new(Language::Korean, &resources())
}

/// A window of `size` drawing the test deck, the status bar `height` high.
fn window(name: &str, size: (f32, f32), height: StatusBarSize) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut viewer = viewer_in(&dir);
    viewer.change_settings(|s| s.status_bar = height);
    viewer.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    let mut h = framed(viewer, Language::Korean, size);
    settle(&mut h, |s| &s.viewer);
    h
}

fn screen(size: (f32, f32)) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1))
}

/// The status bar of a `size` window whose bar is `height` high.
fn bar_of(size: (f32, f32), height: f32) -> Rect {
    let inside = screen(size).shrink(KITTEST_MARGIN);
    Rect::from_min_max(pos2(inside.left(), inside.bottom() - height), inside.max)
}

/// The status bar's cells and buttons stand on the bar's centre line and keep one size however
/// high the setting makes the bar.
#[test]
fn the_status_bar_cells_keep_their_size_on_the_centre_line_at_every_height() {
    let size = (1296.0, 816.0);
    let mut sizes: Vec<Vec<(String, egui::Vec2)>> = Vec::new();
    for height in StatusBarSize::ALL {
        let h = window(&format!("rules-shell-bar-{height:?}"), size, height);
        let bar = h.state().viewer.form().metrics().status_height;
        assert_eq!(bar, height.height(InputKind::Pointer), "{height:?}");
        let area = bar_of(size, bar);
        let cells: Vec<(String, Rect)> = status_right(&h, Language::Korean, true, screen(size))
            .into_iter()
            .filter_map(|(name, rect)| rect.map(|r| (name, r)))
            .filter(|(_, r)| area.contains(r.center()))
            .collect();
        assert!(cells.len() >= 6, "{height:?}: the cells {cells:?}");
        for (name, rect) in &cells {
            assert!(
                (rect.center().y - area.center().y).abs() <= 1.0,
                "{height:?}: {name} stands at {} against the centre {}",
                rect.center().y,
                area.center().y
            );
        }
        sizes.push(cells.iter().map(|(n, r)| (n.clone(), r.size())).collect());
    }
    for pair in sizes.windows(2) {
        assert_eq!(pair[0].len(), pair[1].len(), "{pair:?}");
        for ((name, a), (_, b)) in pair[0].iter().zip(&pair[1]) {
            assert!(
                (a.x - b.x).abs() <= 0.5 && (a.y - b.y).abs() <= 0.5,
                "{name} is {a:?} at one height and {b:?} at another"
            );
        }
    }
}

/// The status bar carries no count of diagnostics (「오류 0」 · 「경고 3」), with a presentation
/// that builds and with a PPTX file one of whose slides cannot be drawn.
#[test]
fn the_status_bar_draws_no_diagnostic_count() {
    let size = (1296.0, 816.0);
    let dir = scratch("rules-shell-no-count");
    let file = support::pptx_in(&dir, "분기 보고.pptx");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&file);
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    let mut h = framed(viewer, Language::Korean, size);
    settle(&mut h, |s| &s.viewer);
    let area = bar_of(size, h.state().viewer.form().metrics().status_height);
    for word in ["오류", "경고"] {
        for node in h.query_all_by_label_contains(word) {
            let name = node.accesskit_node().label().unwrap_or_default().to_owned();
            assert!(
                !area.contains(node.rect().center()),
                "the status bar draws {name:?}"
            );
        }
    }
}

/// The toolbar's band in a `width` window.
fn toolbar_band(width: f32) -> Rect {
    Rect::from_min_size(
        pos2(KITTEST_MARGIN, KITTEST_MARGIN + TITLE_BAR_HEIGHT),
        vec2(width - 2.0 * KITTEST_MARGIN, TOOLBAR_HEIGHT),
    )
}

fn label_of(command: Command) -> String {
    l10n().text(command.spec().label).as_str().to_owned()
}

/// Where the toolbar band holds a button named `name`.
fn in_toolbar(h: &Harness<'static, Framed>, name: &str, width: f32) -> Option<Rect> {
    let band = toolbar_band(width);
    h.query_all_by_label(name)
        .find(|n| band.contains(n.rect().center()) && n.accesskit_node().role() == Role::Button)
        .map(|n| n.rect())
}

/// Presses 「더 보기」.
fn open_more(h: &mut Harness<'static, Framed>, width: f32) {
    let more = l10n().text(LOOK_TOOLBAR_MORE).as_str().to_owned();
    let band = toolbar_band(width);
    h.query_all_by_label(&more)
        .find(|n| band.contains(n.rect().center()))
        .expect("the toolbar has 「더 보기」")
        .click();
    h.run();
}

/// 「열기」 and 「설정」 stay in the toolbar's row at every window width, and the 「더 보기」
/// menu, open in the narrowest window, lists neither: the nodes of both names stay as many as
/// before the menu opened, while it lists the buttons that gave way.
#[test]
fn open_and_settings_stay_in_the_toolbar_and_never_move_into_more() {
    let open = label_of(Command::Core(CoreCommand::Open));
    let settings = label_of(Command::Core(CoreCommand::Options));
    let reading = label_of(Command::Product(ViewerCommand::Reading));
    let mut h = window(
        "rules-shell-pinned",
        (1280.0, 800.0),
        StatusBarSize::Standard,
    );
    let mut width = 1280.0;
    while width >= 300.0 {
        h.set_size(vec2(width, 800.0));
        settle(&mut h, |s| &s.viewer);
        assert!(
            in_toolbar(&h, &open, width).is_some(),
            "「열기」 at {width}"
        );
        assert!(
            in_toolbar(&h, &settings, width).is_some(),
            "「설정」 at {width}"
        );
        width -= 20.0;
    }
    let narrow = 300.0;
    let count = |h: &Harness<'static, Framed>, name: &str| h.query_all_by_label(name).count();
    let before = [count(&h, &open), count(&h, &settings), count(&h, &reading)];
    assert_eq!(
        in_toolbar(&h, &reading, narrow),
        None,
        "「읽기용 보기」 gave way"
    );
    open_more(&mut h, narrow);
    assert_eq!(count(&h, &open), before[0], "「더 보기」 lists 「열기」");
    assert_eq!(
        count(&h, &settings),
        before[1],
        "「더 보기」 lists 「설정」"
    );
    assert!(
        count(&h, &reading) > before[2],
        "the open 「더 보기」 lists 「읽기용 보기」, which gave way"
    );
}

/// Where the pointer rests on a node, long enough for a tooltip to open.
fn rest_on(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.hover_at(at);
    for _ in 0..12 {
        h.step();
    }
}

/// A button that gave up its name in a narrow window says it in its tooltip.
#[test]
fn a_toolbar_button_without_its_name_says_it_in_its_tooltip() {
    let name = label_of(Command::Product(ViewerCommand::FromStart));
    let mut h = window(
        "rules-shell-tooltip",
        (1280.0, 800.0),
        StatusBarSize::Standard,
    );
    let named = in_toolbar(&h, &name, 1280.0).expect("the toolbar has the button");
    assert!(named.width() > TOOLBAR_HEIGHT, "it shows its name at first");
    let mut width = 1280.0;
    let at = loop {
        h.set_size(vec2(width, 800.0));
        settle(&mut h, |s| &s.viewer);
        let rect = in_toolbar(&h, &name, width).expect("the toolbar has the button");
        if rect.width() <= TOOLBAR_HEIGHT {
            break rect.center();
        }
        width -= 10.0;
        assert!(width >= 300.0, "the button never loses its name");
    };
    assert_eq!(
        h.query_all_by_label(&name).count(),
        1,
        "no tooltip before the pointer rests"
    );
    rest_on(&mut h, at);
    assert_eq!(
        h.query_all_by_label(&name).count(),
        2,
        "the icon button and its tooltip carry the name"
    );
}
