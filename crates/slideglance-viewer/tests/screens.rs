//! The screens the command table draws, as kittest snapshots in the look with the UI fonts of
//! the app font set, in the notation of the platform the tests run on: the keyboard shortcuts
//! page in Korean and English (「뷰어 · 키보드」), the presenter view with its 「팁」 and the page
//! it opens; each bar's disabled buttons pressed to no effect; the page fitting in the pseudo
//! language, Korean and English; and the page's content column measured against viewer.md
//! 「정보 쪽」; the slide sorter's grid and the reading view's bar against viewer.md 「치수」 여러
//! 슬라이드 and 읽기용 보기, each at three widths. The
//! snapshots are written to `tests/snapshots/` for review; `UPDATE_SNAPSHOTS=1` writes them
//! anew.
#![cfg(not(target_arch = "wasm32"))]

use slideglance_panels::keys::VIEWER_SLIDE_POSITION;
use std::path::Path;
use std::sync::Arc;

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use slideglance_session::SlidesSession;
use support::common;

use egui::accesskit::Role;
use egui::os::OperatingSystem;
use egui::{Rect, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_doc::ENTRY;
use slideglance_doc::read_folder;
use slideglance_font::AppFonts;
use slideglance_panels::tokens::slides::{
    LIST_FIRST, LIST_HEADER_GAP, SORTER_GAP, SORTER_ROW, SORTER_TOP, SORTER_WIDTH,
};
use slideglance_viewer::View;
use slideglance_viewer::Viewer;
use slideglance_viewer::commands::{Command, STATUS_BAR, TOOLBAR, sheet};
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::keys::{VIEWER_COMMAND_SHORTCUTS__TIPS, VIEWER_SHORTCUTS_TITLE};
use slideglance_viewer::resources;
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_doc::Files;
use typecore_l10n::{Args, Language, Localizer};
use typecore_look::tokens::CONTENT_WIDTH;
use typecore_look::tokens::dark::{BAR_HEIGHT, BAR_MARGIN};
use typecore_look::tokens::list::SECTION_INSET;
use typecore_look::tokens::toolbar::TOOLBAR_HEIGHT;
use typecore_look::tokens::window::{TITLE_BAR_HEIGHT, WINDOW_BUTTONS_WIDTH};
use typecore_look::widgets::page::PAGE_MARGIN;
use typecore_session::Session;

/// The viewer over the canvas's test deck, or with nothing open when `deck` is false, in
/// `language`, its look applied with the app font
/// set's UI fonts on the first frame, in a window `width` by `height` points on the platform
/// the test runs on, so the keys are written as the sheet writes them there (macOS glyphs on
/// macOS).
fn harness(language: Language, width: f32, height: f32) -> Harness<'static, Viewer> {
    harness_over(true, language, width, height)
}

fn harness_over(
    deck: bool,
    language: Language,
    width: f32,
    height: f32,
) -> Harness<'static, Viewer> {
    let files = deck.then(test_deck);
    harness_of(files, language, width, height)
}

/// The canvas's test deck's files.
fn test_deck() -> Files {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    read_folder(&folder).unwrap()
}

/// The viewer over `files`, or with nothing open, as [`harness`] draws it.
fn harness_of(
    files: Option<Files>,
    language: Language,
    width: f32,
    height: f32,
) -> Harness<'static, Viewer> {
    let app: Arc<AppFonts> = common::app_fonts();
    let mut viewer = match files {
        Some(files) => Viewer::new(Session::view_files(files, ENTRY, Some(Arc::clone(&app)))),
        None => Viewer::default(),
    };
    viewer.set_language(language);
    // As the macOS app draws it, under the system's window buttons.
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    let mut ready = false;
    let mut harness = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(width, height))
        .build_ui_state(
            move |ui, v: &mut Viewer| {
                if !ready {
                    let language = v.language();
                    v.look_mut().set_fonts(ui.ctx(), &app, language);
                    v.look().apply(ui.ctx());
                    ready = true;
                }
                v.show(ui);
            },
            viewer,
        );
    harness.ctx.set_os(OperatingSystem::from_target_os());
    harness.run();
    harness
}

/// Opens the shortcuts page the way ⌘/ does.
fn open_sheet(h: &mut Harness<'static, Viewer>) {
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .run(&ctx, Command::Product(ViewerCommand::Shortcuts))
    );
    h.run();
    assert_eq!(h.state().page(), Some(Page::Shortcuts));
}

/// The outer margin egui_kittest's harness draws a ui inside.
const HARNESS_MARGIN: f32 = 8.0;

/// The slide sorter's grid stands as viewer.md 「치수」 여러 슬라이드 gives it, at a desktop, a
/// tablet and a narrow width: the previews 200 wide at every width, the first row 40 from the
/// workspace's top and a row 159 below the one before, as many in a row as leave at least 19
/// between them and at the ends, and the width left over shared alike by the two margins and
/// the gaps, so the grid stands centred; a short last row keeps the columns above it.
#[test]
fn the_sorter_grid_stands_centred_at_three_widths() {
    let workspace_top = TITLE_BAR_HEIGHT + TOOLBAR_HEIGHT;
    // The window's width, the previews in a row and the space each margin and gap gets, worked
    // out by hand from the rule for the workspace the harness leaves (16 narrower): at 1600
    // seven in a row with (1584 - 1400) / 8, at 834 three with (818 - 600) / 4, at 600 two with
    // (584 - 400) / 3, so the third slide starts a second row under the first column.
    for (width, columns, space) in [(1600.0, 7, 23.0), (834.0, 3, 54.5), (600.0, 2, 184.0 / 3.0)] {
        let mut h = harness(Language::Korean, width, 800.0);
        h.state_mut().set_view(View::Sorter);
        // The previews are drawn by the canvas's threads, whose landings wake frames.
        support::settle(&mut h, |v| v);
        // The harness draws the viewer inside an outer margin of its own (egui_kittest's
        // central panel frame, 8 on every side).
        let left = HARNESS_MARGIN;
        let top = HARNESS_MARGIN + workspace_top;
        let tiles: Vec<Rect> = h
            .query_all_by_role(Role::ListItem)
            .map(|n| n.rect())
            .collect();
        assert_eq!(tiles.len(), 3, "{width}");
        for (i, tile) in tiles.iter().enumerate() {
            let (row, column) = (i / columns, i % columns);
            let want = (
                left + space + (SORTER_WIDTH + space) * column as f32,
                top + SORTER_TOP + SORTER_ROW * row as f32,
                SORTER_WIDTH,
            );
            let got = (tile.left(), tile.top(), tile.width());
            assert!(
                (got.0 - want.0).abs() < 0.5 && (got.1 - want.1).abs() < 0.5 && got.2 == want.2,
                "preview {} at {width}: {got:?}, not {want:?}",
                i + 1
            );
        }
        // A full row leaves at its right end what it leaves at its left.
        let full = &tiles[..columns.min(tiles.len())];
        if full.len() == columns {
            let right = width - HARNESS_MARGIN - full[columns - 1].right();
            assert!((right - space).abs() < 0.5, "{width}: right margin {right}");
        }
        assert!(space >= SORTER_GAP, "{width}");
    }
}

/// The test deck in two sections, 「개요」 with its first slide and 「실적」 with the other two.
fn sectioned_deck() -> Files {
    let mut files = test_deck();
    let entry = files.get_mut(ENTRY).expect("the test deck's entry");
    let source = String::from_utf8(entry.clone()).unwrap();
    let sectioned = source
        .replace(
            "import { Presentation } from",
            "import { Presentation, Section } from",
        )
        .replace(
            "    <Words />\n    <Columns />\n    <Aside />",
            "    <Section name=\"개요\">\n      <Words />\n    </Section>\n    <Section name=\"실적\">\n      <Columns />\n      <Aside />\n    </Section>",
        );
    assert_ne!(sectioned, source, "the test deck's entry changed");
    *entry = sectioned.into_bytes();
    files
}

/// The slide list leaves room above its first preview (viewer.md 「치수」 슬라이드 목록 · 첫
/// 미리 보기): 41 below the workspace's top under a first section's header, which stands 6
/// below it, and 17 with no header; the header's gap to a later section's first preview is 11
/// as well.
#[test]
fn the_slide_list_leaves_room_above_its_first_preview() {
    let workspace_top = HARNESS_MARGIN + TITLE_BAR_HEIGHT + TOOLBAR_HEIGHT;
    let tiles = |h: &Harness<'static, Viewer>| -> Vec<Rect> {
        h.query_all_by_role(Role::ListItem)
            .map(|n| n.rect())
            .collect()
    };
    let mut h = harness_of(Some(sectioned_deck()), Language::Korean, 1600.0, 1000.0);
    support::settle(&mut h, |v| v);
    let header = h.get_by_label("개요").rect();
    let list = tiles(&h);
    assert_eq!(list.len(), 3, "{list:?}");
    assert_eq!(header.top(), workspace_top + SECTION_INSET, "{header:?}");
    assert_eq!(list[0].top(), workspace_top + LIST_FIRST, "{list:?}");
    let second = h.get_by_label("실적").rect();
    assert!(
        (list[1].top() - second.bottom() - LIST_HEADER_GAP).abs() < 0.01,
        "{second:?} {list:?}"
    );

    let mut h = harness(Language::Korean, 1600.0, 1000.0);
    support::settle(&mut h, |v| v);
    let list = tiles(&h);
    assert_eq!(list.len(), 3, "{list:?}");
    assert_eq!(
        list[0].top(),
        workspace_top + SECTION_INSET + LIST_HEADER_GAP,
        "{list:?}"
    );
}

/// The slide list and the sorter group the slides under their sections' headers (viewer.md
/// 「창 구성」 슬라이드 목록, 「치수」 여러 슬라이드 · 섹션 머리글): each section's header above
/// its slides, a section's first preview starting a row of its own in the sorter, and a press
/// on a header folding its slides away in both views.
#[test]
fn the_slide_list_and_the_sorter_fold_the_sections() {
    let mut h = harness_of(Some(sectioned_deck()), Language::Korean, 1600.0, 1000.0);
    support::settle(&mut h, |v| v);
    let headers = |h: &Harness<'static, Viewer>| -> Vec<(String, Rect)> {
        ["개요", "실적"]
            .iter()
            .filter_map(|name| {
                h.query_by_label(name)
                    .map(|n| ((*name).to_owned(), n.rect()))
            })
            .collect()
    };
    let tiles = |h: &Harness<'static, Viewer>| -> Vec<Rect> {
        h.query_all_by_role(Role::ListItem)
            .map(|n| n.rect())
            .collect()
    };
    // The slide list: 「개요」, slide 1, 「실적」, slides 2 and 3, one under the other.
    let shown = headers(&h);
    assert_eq!(shown.len(), 2, "{shown:?}");
    let list = tiles(&h);
    assert_eq!(list.len(), 3, "{list:?}");
    assert!(
        shown[0].1.bottom() <= list[0].top() + 0.5,
        "{shown:?} {list:?}"
    );
    assert!(
        list[0].bottom() <= shown[1].1.top() + 0.5,
        "{shown:?} {list:?}"
    );
    assert!(
        shown[1].1.bottom() <= list[1].top() + 0.5,
        "{shown:?} {list:?}"
    );
    // The sorter: 「실적」's first preview starts a row under 「개요」's, in the first column.
    // The sorter's previews are drawn by the canvas's threads, and each landing wakes a frame:
    // the harness waits until they have all landed rather than counting their frames.
    h.state_mut().set_view(View::Sorter);
    support::settle(&mut h, |v| v);
    let grid = tiles(&h);
    assert_eq!(grid.len(), 3, "{grid:?}");
    // 「개요」's header 6 below the workspace's top, its preview at the 40 the sorter keeps.
    let workspace_top = HARNESS_MARGIN + TITLE_BAR_HEIGHT + TOOLBAR_HEIGHT;
    let first = h.get_by_label("개요").rect();
    assert_eq!(first.top(), workspace_top + SECTION_INSET, "{first:?}");
    assert_eq!(grid[0].top(), workspace_top + SORTER_TOP, "{grid:?}");
    assert!(grid[1].top() > grid[0].bottom(), "{grid:?}");
    assert_eq!(grid[1].left(), grid[0].left(), "{grid:?}");
    assert_eq!(grid[2].top(), grid[1].top(), "{grid:?}");
    h.snapshot("sorter_sections");
    // Folding 「실적」 in the sorter folds it in the slide list too.
    h.get_by_label("실적").click();
    h.run();
    assert_eq!(tiles(&h).len(), 1, "the sorter folded 「실적」");
    h.state_mut().set_view(View::Normal);
    support::settle(&mut h, |v| v);
    assert_eq!(tiles(&h).len(), 1, "the slide list keeps 「실적」 folded");
    h.get_by_label("실적").click();
    support::settle(&mut h, |v| v);
    assert_eq!(tiles(&h).len(), 3, "a second press unfolds it");
}

/// The reading view's bar stands in the band under the slide as viewer.md 「치수」 읽기용 보기 ·
/// 읽기 막대 gives it, at a desktop, a tablet and a narrow window: 34 high at the window's
/// bottom, 「이전」 12 from the left end and 「쇼 마침」 12 from the right end, and 「이전」,
/// 「슬라이드 1/3」, 「다음」 and 「쇼 마침」 all on the bar's centre line.
#[test]
fn the_reading_bar_stands_on_one_centre_line_at_three_widths() {
    let l10n = Localizer::new(Language::Korean, &resources());
    let previous = l10n
        .text(Command::Product(ViewerCommand::Previous).spec().label)
        .to_string();
    let next = l10n
        .text(Command::Product(ViewerCommand::Next).spec().label)
        .to_string();
    let end = l10n
        .text(Command::Product(ViewerCommand::EndShow).spec().label)
        .to_string();
    let position = l10n
        .text_with(
            VIEWER_SLIDE_POSITION,
            &Args::new().number("number", 1.0).number("count", 3.0),
        )
        .to_string();
    for (width, height) in [(1600.0, 1000.0), (1024.0, 768.0), (600.0, 600.0)] {
        let mut h = harness(Language::Korean, width, height);
        h.state_mut().set_view(View::Reading);
        // The slide is drawn by the canvas's threads, as the show draws a slide at rest.
        support::settle(&mut h, |v| v);
        let bottom = height - HARNESS_MARGIN;
        let middle = bottom - BAR_HEIGHT / 2.0;
        let rect = |label: &str| h.get_by_label(label).rect();
        let parts = [&previous, &position, &next, &end].map(|l| (l.clone(), rect(l)));
        // Within a pixel of the bar's centre (egui rounds each part to whole pixels), and every
        // part on the same line as the others.
        let first = parts[0].1.center().y;
        for (label, part) in &parts {
            assert!(
                (part.center().y - middle).abs() <= 1.0 && (part.center().y - first).abs() <= 0.5,
                "{width}: 「{label}」 centred at {}, the bar's centre is {middle}: {parts:?}",
                part.center().y
            );
            assert!(
                part.top() >= bottom - BAR_HEIGHT,
                "{width}: 「{label}」 {part:?}"
            );
        }
        let margin = f32::from(BAR_MARGIN);
        assert_eq!(
            parts[0].1.left(),
            HARNESS_MARGIN + margin,
            "{width}: 「이전」"
        );
        assert_eq!(
            parts[3].1.right(),
            width - HARNESS_MARGIN - margin,
            "{width}: 「쇼 마침」"
        );
        if width == 1600.0 {
            h.snapshot("reading_bar");
        }
    }
}

#[test]
fn the_shortcuts_page_in_korean_snapshot() {
    let mut h = harness(Language::Korean, 1600.0, 1000.0);
    open_sheet(&mut h);
    h.snapshot("shortcuts_ko");
}

#[test]
fn the_shortcuts_page_in_english_snapshot() {
    let mut h = harness(Language::English, 1600.0, 1000.0);
    open_sheet(&mut h);
    h.snapshot("shortcuts_en");
}

/// The presenter view with 「팁」 among its top tools, and the page 「팁」 opens over it.
#[test]
fn the_presenter_tips_snapshot() {
    let mut h = harness(Language::Korean, 1600.0, 1000.0);
    // The time of day the mockup's frames show, 오후 2:40, not the clock's.
    h.state_mut().set_time_of_day(|| Some(14 * 3600 + 40 * 60));
    // The slides are drawn by the canvas's threads, as the show draws a slide at rest; the
    // view is opened again over the pictures they drew, its clock at the start.
    h.state_mut().set_view(View::Presenter);
    support::settle(&mut h, |v| v);
    h.state_mut().end_show();
    h.state_mut().set_view(View::Presenter);
    h.run();
    // The timer at zero, whatever number of frames the run took.
    let ctx = h.ctx.clone();
    h.state_mut()
        .run(&ctx, Command::Product(ViewerCommand::RestartTimer));
    h.step();
    h.snapshot("presenter_tips");
    let tips = Localizer::new(Language::Korean, &resources())
        .text(VIEWER_COMMAND_SHORTCUTS__TIPS)
        .to_string();
    h.get_by_label(&tips).click();
    h.run();
    assert_eq!(h.state().page(), Some(Page::Shortcuts));
    assert_eq!(
        h.state().view(),
        View::Presenter,
        "the show runs on under the page"
    );
    h.snapshot("presenter_tips_open");
}

/// The page's content column is at most [`CONTENT_WIDTH`] wide and centred in the window, and
/// every row of the sheet stands inside it; a window narrower than the column and its margins
/// gives the column what is left inside [`PAGE_MARGIN`] (viewer.md 「정보 쪽」). The column is
/// read where the title starts; the harness may set the page in by a margin of its own on both
/// sides, which keeps it centred.
#[test]
fn the_shortcuts_page_keeps_its_content_width() {
    for width in [1600.0_f32, 900.0] {
        let mut h = harness(Language::Korean, width, 1000.0);
        open_sheet(&mut h);
        let l10n = Localizer::new(Language::Korean, &resources());
        let title = l10n.text(VIEWER_SHORTCUTS_TITLE).to_string();
        // The title is the topmost text of that name; the sheet's row of the same command
        // stands below it.
        let at = h
            .query_all_by_label(&title)
            .map(|n| n.rect())
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .unwrap();
        let (left, right) = (at.left(), width - at.left());
        let column = right - left;
        match width - 2.0 * f32::from(PAGE_MARGIN.left) > CONTENT_WIDTH + 16.0 {
            true => assert!(
                (column - CONTENT_WIDTH).abs() < 0.5,
                "{width}: the column is {column} wide"
            ),
            false => assert!(
                column < CONTENT_WIDTH && left >= f32::from(PAGE_MARGIN.left),
                "{width}: the column {left}..{right} keeps its margins"
            ),
        }
        for (_, rows) in sheet() {
            for command in rows {
                let name = l10n.text(command.spec().label).to_string();
                // The title bar's 「열기」 above the page is not one of its rows.
                let rows = h
                    .query_all_by_label(&name)
                    .filter(|n| n.rect().top() >= TITLE_BAR_HEIGHT);
                for node in rows {
                    let r = node.rect();
                    assert!(
                        r.left() >= left - 0.5 && r.right() <= right + 0.5,
                        "{width}: {name} at {r:?} outside {left}..{right}"
                    );
                }
            }
        }
    }
}

/// What the viewer shows and holds, to compare before and after a press that must do nothing.
fn state(v: &mut Viewer) -> String {
    let pdf = v.take_pdf().is_some();
    let open = v.take_open_request();
    format!(
        "{:?} {} {:?} {:?} {:?} {pdf} {open}",
        v.view(),
        v.slide(),
        v.showing(),
        v.canvas().zoom,
        v.page()
    )
}

/// Every disabled button of the bars, pressed where it is drawn, does nothing: the toolbar
/// with nothing open (the start page's status bar holds no command) and both bars over the
/// test deck, where the commands the viewer does not carry are still disabled.
#[test]
fn a_disabled_button_does_nothing() {
    for (deck, bars) in [(false, &[TOOLBAR][..]), (true, &[TOOLBAR, STATUS_BAR][..])] {
        let mut h = harness_over(deck, Language::English, 1280.0, 800.0);
        let l10n = Localizer::new(Language::English, &resources());
        for slot in bars.iter().flat_map(|b| b.iter()) {
            let Some((command, label)) = slot.command() else {
                continue;
            };
            // 「메모」 is not drawn at all for a presentation without comments.
            if h.state().enabled(command) || command == Command::Product(ViewerCommand::Comments) {
                continue;
            }
            let name = l10n.text(label.unwrap_or(command.spec().label)).to_string();
            let before = state(h.state_mut());
            let buttons = h.query_all_by_label(&name).collect::<Vec<_>>();
            assert!(!buttons.is_empty(), "{command:?} drawn");
            for button in buttons {
                button.click();
            }
            h.run();
            assert_eq!(state(h.state_mut()), before, "{command:?}");
        }
    }
}

/// The shortcuts page fits in every language, in the largest window and the smallest the
/// viewer opens: no text cut, out of its clip, off the screen or over another. A page taller
/// than the window scrolls; the window is as tall as the page there, so the scroll area's fold
/// cuts no row.
#[test]
fn the_shortcuts_page_fits_in_every_language() {
    pseudo::every_language(|language| {
        for (width, height) in [(1280.0, 800.0), (800.0, 1000.0)] {
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height));
            let mut h = harness(language, width, height);
            open_sheet(&mut h);
            pseudo::assert_fits_scrolled(h.output(), screen, &format!("{language:?}, {width}"));
        }
    });
}
