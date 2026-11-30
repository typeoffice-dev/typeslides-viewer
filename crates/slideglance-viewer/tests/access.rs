//! What a screen reader and a keyboard get of the viewer (viewer.md 「접근성」): every control
//! of every screen has a name, the toolbar and status bar commands are named as the command
//! table names them, the recent list and the licenses table name each heading and cell, the
//! slide shown is read element by element in reading order while 「화면 읽기 프로그램에 슬라이드
//! 내용 알리기」 is on, and Tab reaches every control.
#![cfg(not(target_arch = "wasm32"))]

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use egui::accesskit::{Action, Role};
use egui::os::OperatingSystem;
use egui::{Key, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{AccessKitNode, NodeT, Queryable};
use slideglance_doc::ENTRY;
use slideglance_doc::read_folder;
use slideglance_font::AppFonts;
use slideglance_session::SlidesSession;
use slideglance_viewer::View;
use slideglance_viewer::Viewer;
use slideglance_viewer::commands::{Command, STATUS_BAR, TOOLBAR};
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::settings::PDF_SECTION;
use support::{common, scratch};
use typecore_app::AppCore;
use typecore_app::dispatch::Page;
use typecore_app::settings::Section;
use typecore_commands::CoreCommand;
use typecore_doc::Files;
use typecore_l10n::Language;
use typecore_look::about::AboutInfo;
use typecore_look::about::License;
use typecore_look::about::LicenseGroup;
use typecore_look::about::UsedBy;
use typecore_look::widgets::focus_shown;
use typecore_session::Session;

/// The recent list the start page shows: a folder and a PPTX file that are not on disk.
const RECENT: &str = r#"{"schema": 1, "entries": [
    {"path": "/Decks/분기 보고", "kind": "folder", "opened": 2},
    {"path": "/Decks/2026 사업계획.pptx", "kind": "pptx", "opened": 1}
]}"#;

const LICENSES: &[License] = &[License {
    name: "egui",
    version: "0.37.0",
    license: "MIT OR Apache-2.0",
    used_by: UsedBy::Crates {
        names: &["typecore-look"],
        more: 0,
    },
    text: Some(0),
}];

const GROUPS: &[LicenseGroup] = &[LicenseGroup {
    name: "egui · eframe",
    license: "MIT OR Apache-2.0",
    uses: &["about-licenses-use-screen"],
    members: &[0],
}];

const ABOUT: AboutInfo = AboutInfo {
    version: "1.0.0-alpha.0",
    commit: Some("702c12f"),
    licenses: LICENSES,
    groups: GROUPS,
    texts: &["MIT License"],
};

/// The roles a person acts on, each of which a screen reader must be able to name.
const CONTROLS: &[Role] = &[
    Role::Button,
    Role::CheckBox,
    Role::RadioButton,
    Role::ComboBox,
    Role::TextInput,
    Role::SearchInput,
    Role::Link,
    Role::MenuItem,
    Role::Tab,
    Role::Row,
    Role::Cell,
    Role::ColumnHeader,
    Role::Slider,
    Role::SpinButton,
];

/// The canvas's test deck: its first slide has a title and two text boxes.
fn test_deck() -> Files {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    read_folder(&folder).unwrap()
}

/// The viewer over the test deck, or with nothing open, keeping its app data in `dir`.
fn viewer(dir: &Path, deck: bool) -> Viewer {
    let app: Arc<AppFonts> = common::app_fonts();
    let mut v = match deck {
        true => Viewer::new(Session::view_files(
            test_deck(),
            ENTRY,
            Some(Arc::clone(&app)),
        )),
        false => Viewer::default(),
    };
    v.set_app_fonts(Some(app));
    v.set_about(ABOUT);
    v.set_app_data(support::app_data(dir));
    v.answer_open();
    v
}

/// `viewer` drawn in Korean in a window of 1280 by 800 points, run until it settles.
fn harness(viewer: Viewer) -> Harness<'static, Viewer> {
    harness_in(viewer, Language::Korean)
}

/// [`harness`] in `language`.
fn harness_in(viewer: Viewer, language: Language) -> Harness<'static, Viewer> {
    let app = common::app_fonts();
    let mut ready = false;
    let mut viewer = viewer;
    viewer.set_language(language);
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        // Tall enough that the keyboard sheet, the longest page, needs no scroll bar, which
        // egui publishes without a name.
        .with_size(vec2(1280.0, 900.0))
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
    h.ctx.set_os(OperatingSystem::from_target_os());
    h.run();
    support::settle(&mut h, |v| v);
    h
}

/// What a screen reader reads as the node's name: its label, or the value of a label.
fn spoken(node: &AccessKitNode<'_>) -> String {
    node.label()
        .or_else(|| node.value())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Whether a person acts on the node: it takes a press or the focus, or has a control's role.
fn is_control(node: &AccessKitNode<'_>) -> bool {
    let data = node.data();
    data.supports_action(Action::Click)
        || data.supports_action(Action::Focus)
        || CONTROLS.contains(&node.role())
}

/// Every node of the tree under the root.
fn nodes<'t>(h: &'t Harness<'_, Viewer>) -> Vec<AccessKitNode<'t>> {
    h.root()
        .children_recursive()
        .map(|n| n.accesskit_node())
        .collect()
}

/// The controls of the screen `h` draws that have no name, as `role at bounds`.
fn unnamed(h: &Harness<'_, Viewer>) -> Vec<String> {
    nodes(h)
        .into_iter()
        // A scroll area's own bar is named by the part it scrolls: egui publishes it without a
        // name of its own.
        .filter(|n| is_control(n) && spoken(n).is_empty() && n.role() != Role::ScrollBar)
        .map(|n| format!("{:?} at {:?}", n.role(), n.bounding_box()))
        .collect()
}

/// The names of the controls Tab can reach on the screen `h` draws.
fn focusable(h: &Harness<'_, Viewer>) -> BTreeSet<String> {
    nodes(h)
        .into_iter()
        .filter(|n| n.data().supports_action(Action::Focus) && !n.is_disabled())
        .map(|n| format!("{:?} {}", n.role(), spoken(&n)))
        .collect()
}

/// The controls Tab gives the focus to, pressed once more than there are controls.
fn tabbed(h: &mut Harness<'_, Viewer>, count: usize) -> BTreeSet<String> {
    let mut reached = BTreeSet::new();
    for _ in 0..=count {
        h.key_press(Key::Tab);
        h.run();
        if let Some(n) = nodes(h).into_iter().find(AccessKitNode::is_focused) {
            let name = format!("{:?} {}", n.role(), spoken(&n));
            reached.insert(name);
        }
    }
    reached
}

/// Checks the screen `h` draws: every control named, every focusable control reached by Tab.
fn check_screen(name: &str, h: &mut Harness<'_, Viewer>) {
    let unnamed = unnamed(h);
    assert!(
        unnamed.is_empty(),
        "{name}: controls without a name: {unnamed:?}"
    );
    let all = focusable(h);
    assert!(!all.is_empty(), "{name}: nothing takes the focus");
    let reached = tabbed(h, all.len() * 2);
    let missed: Vec<&String> = all.difference(&reached).collect();
    assert!(missed.is_empty(), "{name}: Tab does not reach {missed:?}");
}

/// Every screen of the viewer, one harness each, in the state the screen shows.
fn screens(dir: &Path) -> Vec<(&'static str, Harness<'static, Viewer>)> {
    let recent = dir.join("app-data").join("recent.json");
    std::fs::create_dir_all(recent.parent().unwrap()).unwrap();
    std::fs::write(&recent, RECENT).unwrap();
    let mut out = vec![("start page", harness(viewer(dir, false)))];
    for (name, view) in [
        ("normal view", View::Normal),
        ("slide sorter", View::Sorter),
        ("reading view", View::Reading),
    ] {
        let mut v = viewer(dir, true);
        v.set_view(view);
        out.push((name, harness(v)));
    }
    for (name, page) in [
        ("settings: general", Page::Settings(Section::General)),
        ("settings: PDF", Page::Settings(PDF_SECTION)),
        (
            "settings: accessibility",
            Page::Settings(Section::Accessibility),
        ),
        ("settings: about", Page::Settings(Section::About)),
        ("licenses", Page::Licenses),
        ("shortcuts", Page::Shortcuts),
    ] {
        let mut v = viewer(dir, true);
        v.open_page(page);
        out.push((name, harness(v)));
    }
    out
}

#[test]
fn every_control_of_every_screen_has_a_name_and_takes_the_focus_by_tab() {
    let dir = scratch("access-screens");
    for (name, mut h) in screens(&dir) {
        check_screen(name, &mut h);
    }
}

#[test]
fn the_bars_name_their_commands_as_the_command_table_does() {
    let dir = scratch("access-commands");
    let h = harness(viewer(&dir, true));
    let l10n = h.state().localizer();
    let slots = TOOLBAR.iter().chain(STATUS_BAR);
    for (command, label) in slots.filter_map(|s| s.command()) {
        // 「메모」 stands in the status bar only when the presentation holds comments.
        // 「애니메이션」 stands only where the slide shown has animations.
        if matches!(
            command,
            Command::Product(ViewerCommand::Comments) | Command::Product(ViewerCommand::Animations)
        ) {
            continue;
        }
        let name = l10n.text(label.unwrap_or(command.spec().label));
        let found: Vec<Role> = h
            .query_all_by_label(name.as_str())
            .map(|n| n.accesskit_node().role())
            .collect();
        assert!(
            found.iter().any(|r| matches!(r, Role::Button)),
            "{command:?} is not a button named 「{name}」: {found:?}"
        );
    }
}

#[test]
fn the_recent_list_and_the_licenses_name_each_heading_and_cell() {
    let dir = scratch("access-tables");
    let recent = dir.join("app-data").join("recent.json");
    std::fs::create_dir_all(recent.parent().unwrap()).unwrap();
    std::fs::write(&recent, RECENT).unwrap();
    let h = harness(viewer(&dir, false));
    let headers = nodes(&h)
        .into_iter()
        .filter(|n| n.role() == Role::ColumnHeader)
        .count();
    assert_eq!(headers, 3, "the recent list names each column heading");
    assert!(
        nodes(&h)
            .iter()
            .any(|n| n.role() == Role::ColumnHeader && spoken(n) == "위치"),
        "the location column's heading is named"
    );
    let cells: Vec<String> = nodes(&h)
        .into_iter()
        .filter(|n| n.role() == Role::Cell)
        .map(|n| spoken(&n))
        .collect();
    assert!(
        cells.iter().any(|c| c == "/Decks"),
        "a recent row's location is a cell: {cells:?}"
    );

    let mut v = viewer(&dir, false);
    v.open_page(Page::Licenses);
    let h = harness(v);
    let cells: Vec<String> = nodes(&h)
        .into_iter()
        .filter(|n| n.role() == Role::Cell)
        .map(|n| spoken(&n))
        .collect();
    assert!(
        cells.iter().any(|c| c == "MIT OR Apache-2.0"),
        "a license row's license is a cell: {cells:?}"
    );
    assert!(cells.len() >= 3, "each license cell is named: {cells:?}");
}

/// The words read under the slide's node, in the tree's order.
fn read_slide(h: &Harness<'_, Viewer>) -> Vec<String> {
    let slide = h.get_by_role_and_label(Role::Image, "슬라이드 1");
    slide
        .children_recursive()
        .map(|n| n.accesskit_node())
        .filter(|n| n.role() == Role::Label)
        .map(|n| spoken(&n))
        .collect()
}

#[test]
fn the_slide_shown_is_read_in_reading_order_while_the_setting_is_on() {
    let dir = scratch("access-reading");
    let mut h = harness(viewer(&dir, true));
    assert_eq!(
        read_slide(&h),
        [
            "Quarterly report",
            "Sales grew in every region this quarter, led by the north.\nCosts held.",
            "One line",
        ]
    );
    // Off, the slide is named and its content is not read.
    h.state_mut().change_settings(|s| s.announce = false);
    h.run();
    assert!(read_slide(&h).is_empty(), "{:?}", read_slide(&h));
    // A slide show reads the slide it shows the same way.
    h.state_mut().change_settings(|s| s.announce = true);
    h.state_mut().set_view(View::Reading);
    support::settle(&mut h, |v| v);
    assert_eq!(
        read_slide(&h).first().map(String::as_str),
        Some("Quarterly report")
    );
}

/// An element with neither words nor alternative text keeps its place in the reading order and
/// is read by its name (PowerPoint's 「읽는 순서」 pane lists such an element by name), and a
/// decorative one is left out.
#[test]
fn an_element_without_words_is_read_by_its_name_in_its_place() {
    let dir = scratch("access-reading-name");
    let mut files = test_deck();
    let words = files
        .get("slides/words.tsx")
        .map(|b| String::from_utf8(b.clone()).unwrap())
        .expect("the words slide");
    let words = words.replace(
        "      <TextBox key=\"note\"",
        "      <Shape key=\"rule\" name=\"Rule\" geometry=\"rect\" frame={{ x: \"1cm\", y: \"4cm\", width: \"5cm\", height: \"1cm\" }} />\n      <Shape key=\"ornament\" decorative geometry=\"rect\" frame={{ x: \"1cm\", y: \"15cm\", width: \"5cm\", height: \"1cm\" }} />\n      <Shape key=\"banner\" name=\"Banner\" decorative geometry=\"rect\" frame={{ x: \"8cm\", y: \"15cm\", width: \"5cm\", height: \"1cm\" }} txBody={{ p: [{ r: [{ t: \"Banner words\" }] }] }} />\n      <Group key=\"frame\" decorative frame={{ x: \"14cm\", y: \"15cm\", width: \"5cm\", height: \"2cm\" }}>\n        <Shape key=\"inner\" name=\"Inner\" geometry=\"rect\" frame={{ x: \"0cm\", y: \"0cm\", width: \"2cm\", height: \"1cm\" }} txBody={{ p: [{ r: [{ t: \"Inner words\" }] }] }} />\n      </Group>\n      <TextBox key=\"note\"",
    ).replace("import { Notes, P, Slide,", "import { Group, Notes, P, Shape, Slide,");
    files.insert("slides/words.tsx".into(), words.into_bytes());
    let app: Arc<AppFonts> = common::app_fonts();
    let mut v = Viewer::new(Session::view_files(files, ENTRY, Some(Arc::clone(&app))));
    v.set_app_fonts(Some(app));
    v.set_about(ABOUT);
    v.set_app_data(support::app_data(&dir));
    v.answer_open();
    let h = harness(v);
    assert_eq!(
        read_slide(&h),
        [
            "Quarterly report",
            "Rule",
            "Sales grew in every region this quarter, led by the north.\nCosts held.",
            "One line",
        ],
        "a decorative shape, with or without words, and a decorative group's members are not read"
    );
}

#[test]
fn the_focus_ring_shows_after_the_keyboard_and_after_a_press_only_when_asked() {
    let dir = scratch("access-focus");
    let mut h = harness(viewer(&dir, true));
    h.key_press(Key::Tab);
    h.run();
    assert!(focus_shown(&h.ctx, false), "Tab shows the ring");
    let settings = h
        .state()
        .localizer()
        .text(Command::Core(CoreCommand::Options).spec().label);
    h.get_by_role_and_label(Role::Button, settings.as_str())
        .click();
    h.run();
    assert!(!focus_shown(&h.ctx, false), "a press hides the ring");
    let focused = || nodes(&h).into_iter().any(|n| n.is_focused());
    assert!(
        !focused(),
        "a press gives no focus while the setting is off"
    );

    // With 「키보드 포커스 항상 표시」, the control pressed takes the focus and shows the ring.
    h.state_mut().change_settings(|s| s.focus_always = true);
    h.get_by_label("PDF 내보내기").click();
    h.run();
    h.run();
    assert!(focus_shown(&h.ctx, true));
    let pressed = nodes(&h)
        .into_iter()
        .find(|n| n.is_focused())
        .map(|n| spoken(&n));
    assert!(pressed.is_some(), "the pressed control holds the focus");
}

/// The 접근성 page with its rows fits in every language: no text cut, out of its clip, off the
/// screen or over another.
#[test]
fn the_accessibility_page_fits_in_every_language() {
    let dir = scratch("access-fits");
    pseudo::every_language(|language| {
        let mut v = viewer(&dir, false);
        v.open_page(Page::Settings(Section::Accessibility));
        let h = harness_in(v, language);
        let screen = h.ctx.content_rect();
        pseudo::assert_fits(h.output(), screen, &format!("{language:?}"));
    });
}
