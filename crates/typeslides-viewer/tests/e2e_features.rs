//! The end-to-end feature list (`testing/e2e`): every command of the command table on each
//! app that has it, every frame of the mockup's 「뷰어」, 「뷰어 웹」, 「뷰어 태블릿」 and 「뷰어 휴대폰」 groups
//! (`testing/e2e/mockup-frames.json`, which the lane writes from the mockup pages and fails on
//! when it differs) and every state viewer.md names under 「상태와 문구」 is either covered by
//! an end-to-end scenario or waits for the plan task that builds it
//! (`testing/e2e/coverage.json`). A command the viewer carries, or a frame a kittest draws,
//! that has no scenario fails here; so does an entry naming an item that no longer exists.
//!
//! The scenarios read the command table from `testing/e2e/commands.json`, which this test
//! writes from [`COMMANDS`], the bars and [`MENU_BAR`] when `TYPESLIDES_E2E_WRITE` is set and
//! otherwise holds equal to them, so the lane drives the table the app is built from.
#![cfg(not(target_arch = "wasm32"))]

use crate::viewer_md;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use typecore_commands::{Input, MenuRow};
use typecore_l10n::{Key as TextKey, Language, Localizer};
use typeslides_viewer::commands::ViewerCommands;
use typeslides_viewer::commands::{
    COMMANDS, Command, GESTURES, MENU_BAR, Need, STATUS_BAR, Slot, TOOLBAR, TOOLBAR_PHONE,
    TOOLBAR_PHONE_WIDE, system_label,
};
use typeslides_viewer::{View, resources};
use viewer_md::viewer_md;

fn e2e() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/e2e")
}

fn json(name: &str) -> Value {
    json_at(e2e().join(name))
}

/// A file of `testing/<folder>`.
fn json_in(folder: &str, name: &str) -> Value {
    json_at(e2e().join("..").join(folder).join(name))
}

fn json_at(path: PathBuf) -> Value {
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn text_key(key: TextKey) -> String {
    match key.attribute_name() {
        Some(a) => format!("{}.{a}", key.id()),
        None => key.id().to_string(),
    }
}

fn slots(slots: &[Slot]) -> Value {
    Value::Array(
        slots
            .iter()
            .map(|slot| match slot {
                Slot::Command(c, l) | Slot::IconOnly(c, l) => json!({
                    "command": c.id(),
                    "label": l.map(text_key),
                    "iconOnly": matches!(slot, Slot::IconOnly(..)),
                }),
                Slot::Menu(c) => json!({ "command": c.id(), "menu": true }),
                Slot::Position => json!({ "command": "slide-list", "position": true }),
                Slot::FindButton => json!({ "command": "find", "iconOnly": true }),
                Slot::Separator => json!("separator"),
                Slot::Find => json!("find"),
                Slot::Zoom => json!("zoom"),
            })
            .collect(),
    )
}

/// The command table as the scenarios read it.
fn command_table() -> Value {
    let commands: Vec<Value> = COMMANDS
        .iter()
        .map(|spec| {
            let inputs: Vec<Value> = spec
                .inputs
                .iter()
                .map(|input| match input {
                    Input::Chord(c) => json!({
                        "key": format!("{:?}", c.key),
                        "command": c.command,
                        "alt": c.alt,
                        "shift": c.shift,
                    }),
                    Input::Click => json!("click"),
                    Input::ShapeClick => json!("shape-click"),
                    Input::NumberThenReturn => json!("number-return"),
                    Input::Copy => json!("copy"),
                    Input::Paste => json!("paste"),
                })
                .collect();
            json!({
                "id": spec.id,
                "group": format!("{:?}", spec.product.group),
                "label": text_key(spec.label),
                "inputs": inputs,
                "views": spec.product.when.views.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>(),
                "overPages": spec.product.when.over_pages,
                "needs": format!("{:?}", spec.product.when.needs),
                "desktopOnly": !spec.platforms.web,
            })
        })
        .collect();
    let menus: Vec<Value> = MENU_BAR
        .iter()
        .map(|menu| {
            json!({ "title": text_key(menu.title), "role": format!("{:?}", menu.role), "rows": menu_rows(menu.rows) })
        })
        .collect();
    json!({
        "commands": commands,
        "toolbar": slots(TOOLBAR),
        "toolbarPhone": slots(TOOLBAR_PHONE),
        "toolbarPhoneWide": slots(TOOLBAR_PHONE_WIDE),
        "statusBar": slots(STATUS_BAR),
        "menuBar": menus,
    })
}

/// The rows of a menu as the feature list writes them, a submenu with its own rows.
fn menu_rows(rows: &[MenuRow<Command>]) -> Vec<Value> {
    rows.iter()
        .map(|row| match row {
            MenuRow::Command {
                command,
                label,
                shortcut,
                check,
            } => json!({
                "command": command.id(),
                "label": label.map(text_key),
                "shortcut": shortcut,
                "check": check,
            }),
            MenuRow::Sub { title, rows } => json!({
                "title": text_key(*title),
                "rows": menu_rows(rows),
            }),
            MenuRow::Separator => json!("separator"),
            MenuRow::Windows => json!("windows"),
            MenuRow::System(system) => json!({
                "system": format!("{system:?}"),
                "label": text_key(system_label(*system)),
            }),
        })
        .collect()
}

/// `testing/e2e/commands.json` is the command table the app is built from.
#[test]
fn the_scenarios_read_the_command_table_the_app_is_built_from() {
    let path = e2e().join("commands.json");
    let table = command_table();
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(&table).expect("the table writes")
    );
    if std::env::var_os("TYPESLIDES_E2E_WRITE").is_some() {
        std::fs::write(&path, text).expect("commands.json writes");
        return;
    }
    assert_eq!(
        json("commands.json"),
        table,
        "testing/e2e/commands.json differs from the command table; run this test with TYPESLIDES_E2E_WRITE=1"
    );
}

/// The states viewer.md names: `<subsection> · <state>` for every row of every table under
/// 「## 상태와 문구」.
fn states(doc: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut section: Option<&str> = None;
    let mut row = 0;
    let mut lines = doc.lines().skip_while(|l| l.trim() != "## 상태와 문구");
    lines.next().expect("viewer.md has the section 상태와 문구");
    for line in lines {
        if line.starts_with("## ") {
            break;
        }
        if let Some(name) = line.strip_prefix("### ") {
            section = Some(name.trim());
            row = 0;
            continue;
        }
        let Some(cells) = line.trim().strip_prefix('|') else {
            row = 0;
            continue;
        };
        row += 1;
        // The header row and the `| --- |` row.
        if row <= 2 {
            continue;
        }
        let first = cells.split('|').next().unwrap_or_default().trim();
        if let Some(section) = section
            && !first.is_empty()
        {
            out.push(format!("{section} · {first}"));
        }
    }
    out
}

/// The frames a kittest draws: the 「frame」 cells of the `| Frame | Snapshot |` tables in the
/// doc comments of this crate's tests.
fn drawn_frames() -> BTreeSet<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = BTreeSet::new();
    // The kittests in `tests/`, and those inside the crate that draw a state no public call
    // reaches (`src/frames_*.rs`).
    let files = ["tests", "src"].into_iter().flat_map(|dir| {
        std::fs::read_dir(root.join(dir))
            .expect("the folder reads")
            .map(|entry| entry.expect("a file").path())
    });
    for path in files {
        let in_src = path.parent().is_some_and(|p| p.ends_with("src"));
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.extension().is_none_or(|e| e != "rs") || (in_src && !name.starts_with("frames_")) {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a test file reads");
        for line in text.lines() {
            let Some(row) = line.trim().strip_prefix("//! | 「") else {
                continue;
            };
            if let Some((frame, rest)) = row.split_once("」 |")
                && rest.contains('`')
            {
                out.insert(frame.to_string());
            }
        }
    }
    out
}

/// Every item of the feature list, with whether it must have a scenario now.
fn items() -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    for spec in COMMANDS {
        let shipped = spec.product.when.needs != Need::Absent;
        for (platform, web) in [("desktop", false), ("web", true)] {
            if spec.on(web) {
                out.insert(format!("command:{}@{platform}", spec.id), shipped);
            }
        }
    }
    let drawn = drawn_frames();
    // The frames only a host app turns on (the animation pane's edit controls, which a host asks
    // for with `set_animation_editing`): a kittest draws them, no scenario of the viewer apps can.
    let coverage = json("coverage.json");
    let host_only: BTreeSet<String> = coverage["host_only"]
        .as_array()
        .expect("host_only is a list")
        .iter()
        .filter_map(|f| f.as_str().map(str::to_owned))
        .collect();
    let frames = json("mockup-frames.json");
    for frame in frames["frames"].as_array().expect("frames is a list") {
        let name = frame.as_str().expect("a frame name");
        let key = format!("frame:{name}");
        let shipped = drawn.contains(name) && !host_only.contains(&key);
        out.insert(key, shipped);
    }
    for state in states(&viewer_md()) {
        out.insert(format!("state:{state}"), false);
    }
    out
}

/// Every frame a kittest draws is a frame of the mockup list, so the list read is the mockup
/// the frames follow.
#[test]
fn the_frames_kittests_draw_are_in_the_mockup_list() {
    let frames = json("mockup-frames.json");
    let listed: BTreeSet<&str> = frames["frames"]
        .as_array()
        .expect("frames is a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let missing: Vec<String> = drawn_frames()
        .into_iter()
        .filter(|f| !listed.contains(f.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "kittest frames absent from the mockup list: {missing:?}"
    );
}

/// Every item is covered by a scenario or waits for a task, never both; whatever is shipped
/// (a command the viewer carries, a frame a kittest draws) is covered; every entry names an
/// item of the list, and a waiting entry names a plan task. An item no scenario reaches (a frame only
/// a host app turns on, a state only another system shows; `host_only`) is held by its kittest
/// and needs neither.
#[test]
fn every_feature_has_a_scenario_or_the_task_that_builds_it() {
    let items = items();
    let coverage = json("coverage.json");
    let host_only: BTreeSet<&str> = coverage["host_only"]
        .as_array()
        .expect("host_only is a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut covered: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut failures = Vec::new();
    for (scenario, spec) in coverage["scenarios"]
        .as_object()
        .expect("scenarios is a map")
    {
        for item in spec["covers"].as_array().expect("covers is a list") {
            let item = item.as_str().expect("an item").to_string();
            if !items.contains_key(&item) {
                failures.push(format!(
                    "{scenario} covers {item}, which is not in the list"
                ));
            }
            covered.entry(item).or_default().push(scenario.clone());
        }
    }
    let mut waiting: BTreeMap<String, String> = BTreeMap::new();
    for (key, task) in coverage["waiting"].as_object().expect("waiting is a map") {
        let task = task.as_str().expect("a task").to_string();
        let ok = task.strip_prefix('V').is_some_and(|t| {
            let digits = t.trim_end_matches(|c: char| c.is_ascii_lowercase());
            !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
        });
        if !ok {
            failures.push(format!("{key} waits for {task}, which is not a plan task"));
        }
        // `command:<id>` waits on every app that has the command.
        let keys: Vec<String> = if key.starts_with("command:") && !key.contains('@') {
            ["desktop", "web"]
                .iter()
                .map(|p| format!("{key}@{p}"))
                .filter(|k| items.contains_key(k))
                .collect()
        } else {
            vec![key.clone()]
        };
        if keys.is_empty() || keys.iter().any(|k| !items.contains_key(k)) {
            failures.push(format!("{key} waits for {task}, but is not in the list"));
        }
        for k in keys {
            waiting.insert(k, task.clone());
        }
    }
    for (item, shipped) in &items {
        match (covered.get(item), waiting.get(item)) {
            (Some(by), Some(task)) => failures.push(format!(
                "{item} is covered by {by:?} and still waits for {task}"
            )),
            (None, Some(task)) if *shipped => failures.push(format!(
                "{item} is shipped but has no scenario (waits for {task})"
            )),
            (None, None) if !host_only.contains(item.as_str()) => {
                failures.push(format!("{item} has no scenario and no task"));
            }
            _ => {}
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The states list reads the tables of viewer.md: a known state of each kind is in it.
#[test]
fn the_state_list_reads_every_table_of_viewer_md() {
    let states = states(&viewer_md());
    for known in [
        "열기 · 프레젠테이션 없음",
        "찾기 · 결과 없음",
        "PDF로 내보내기 · 같은 이름",
        "웹 · 앱 글꼴 받는 중",
    ] {
        assert!(
            states.iter().any(|s| s == known),
            "{known} missing from {states:?}"
        );
    }
}

/// Every row of the gesture table is a row of viewer.md 「터치 제스처」: its view named in the
/// 보기 cell and its command's name in the 명령 cell, so the table and the document name the same
/// inputs.
#[test]
fn the_gesture_table_is_viewer_mds() {
    let doc = viewer_md();
    let section: Vec<&str> = doc
        .lines()
        .skip_while(|l| l.trim() != "### 터치 제스처")
        .skip(1)
        .take_while(|l| !l.starts_with('#'))
        .filter(|l| l.starts_with('|'))
        .collect();
    let l10n = Localizer::new(Language::Korean, &resources());
    let view_name = |view: View| match view {
        View::Normal => "기본",
        View::Sorter => "여러 슬라이드",
        View::Reading => "읽기용 보기",
        View::Show | View::Presenter => "쇼",
    };
    let mut missing = Vec::new();
    for row in GESTURES {
        let label = l10n.text(row.command.spec().label);
        let quoted = format!("「{}」", label.as_str());
        let found = section.iter().any(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            cells.len() > 3
                && row.views.iter().all(|v| cells[1].contains(view_name(*v)))
                && cells[3].contains(&quoted)
        });
        if !found {
            missing.push(format!("{:?} {:?} {quoted}", row.views, row.gesture));
        }
    }
    assert!(missing.is_empty(), "rows viewer.md lacks: {missing:#?}");
}

/// The frames of the board (`testing/frames/board.json`) are the frames of the mockup list.
#[test]
fn the_board_lists_the_frames_of_the_mockup() {
    let board: BTreeSet<String> = json_in("frames", "board.json")["frames"]
        .as_object()
        .expect("the board lists frames")
        .keys()
        .cloned()
        .collect();
    let listed: BTreeSet<String> = json("mockup-frames.json")["frames"]
        .as_array()
        .expect("frames is a list")
        .iter()
        .filter_map(|f| f.as_str().map(str::to_owned))
        .collect();
    assert_eq!(board, listed, "write the board again with frames-board.mjs");
}

/// The frames a kittest holds to the board: the names a test names when it draws the frame's
/// window (`board::window("…")`), holds it (`board::hold(&mut h, "…", …)`, `frame_of(&mut h, "…", …)`) or states it as its
/// frame (`let frame = "…";`, `const FRAME: &str = "…";`) in a file that holds frames.
fn held_frames() -> BTreeSet<String> {
    const NAMED: [&str; 6] = [
        "board::hold(",
        "frame_of(",
        "board::window(",
        "board::screen(",
        "let frame =",
        "const FRAME: &str =",
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = BTreeSet::new();
    // The kittests in `tests/`, and those inside the crate that draw a state no public call
    // reaches (`src/frames_*.rs`).
    let files = ["tests", "src"].into_iter().flat_map(|dir| {
        std::fs::read_dir(root.join(dir))
            .expect("the folder reads")
            .map(|entry| entry.expect("a file").path())
    });
    for path in files.filter(|p| p.extension().is_some_and(|e| e == "rs")) {
        let text = std::fs::read_to_string(&path).expect("a test file reads");
        if !text.contains("board::hold(") {
            continue;
        }
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        // The first string literal after the call or the binding is the frame's name.
        for marker in NAMED {
            for part in code.split(marker).skip(1) {
                if let Some(name) = part.split('"').nth(1) {
                    out.insert(name.to_string());
                }
            }
        }
    }
    out
}

/// Every frame of the board has a kittest that draws it and holds the screen to the frame's
/// texts, or is named in `testing/frames/exceptions.json` with the reason no kittest can draw it
/// and the end-to-end scenario that does; an exception that a kittest now holds, or that names no
/// scenario of the frame, fails.
#[test]
fn every_frame_is_held_by_a_kittest_or_named_as_an_exception() {
    let board = json_in("frames", "board.json");
    let exceptions = json_in("frames", "exceptions.json");
    let exceptions = exceptions["exceptions"]
        .as_object()
        .expect("exceptions is a map");
    let coverage = json("coverage.json");
    let mut scenarios: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (scenario, spec) in coverage["scenarios"]
        .as_object()
        .expect("scenarios is a map")
    {
        for item in spec["covers"].as_array().expect("covers is a list") {
            if let Some(frame) = item.as_str().and_then(|i| i.strip_prefix("frame:")) {
                scenarios
                    .entry(frame.to_string())
                    .or_default()
                    .push(scenario.clone());
            }
        }
    }
    let held = held_frames();
    let mut failures = Vec::new();
    for frame in board["frames"].as_object().expect("frames").keys() {
        match (held.contains(frame), exceptions.get(frame)) {
            (true, Some(_)) => failures.push(format!("{frame} is held and still an exception")),
            (false, None) => failures.push(format!("{frame} is neither held nor an exception")),
            (false, Some(reason)) => {
                let named = reason["scenario"].as_str().unwrap_or("");
                let covered = scenarios
                    .get(frame)
                    .is_some_and(|s| s.iter().any(|c| c == named));
                if reason["why"].as_str().is_none_or(str::is_empty) || !covered {
                    failures.push(format!(
                        "{frame}: an exception names why and a scenario that covers the frame ({named:?} does not)"
                    ));
                }
            }
            (true, None) => {}
        }
    }
    for (frame, reason) in exceptions {
        let kind = reason["kind"].as_str().unwrap_or("");
        if !["page", "system", "design", "e2e"].contains(&kind) {
            failures.push(format!(
                "{frame}: an exception's kind is page, system, design or e2e, not {kind:?}"
            ));
        }
    }
    for frame in exceptions.keys() {
        if board["frames"].get(frame).is_none() {
            failures.push(format!(
                "{frame} is an exception of a frame the board lacks"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every known difference (`testing/frames/known.json`) names a frame of the board, a text the
/// frame draws or the screen draws, and a decision the file describes.
#[test]
fn every_known_difference_names_its_decision() {
    let known = json_in("frames", "known.json");
    let decisions = known["decisions"].as_object().expect("decisions is a map");
    let board = json_in("frames", "board.json");
    let mut failures = Vec::new();
    for (frame, kinds) in known["known"].as_object().expect("known is a map") {
        if board["frames"].get(frame).is_none() {
            failures.push(format!("{frame} is not a frame of the board"));
        }
        for (kind, texts) in kinds.as_object().expect("missing and moved") {
            for (text, decision) in texts.as_object().expect("texts") {
                let id = decision.as_str().unwrap_or("");
                if !decisions.contains_key(id) {
                    failures.push(format!(
                        "{frame} {kind} {text}: {id:?} is no decision of the file"
                    ));
                }
            }
        }
    }
    for (id, text) in decisions {
        if text.as_str().is_none_or(str::is_empty) {
            failures.push(format!("{id} has no description"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
