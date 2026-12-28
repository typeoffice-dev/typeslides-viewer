//! The window shell's frames of the mockup's 「뷰어」 group, each drawn by the viewer with the
//! title bar the macOS app draws under the system's window buttons, and kept as a snapshot under
//! `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 기본」 | `shell_normal` |
//! | 「뷰어 · 어둡게 · 기본」 | `shell_normal_dark` |
//! | 「뷰어 · 좁은 창 · 찾기 칸 줄임」 | `shell_find_narrow` |
//! | 「뷰어 · 좁은 창 · 찾기 단추」 | `shell_find_button` |
//! | 「뷰어 · 좁은 창 · 더 보기」 | `shell_more` |
//! | 「뷰어 · 읽기용 보기」 | `shell_reading` |
//! | 「뷰어 · 슬라이드를 그리는 중」 | `shell_drawing` |
//!
//! The narrow-window frames are drawn at the widest window that shows their stage, found by
//! narrowing the window from the widest down ([`stage_widths`]); the same test holds the stages
//! in their order (viewer.md 「창 구성」 좁은 창). The title bar's 「열기」, its drag and its double
//! click, the find field's popup and the 「더 보기」 menu are driven as a user drives them.

use crate::support;
use typecore_look::fit as pseudo;

use std::array;
use std::path::Path;
use std::thread::current;
use typecore_panels::keys::PANELS_STATUS_LANGUAGE;
use typeslides_panels::keys::VIEWER_NOTES_PANE_NAME;

use egui::{
    Event, Key, Modifiers, PointerButton, Rect, Role, Theme, ViewportCommand, ViewportId, pos2,
    vec2,
};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use support::{KITTEST_MARGIN, common, deck_in, scratch, status_bar, status_right, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::keys::APP_TITLE_READ_ONLY;
use typecore_app::opening::OpeningCore;
use typecore_commands::CoreCommand;
use typecore_l10n::{Args, Language, Localizer};
use typecore_look::palette::{DARK, LIGHT};
use typecore_look::tokens::dark::{TITLE_GAP, TITLE_HEIGHT};
use typecore_look::tokens::toolbar::TOOLBAR_HEIGHT;
use typecore_look::tokens::window::{TITLE_BAR_HEIGHT, WINDOW_BUTTONS_WIDTH};
use typeslides_viewer::commands::{ViewerCommand, ViewerCommands};
use typeslides_viewer::keys::{
    VIEWER_COMMAND_FIND, VIEWER_COMMAND_OPEN, VIEWER_FIND_NONE, VIEWER_READING_TITLE,
    VIEWER_WINDOW_TITLE,
};
use typeslides_viewer::{View, Viewer, resources};

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The windows the fit run draws each frame in: the largest, a laptop and the smallest the
/// viewer opens.
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

/// The narrowest window [`stage_widths`] draws: past every stage in every language.
const NARROWEST: f32 = 300.0;

struct State {
    viewer: Viewer,
    ready: bool,
}

/// The viewer of `dir`'s app data over the canvas's test deck opened from the folder 「분기 보고」,
/// drawing the title bar under the macOS window buttons.
fn deck_viewer(dir: &Path) -> Viewer {
    let mut viewer = viewer_in(dir);
    viewer.open_path(&deck_in(dir, "분기 보고"));
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer
}

/// `viewer` drawn in `language` in a window of `size`, its look applied with the app font set
/// as the apps apply it.
fn harness_in(viewer: Viewer, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    harness_stepping(viewer, language, size, Harness::builder())
}

/// [`harness_in`] from `builder`.
fn harness_stepping(
    mut viewer: Viewer,
    language: Language,
    size: (f32, f32),
    builder: HarnessBuilder<State>,
) -> Harness<'static, State> {
    viewer.set_language(language);
    let mut harness = builder
        .with_size(vec2(size.0, size.1))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let language = s.viewer.language();
                    s.viewer
                        .look_mut()
                        .set_fonts(ui.ctx(), &common::app_fonts(), language);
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
    harness.run();
    harness
}

fn text(language: Language, key: typecore_l10n::Key) -> String {
    Localizer::new(language, &resources())
        .text(key)
        .as_str()
        .to_owned()
}

/// The band of the toolbar in a window `width` wide, inside the harness's margin.
fn toolbar_band(width: f32) -> Rect {
    Rect::from_min_size(
        pos2(KITTEST_MARGIN, KITTEST_MARGIN + TITLE_BAR_HEIGHT),
        vec2(width - 2.0 * KITTEST_MARGIN, TOOLBAR_HEIGHT),
    )
}

/// Where the find field's text stands in the toolbar of `h`, a window `width` wide.
fn find_field(h: &Harness<'_, State>, language: Language, width: f32) -> Option<Rect> {
    let band = toolbar_band(width);
    h.query_all_by_label(&text(language, VIEWER_COMMAND_FIND))
        .filter(|n| band.contains(n.rect().center()))
        .find(|n| n.accesskit_node().role() == Role::TextInput)
        .map(|n| n.rect())
}

/// A stage of the narrow-window steps (viewer.md 「창 구성」 좁은 창).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    /// Every button with its name.
    Names,
    /// Some buttons as their icons alone.
    Icons,
    /// The find field narrower than its width.
    FindNarrow,
    /// The find field as its icon button.
    FindButton,
    /// Buttons in 「더 보기」.
    More,
}

/// The stage the toolbar of `h` stands at in a window `width` wide, its find field `full_field`
/// wide at the widest window.
fn stage(h: &Harness<'_, State>, language: Language, width: f32, full_field: f32) -> Stage {
    let band = toolbar_band(width);
    let in_bar = |rect: Rect| band.contains(rect.center());
    let more = Localizer::new(language, &resources())
        .text(typecore_look::keys::LOOK_TOOLBAR_MORE)
        .as_str()
        .to_owned();
    if h.query_all_by_label(&more).any(|n| in_bar(n.rect())) {
        return Stage::More;
    }
    let find = text(language, VIEWER_COMMAND_FIND);
    let mut field = None;
    let mut button = false;
    for node in h.query_all_by_label(&find).filter(|n| in_bar(n.rect())) {
        match node.accesskit_node().role() {
            Role::TextInput => field = Some(node.rect()),
            Role::Button => button = true,
            _ => {}
        }
    }
    if button {
        return Stage::FindButton;
    }
    if field.is_some_and(|r| r.width() < full_field - 0.5) {
        return Stage::FindNarrow;
    }
    // 「처음부터」 shows its name while it is wider than an icon button.
    let from_start = text(
        language,
        typeslides_viewer::commands::Command::Product(ViewerCommand::FromStart)
            .spec()
            .label,
    );
    let named = h
        .query_all_by_label(&from_start)
        .filter(|n| in_bar(n.rect()))
        .any(|n| n.rect().width() > TOOLBAR_HEIGHT);
    match named {
        true => Stage::Names,
        false => Stage::Icons,
    }
}

/// The widest window, every 10 points from the mockup's down to [`NARROWEST`], at which each
/// stage first shows in `language`; the stages show in their order as the window narrows.
fn stage_widths(language: Language) -> Vec<(Stage, f32)> {
    // Each test that measures the stages measures them in a folder of its own.
    let thread = current();
    let test = thread.name().and_then(|n| n.rsplit("::").next());
    let test = test.unwrap_or("main");
    let dir = scratch(&format!("shell-stages-{language:?}-{test}"));
    let mut found: Vec<(Stage, f32)> = Vec::new();
    let mut width = WINDOW.0;
    let mut h = harness_in(deck_viewer(&dir), language, WINDOW);
    let full_field = find_field(&h, language, WINDOW.0)
        .expect("the widest window shows the find field")
        .width();
    while width >= NARROWEST {
        h.set_size(vec2(width, WINDOW.1));
        // The slides of the new width are drawn ahead; the toolbar is read once they landed.
        support::settle(&mut h, |s| &s.viewer);
        let at = stage(&h, language, width, full_field);
        if let Some((last, _)) = found.last() {
            assert!(
                at >= *last,
                "{language:?}: the toolbar went back from {last:?} to {at:?} at {width}"
            );
        }
        if found.last().is_none_or(|(last, _)| *last != at) {
            found.push((at, width));
        }
        width -= 10.0;
    }
    found
}

fn width_of(stages: &[(Stage, f32)], stage: Stage) -> f32 {
    stages
        .iter()
        .find(|(s, _)| *s == stage)
        .map(|(_, w)| *w)
        .unwrap_or_else(|| panic!("the toolbar never reaches {stage:?}: {stages:?}"))
}

/// The toolbar steps through every stage in its order in Korean and English. The pseudo
/// language's find hint is longer than the narrowed field holds, so its field turns into the icon
/// button at once rather than cut its hint.
#[test]
fn the_toolbar_steps_through_the_narrow_window_stages_in_their_order() {
    for language in pseudo::LANGUAGES {
        let stages = stage_widths(language);
        let order: Vec<Stage> = stages.iter().map(|(s, _)| *s).collect();
        let expected: &[Stage] = match language {
            Language::Pseudo => &[Stage::Names, Stage::Icons, Stage::FindButton, Stage::More],
            Language::Korean | Language::English => &[
                Stage::Names,
                Stage::Icons,
                Stage::FindNarrow,
                Stage::FindButton,
                Stage::More,
            ],
        };
        assert_eq!(order, expected, "{language:?}: {stages:?}");
    }
}

#[test]
fn normal_snapshot() {
    let dir = scratch("shell-normal");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&support::frame_deck(&dir, "분기 보고"));
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer.go_to(2);
    let mut h = harness_in(
        viewer,
        Language::Korean,
        support::board::window("뷰어 · 기본"),
    );
    support::settle(&mut h, |s| &s.viewer);
    support::board::hold(&mut h, "뷰어 · 기본", &support::board::Options::new());
    h.snapshot("shell_normal");
}

/// The normal view in the dark theme the system draws: the chrome in the dark palette, the
/// slide as authored.
#[test]
fn normal_dark_snapshot() {
    let dir = scratch("shell-normal-dark");
    let v = deck_viewer(&dir);
    let mut h = harness_in(v, Language::Korean, WINDOW);
    h.input_mut().system_theme = Some(Theme::Dark);
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(h.ctx.theme(), Theme::Dark);
    h.snapshot("shell_normal_dark");
}

/// The notes pane draws its words in the theme's notes ink, whatever colour the notes state,
/// in both themes. A text pixel is the pane's background covered in part by the ink: it lies
/// on the line from the background to the ink, at the share of the pixel the glyphs cover.
/// Every pixel off the background lies on that line, and the most covered reaches the ink
/// within the coverage the UI face's stems leave at the pane's size.
#[test]
fn notes_words_are_drawn_in_the_themes_notes_ink() {
    for (theme, palette) in [(Theme::Light, &LIGHT), (Theme::Dark, &DARK)] {
        let dir = scratch(&format!("shell-notes-ink-{theme:?}"));
        let v = deck_viewer(&dir);
        let mut h = harness_in(v, Language::Korean, WINDOW);
        h.input_mut().system_theme = Some(theme);
        support::settle(&mut h, |s| &s.viewer);
        assert_eq!(h.ctx.theme(), theme);
        let name = text(Language::Korean, VIEWER_NOTES_PANE_NAME);
        let pane = h.get_by_label(&name).rect();
        let image = h.render().expect("the frame renders");
        let pixels: Vec<[f64; 3]> = (pane.top() as u32 + 2..pane.bottom() as u32 - 2)
            .flat_map(|y| (pane.left() as u32 + 2..pane.right() as u32 - 2).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = image.get_pixel(x, y).0;
                [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]
            })
            .collect();
        let background = pixels[0];
        let ink = palette.notes_ink;
        let ink = [f64::from(ink.r()), f64::from(ink.g()), f64::from(ink.b())];
        let span: [f64; 3] = array::from_fn(|i| ink[i] - background[i]);
        let length = span.iter().map(|d| d * d).sum::<f64>();
        assert!(
            length > 0.0,
            "{theme:?}: the ink differs from the background"
        );
        // The share of the ink in `p`, and how far `p` stands off the line to the ink.
        let along = |p: &[f64; 3]| {
            let share = (0..3)
                .map(|i| (p[i] - background[i]) * span[i])
                .sum::<f64>()
                / length;
            let off = (0..3)
                .map(|i| (p[i] - (background[i] + share * span[i])).abs())
                .fold(0.0, f64::max);
            (share, off)
        };
        let mut most: f64 = 0.0;
        for p in &pixels {
            let (share, off) = along(p);
            // A step of rounding per channel where the coverage is blended; no pixel goes
            // past the ink.
            assert!(
                off <= 3.0 && share <= 1.0 + 3.0 / length.sqrt(),
                "{theme:?}: pixel {p:?} is no share of the ink {ink:?} over {background:?}"
            );
            most = most.max(share);
        }
        // The UI face's stems cover no pixel whole at the pane's size: the darkest core
        // keeps a few steps of the background.
        assert!(
            most >= 0.95,
            "{theme:?}: the words reach {most:.3} of the ink {ink:?} over {background:?}"
        );
    }
}

#[test]
fn find_narrow_snapshot() {
    let frame = "뷰어 · 좁은 창 · 찾기 칸 줄임";
    let width = width_of(&stage_widths(Language::Korean), Stage::FindNarrow);
    assert_eq!(
        width,
        support::board::window(frame).0,
        "the frame is drawn at the stage's width"
    );
    let dir = scratch("shell-find-narrow");
    let mut h = harness_in(
        deck_viewer(&dir),
        Language::Korean,
        support::board::window(frame),
    );
    support::settle(&mut h, |s| &s.viewer);
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("shell_find_narrow");
}

/// The find field as its icon button, its popup open under it with a query typed.
#[test]
fn find_button_snapshot() {
    let frame = "뷰어 · 좁은 창 · 찾기 단추";
    let width = width_of(&stage_widths(Language::Korean), Stage::FindButton);
    assert_eq!(
        width,
        support::board::window(frame).0,
        "the frame is drawn at the stage's width"
    );
    let dir = scratch("shell-find-button");
    let mut h = harness_in(
        deck_viewer(&dir),
        Language::Korean,
        support::board::window(frame),
    );
    open_find_popup(&mut h, Language::Korean, width);
    support::settle(&mut h, |s| &s.viewer);
    // The frame types an example query and shows its count.
    let options = support::board::Options::new().ignore(&["매출", "1/3"]);
    support::board::hold(&mut h, frame, &options);
    h.snapshot("shell_find_button");
}

/// The 「더 보기」 menu open at the widest window that has one.
#[test]
fn more_snapshot() {
    let frame = "뷰어 · 좁은 창 · 더 보기";
    let width = width_of(&stage_widths(Language::Korean), Stage::More);
    assert_eq!(
        width,
        support::board::window(frame).0,
        "the frame is drawn at the stage's width"
    );
    let dir = scratch("shell-more");
    let mut h = harness_in(
        deck_viewer(&dir),
        Language::Korean,
        support::board::window(frame),
    );
    open_more(&mut h, Language::Korean, width);
    support::settle(&mut h, |s| &s.viewer);
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("shell_more");
}

/// Presses the find field's icon button in the toolbar.
fn open_find_popup(h: &mut Harness<'static, State>, language: Language, width: f32) {
    let band = toolbar_band(width);
    let find = text(language, VIEWER_COMMAND_FIND);
    h.query_all_by_label(&find)
        .find(|n| band.contains(n.rect().center()) && n.accesskit_node().role() == Role::Button)
        .expect("the find field is an icon button")
        .click();
    h.run();
}

/// Presses 「더 보기」 in the toolbar.
fn open_more(h: &mut Harness<'static, State>, language: Language, width: f32) {
    let band = toolbar_band(width);
    let more = Localizer::new(language, &resources())
        .text(typecore_look::keys::LOOK_TOOLBAR_MORE)
        .as_str()
        .to_owned();
    h.query_all_by_label(&more)
        .find(|n| band.contains(n.rect().center()))
        .expect("the toolbar has 「더 보기」")
        .click();
    h.run();
}

/// The find field in its popup takes a query: Return finds it, the popup stays open with the
/// count, and Escape closes it.
#[test]
fn the_find_popup_finds_on_return_and_closes_on_escape() {
    let width = width_of(&stage_widths(Language::Korean), Stage::FindButton);
    let dir = scratch("shell-find-popup");
    let mut h = harness_in(deck_viewer(&dir), Language::Korean, (width, WINDOW.1));
    let find = text(Language::Korean, VIEWER_COMMAND_FIND);
    let field = |h: &Harness<'static, State>| {
        h.query_all_by_label(&find)
            .any(|n| n.accesskit_node().role() == Role::TextInput)
    };
    assert!(!field(&h), "the popup is closed until pressed");
    open_find_popup(&mut h, Language::Korean, width);
    assert!(field(&h), "the button opens the field");
    h.query_all_by_label(&find)
        .find(|n| n.accesskit_node().role() == Role::TextInput)
        .expect("the field")
        .focus();
    h.run();
    h.get_by_role(Role::TextInput).type_text("Sales");
    h.run();
    assert!(
        h.state().viewer.hits().0.is_empty(),
        "typing alone finds nothing"
    );
    h.key_press(Key::Enter);
    h.run();
    assert!(!h.state().viewer.hits().0.is_empty(), "Return finds");
    assert!(field(&h), "the popup stays open with its count");
    h.key_press(Key::Escape);
    h.run();
    assert!(!field(&h), "Escape closes the popup");
}

/// A text typed after a search is searched on Return, not taken for the next hit of the text
/// searched before.
#[test]
fn return_searches_the_text_typed_after_a_search() {
    let dir = scratch("shell-find-again");
    let mut h = harness_in(deck_viewer(&dir), Language::Korean, WINDOW);
    let find = text(Language::Korean, VIEWER_COMMAND_FIND);
    h.query_all_by_label(&find)
        .find(|n| n.accesskit_node().role() == Role::TextInput)
        .expect("the field")
        .focus();
    h.run();
    h.get_by_role(Role::TextInput).type_text("Sales");
    h.key_press(Key::Enter);
    h.run();
    assert!(
        !h.state().viewer.hits().0.is_empty(),
        "Return finds 「Sales」"
    );
    h.get_by_role(Role::TextInput).type_text("zzz");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert!(
        h.state().viewer.hits().0.is_empty(),
        "「Saleszzz」 is searched, not stepped through as the hits of 「Sales」"
    );
    h.get_by_label(&text(Language::Korean, VIEWER_FIND_NONE));
}

/// ⌘F opens the popup of a find field shown as its icon button and gives it the keyboard.
#[test]
fn find_opens_the_popup_of_a_find_button() {
    let width = width_of(&stage_widths(Language::Korean), Stage::FindButton);
    let dir = scratch("shell-find-command");
    let mut h = harness_in(deck_viewer(&dir), Language::Korean, (width, WINDOW.1));
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(
        &ctx,
        typeslides_viewer::commands::Command::Core(CoreCommand::Find)
    ));
    h.run();
    let input = h.get_by_role(Role::TextInput);
    assert!(input.is_focused(), "the field takes the keyboard");
}

/// A command picked in 「더 보기」 runs through the command table: here the view it moved there.
#[test]
fn a_command_picked_in_more_runs() {
    let stages = stage_widths(Language::Korean);
    let dir = scratch("shell-more-pick");
    let mut width = width_of(&stages, Stage::More);
    let reading = text(
        Language::Korean,
        typeslides_viewer::commands::Command::Product(ViewerCommand::Reading)
            .spec()
            .label,
    );
    // The widest window whose 「더 보기」 holds 「읽기용 보기」.
    let mut h = loop {
        let mut h = harness_in(deck_viewer(&dir), Language::Korean, (width, WINDOW.1));
        let band = toolbar_band(width);
        if !h
            .query_all_by_label(&reading)
            .any(|n| band.contains(n.rect().center()))
        {
            open_more(&mut h, Language::Korean, width);
            break h;
        }
        width -= 10.0;
        assert!(
            width >= NARROWEST,
            "「읽기용 보기」 never moves into 「더 보기」"
        );
    };
    let bars = [toolbar_band(width), status_bar(screen((width, WINDOW.1)))];
    h.query_all_by_label(&reading)
        .find(|n| !bars.iter().any(|b| b.contains(n.rect().center())))
        .expect("「더 보기」 lists 「읽기용 보기」")
        .click();
    // The view's slide is drawn by the canvas's threads.
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.view(), View::Reading);
}

/// 「뷰어 · 읽기용 보기」: the reading view's white title bar names the view and the presentation,
/// 「슬라이드 쇼 - [분기 보고]」, from 3.5 right of the window buttons' room and on the bar's
/// centre line (viewer.md 「치수」 읽기용 보기 · 제목 표시줄), in Korean and in English, and the
/// window's title says the same.
#[test]
fn the_reading_view_draws_its_title_bar() {
    let dir = scratch("shell-reading");
    for language in [Language::Korean, Language::English] {
        let mut h = harness_in(deck_viewer(&dir), language, (1600.0, 1000.0));
        h.state_mut().viewer.set_view(View::Reading);
        // The slide is drawn by the canvas's threads, as the show draws a slide at rest.
        support::settle(&mut h, |s| &s.viewer);
        let want = Localizer::new(language, &resources())
            .text_with(VIEWER_READING_TITLE, &Args::new().text("name", "분기 보고"))
            .to_string();
        assert!(want.contains("[분기 보고]"), "{want}");
        assert_eq!(h.state().viewer.window_title().as_str(), want);
        let title = h.get_by_label(&want).rect();
        assert_eq!(
            title.left(),
            KITTEST_MARGIN + WINDOW_BUTTONS_WIDTH + TITLE_GAP,
            "{language:?}"
        );
        let middle = KITTEST_MARGIN + TITLE_HEIGHT / 2.0;
        assert!(
            (title.center().y - middle).abs() <= 0.5,
            "{language:?}: the title centred at {}, the bar's centre is {middle}",
            title.center().y
        );
        if language == Language::Korean {
            h.snapshot("shell_reading");
        }
    }
}

/// The title bar names the presentation with 「· 읽기 전용」; its 「열기」 asks for the open
/// dialog through the command table; dragging it moves the window and a double click zooms it.
#[test]
fn the_title_bar_names_the_presentation_and_moves_the_window() {
    let dir = scratch("shell-title-bar");
    // Frames as short as a display's, so two clicks a frame apart make a double click.
    let builder = Harness::builder()
        .with_theme(Theme::Light)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(64);
    let mut h = harness_stepping(deck_viewer(&dir), Language::Korean, WINDOW, builder);
    let title = h.get_by_label("분기 보고");
    assert_eq!(
        title.accesskit_node().description().map(|d| d.to_string()),
        Some(text(Language::Korean, APP_TITLE_READ_ONLY))
    );
    let open = text(Language::Korean, VIEWER_COMMAND_OPEN);
    let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, TITLE_BAR_HEIGHT));
    h.query_all_by_label(&open)
        .find(|n| bar.contains(n.rect().center()))
        .expect("the title bar has 「열기」")
        .click();
    h.run();
    assert!(h.state_mut().viewer.take_open_request());

    let empty = pos2(WINDOW.0 * 0.75, TITLE_BAR_HEIGHT / 2.0);
    let mut commands = Vec::new();
    h.hover_at(empty);
    // Half a second after 「열기」, so the two clicks are a double click, not a triple one.
    h.run_steps(30);
    for pressed in [true, false, true, false] {
        h.event(Event::PointerButton {
            pos: empty,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
        commands.extend(viewport_commands(&h));
    }
    h.run();
    commands.extend(viewport_commands(&h));
    assert!(
        commands.contains(&ViewportCommand::Maximized(true)),
        "{commands:?}"
    );
    h.drag_at(empty);
    h.hover_at(empty + vec2(40.0, 10.0));
    let mut commands = Vec::new();
    for _ in 0..3 {
        h.step();
        commands.extend(viewport_commands(&h));
    }
    h.drop_at(empty + vec2(40.0, 10.0));
    h.run();
    assert!(
        commands.contains(&ViewportCommand::StartDrag),
        "{commands:?}"
    );
}

/// The commands the last frame of `h` sent its window.
fn viewport_commands(h: &Harness<'_, State>) -> Vec<ViewportCommand> {
    h.output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .map(|v| v.commands.clone())
        .unwrap_or_default()
}

/// With nothing open the title bar names the app, without a state, and the start page under it
/// fits in every language and window.
#[test]
fn the_title_bar_names_the_app_with_nothing_open() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            let dir = scratch(&format!("shell-title-empty-{language:?}-{}", size.0));
            let mut viewer = viewer_in(&dir);
            viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
            let h = harness_in(viewer, language, size);
            let name = text(language, VIEWER_WINDOW_TITLE);
            let title = h.get_by_label(&name);
            assert_eq!(title.accesskit_node().description(), None);
            pseudo::assert_fits(
                h.output(),
                Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)),
                &format!("start page with the title bar, {language:?}, {size:?}"),
            );
        }
    });
}

/// Every shell frame fits in the pseudo language, Korean and English, in every window the viewer
/// opens, with the status bar's right group whole. The narrow-window stages past the first show
/// only in a row narrower than the smallest window, so their frames are held to a toolbar and a
/// title bar that fit.
#[test]
fn every_shell_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            let dir = scratch(&format!("shell-fits-{language:?}-{}", size.0));
            let h = harness_in(deck_viewer(&dir), language, size);
            let right = status_right(&h, language, true, screen(size));
            pseudo::assert_fits_with_status_bar_whole(
                h.output(),
                screen(size),
                status_bar(screen(size)),
                &right,
                &format!("normal view, {language:?}, {size:?}"),
            );
        }
        let stages = stage_widths(language);
        for (stage, width) in stages.iter().filter(|(s, _)| *s > Stage::Icons) {
            let (stage, width) = (*stage, *width);
            let dir = scratch(&format!("shell-fits-{language:?}-{stage:?}"));
            let h = harness_in(deck_viewer(&dir), language, (width, WINDOW.1));
            let bars = Rect::from_min_max(pos2(0.0, 0.0), toolbar_band(width).max);
            let found: Vec<_> = pseudo::findings(h.output(), screen((width, WINDOW.1)))
                .into_iter()
                .filter(|f| bars.intersects(f.at))
                .collect();
            assert!(
                found.is_empty(),
                "{stage:?}, {language:?}, {width}: {found:#?}"
            );
        }
    });
}

/// The whole of a window `size` large.
fn screen(size: (f32, f32)) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1))
}

/// The status bar names the UI language in itself after the slide's position, in every language,
/// and on the start page it stands alone.
#[test]
fn the_status_bar_names_the_ui_language_in_itself() {
    for language in pseudo::LANGUAGES {
        let dir = scratch(&format!("shell-language-{language:?}"));
        let screen = screen(WINDOW);
        let bar = status_bar(screen);
        let h = harness_in(deck_viewer(&dir), language, WINDOW);
        let name = Localizer::new(language, &resources())
            .text_with(
                PANELS_STATUS_LANGUAGE,
                &Args::new().text("name", language.native_name()),
            )
            .as_str()
            .to_owned();
        let name = name.as_str();
        assert!(
            h.query_all_by_label(name)
                .any(|n| bar.contains(n.rect().center())),
            "{language:?}: no {name} in the status bar"
        );
        let mut empty = viewer_in(&dir);
        empty.draw_title_bar(WINDOW_BUTTONS_WIDTH);
        let h = harness_in(empty, language, WINDOW);
        assert!(
            h.query_all_by_label(name)
                .any(|n| bar.contains(n.rect().center())),
            "{language:?}: no {name} on the start page's status bar"
        );
    }
}

/// What [`the_slides_are_hatched_until_they_are_drawn_snapshot`] draws: nothing until `shown`, so
/// the test chooses the frame that first shows the viewer.
struct Unshown {
    viewer: Viewer,
    ready: bool,
    shown: bool,
}

/// The slides the window asks for are drawn after the frame that asks for them: in that frame the
/// previews and the slide stand as hatched places.
///
/// The frame held is the first one that shows the viewer, the only one no drawing thread can
/// reach: the viewer hands a frame's requests to the threads after it has drawn the frame
/// (`Viewer::show` ends in the pump), so a picture lands in a later pass at the earliest and is
/// drawn in the pass after that. The first frame is two passes (the status bar measures its
/// right group and asks for the frame again), and the second draws before its own pump. The
/// frames before it set the fonts and draw nothing, so the frame held is laid out in the app's
/// fonts.
///
/// In this frame the status bar's right group stands where the first pass measured it, with the
/// dash the zoom control draws for a scale not known yet: the fitted scale is known from the
/// second pass on, and the group takes the percentage's width in the frame after.
#[test]
fn the_slides_are_hatched_until_they_are_drawn_snapshot() {
    let frame = "뷰어 · 슬라이드를 그리는 중";
    let dir = scratch("shell-drawing");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&support::frame_deck(&dir, "분기 보고"));
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer.go_to(2);
    viewer.set_language(Language::Korean);
    let size = support::board::window(frame);
    let mut h = Harness::builder()
        .with_size(vec2(size.0, size.1))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut Unshown| {
                if !s.ready {
                    let language = s.viewer.language();
                    s.viewer
                        .look_mut()
                        .set_fonts(ui.ctx(), &common::app_fonts(), language);
                    s.viewer.look().apply(ui.ctx());
                    s.ready = true;
                }
                if s.shown {
                    s.viewer.show(ui);
                }
            },
            Unshown {
                viewer,
                ready: false,
                shown: false,
            },
        );
    h.run();
    let cache = h.state().viewer.canvas().cache();
    assert_eq!(
        (cache.ahead_count(), cache.work().rastered),
        ((0, 0), 0),
        "no picture is asked for before the viewer is shown"
    );
    let before = h.ctx.cumulative_pass_nr();
    h.state_mut().shown = true;
    h.step();
    // A third pass would draw after the second's pump, which can take a picture.
    let passes = h.ctx.cumulative_pass_nr() - before;
    assert!(
        passes <= 2,
        "the first frame is {passes} passes: a picture can land before the last"
    );
    assert_ne!(
        h.state().viewer.canvas().cache().ahead_count(),
        (0, 0),
        "the frame asked for its slides"
    );
    support::board::hold(&mut h, frame, &support::board::Options::new());
    h.snapshot("shell_drawing");
}

/// The slide list follows the slide shown: a slide the person moved to by a key or a command, far
/// down a long list, is brought into view.
#[test]
fn the_slide_list_follows_the_slide_shown() {
    let dir = scratch("shell-list-follow");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&support::frame_deck(&dir, "분기 보고"));
    support::opened(&mut viewer);
    let mut h = harness_in(viewer, Language::Korean, (1200.0, 300.0));
    support::settle(&mut h, |s| &s.viewer);
    h.state_mut().viewer.go_to(4);
    support::settle(&mut h, |s| &s.viewer);
    h.run();
    let list_bottom = 300.0 - KITTEST_MARGIN;
    // The tiles drawn are the rows that meet the list: the fifth is one of them, in view.
    let tiles: Vec<(String, Rect)> = h
        .query_all_by_role(Role::ListItem)
        .map(|n| {
            (
                n.accesskit_node()
                    .label()
                    .map(|l| l.to_string())
                    .unwrap_or_default(),
                n.rect(),
            )
        })
        .collect();
    let fifth = tiles
        .iter()
        .find(|(label, _)| label.starts_with("5"))
        .unwrap_or_else(|| panic!("the fifth slide's tile is drawn: {tiles:?}"));
    assert!(
        fifth.1.bottom() <= list_bottom + 0.5,
        "the fifth slide stands in view: {fifth:?}"
    );
}

/// A slide list that went down to a later slide and comes back to the first stands as it opened:
/// the first tile under the list's leading space and the section header, not at the list's edge.
#[test]
fn the_slide_list_back_on_the_first_slide_stands_as_it_opened() {
    let dir = scratch("shell-list-back");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&support::frame_deck(&dir, "분기 보고"));
    support::opened(&mut viewer);
    let mut h = harness_in(viewer, Language::Korean, (1200.0, 300.0));
    support::settle(&mut h, |s| &s.viewer);
    let first_tile = |h: &Harness<'static, State>| {
        h.query_all_by_role(Role::ListItem)
            .find(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.starts_with('1'))
            })
            .map(|n| n.rect())
            .expect("the first slide's tile is drawn")
    };
    let opened = first_tile(&h);
    h.state_mut().viewer.go_to(4);
    support::settle(&mut h, |s| &s.viewer);
    h.run();
    h.state_mut().viewer.go_to(0);
    support::settle(&mut h, |s| &s.viewer);
    h.run();
    assert_eq!(first_tile(&h), opened);
}
