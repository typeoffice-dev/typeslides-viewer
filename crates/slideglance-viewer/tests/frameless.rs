//! The viewer run without its frame (embedding.md 「프레임 없는 뷰어」): only the slide area is
//! drawn, the commands are the viewer's own table run by identifier, what the bars would show
//! comes out as state and events, and the questions the dialogs ask are prompts answered by a
//! call.

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::commands::ViewerCommands;
use slideglance_viewer::commands::{Command, commands};
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::frameless::{
    ArgValue, CallArgs, CallError, FrameEvent, PromptKind, PromptReason, ShowEnd, ShowScreen,
    is_frame_command,
};
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::refusal::RefusalCore;
use slideglance_viewer::{View, Viewer};
use support::{Framed, deck_in, encrypted_pptx_in, framed, scratch, viewer_in};
use typecore_l10n::Language;

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// A viewer showing the canvas's test deck, frameless or not.
fn opened(name: &str, frameless: bool) -> Viewer {
    let dir = scratch(name);
    let deck = deck_in(&dir, "분기 보고");
    let mut v = viewer_in(&dir);
    v.set_frameless(frameless);
    v.open_path(&deck);
    support::opened(&mut v);
    v
}

fn drawn(v: Viewer) -> Harness<'static, Framed> {
    framed(v, Language::English, WINDOW)
}

fn call(h: &mut Harness<'_, Framed>, id: &str) -> Result<(), CallError> {
    call_with(h, id, &CallArgs::none())
}

fn call_with(h: &mut Harness<'_, Framed>, id: &str, args: &CallArgs) -> Result<(), CallError> {
    let ctx = h.ctx.clone();
    let result = h.state_mut().viewer.run_by_id(&ctx, id, args);
    h.run();
    result
}

fn events(h: &mut Harness<'_, Framed>) -> Vec<FrameEvent> {
    h.state_mut().viewer.take_events()
}

fn state_events(events: &[FrameEvent]) -> Vec<Vec<&'static str>> {
    events
        .iter()
        .filter_map(|e| match e {
            FrameEvent::State { changed, .. } => Some(changed.clone()),
            _ => None,
        })
        .collect()
}

/// Steps the harness and the viewer's logic until the presentation asked for was opened or
/// refused or a question is asked.
fn settle_open(h: &mut Harness<'_, Framed>) {
    let end = Instant::now() + Duration::from_secs(120);
    let ctx = h.ctx.clone();
    while h.state().viewer.opening_pending() {
        assert!(Instant::now() < end, "the presentation never opened");
        std::thread::sleep(Duration::from_millis(5));
        h.state_mut().viewer.logic(&ctx);
    }
    h.run();
}

#[test]
fn a_frameless_viewer_draws_the_slide_area_and_no_frame() {
    let framed_buttons = {
        let h = drawn(opened("frameless-framed", false));
        h.query_all_by_role(Role::Button).count()
    };
    let h = drawn(opened("frameless-bare", true));
    assert!(framed_buttons > 0, "the framed viewer has a toolbar");
    assert_eq!(h.query_all_by_role(Role::Button).count(), 0);
    assert_eq!(h.query_all_by_role(Role::MenuItem).count(), 0);
}

#[test]
fn the_commands_a_frameless_viewer_runs_are_the_viewers_own_table() {
    let mut framed = drawn(opened("frameless-table-a", false));
    let mut bare = drawn(opened("frameless-table-b", true));
    framed.state_mut().viewer.go_to(1);
    bare.state_mut().viewer.go_to(1);
    for spec in commands() {
        let (a, b) = (
            framed.state().viewer.enabled(spec.command),
            bare.state().viewer.enabled(spec.command),
        );
        match is_frame_command(spec.command) {
            true => assert!(!b, "{} acts on the frame", spec.id),
            false => assert_eq!(a, b, "{} is enabled alike", spec.id),
        }
    }
    let infos = bare.state().viewer.command_infos();
    assert!(infos.iter().all(|i| Command::from_id(i.id).is_some()));
    assert!(
        infos
            .iter()
            .all(|i| !is_frame_command(Command::from_id(i.id).unwrap()))
    );
    let next = infos.iter().find(|i| i.id == "next-slide").unwrap();
    assert!(next.enabled);
    assert!(!next.keys.is_empty(), "the default keys come with it");
    assert!(infos.iter().all(|i| i.id != "settings"));
}

#[test]
fn a_call_runs_the_command_or_says_why_it_did_not() {
    let mut h = drawn(opened("frameless-calls", true));
    assert_eq!(h.state().viewer.slide(), 0);
    call(&mut h, "next-slide").unwrap();
    assert_eq!(h.state().viewer.slide(), 1);
    call(&mut h, "previous-slide").unwrap();
    assert_eq!(h.state().viewer.slide(), 0);
    let zoom = h.state().viewer.frame_state().zoom;
    assert!(zoom.fit);
    call(&mut h, "zoom-in").unwrap();
    assert!(!h.state().viewer.frame_state().zoom.fit);
    call(&mut h, "zoom-fit").unwrap();
    assert!(h.state().viewer.frame_state().zoom.fit);

    let unknown = call(&mut h, "no-such-command").unwrap_err();
    assert_eq!(unknown.code(), "unknown-command");
    // A command of the frame: the viewer has it and a frameless one never runs it.
    assert_eq!(call(&mut h, "settings").unwrap_err().code(), "disabled");
    assert_eq!(call(&mut h, "presenter").unwrap_err().code(), "disabled");
    // The state it needs is not there: no hidden slide is shown.
    assert_eq!(call(&mut h, "unhide-slide").unwrap_err().code(), "disabled");
    assert_eq!(h.state().viewer.view(), View::Normal);
}

#[test]
fn a_show_runs_in_the_slide_area_and_a_number_goes_to_its_slide() {
    let mut h = drawn(opened("frameless-show", true));
    call(&mut h, "from-start").unwrap();
    assert!(h.state().viewer.view().is_show());
    assert_eq!(h.state().viewer.frame_state().mode.name(), "show");
    // The slide itself takes presses; no bar stands beside it.
    let buttons: Vec<_> = h
        .query_all_by_role(Role::Button)
        .map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(
        buttons,
        vec![Some("Slide 1".to_owned())],
        "no bar in the show"
    );
    let missing = call(&mut h, "go-to-number").unwrap_err();
    assert_eq!(missing.code(), "bad-arguments");
    call_with(
        &mut h,
        "go-to-number",
        &CallArgs::none().with("slide", ArgValue::Number(2.0)),
    )
    .unwrap();
    assert_eq!(h.state().viewer.showing(), Some(1));
    call(&mut h, "end-show").unwrap();
    assert_eq!(h.state().viewer.view(), View::Normal);
}

/// The slide area of a frameless viewer holds every text it draws whole, in every language and in
/// the windows the viewer opens: the normal view with a tool on, the grid of all slides and a show.
#[test]
fn the_slide_area_fits_in_every_language_and_window() {
    for (width, height) in [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)] {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height));
        pseudo::every_language(|language| {
            let name = format!("frameless-fits-{language:?}-{width}");
            let mut h = framed(opened(&name, true), language, (width, height));
            pseudo::assert_fits(h.output(), screen, &format!("normal, {language:?}"));
            call(&mut h, "pen").unwrap();
            pseudo::assert_fits(h.output(), screen, &format!("pen on, {language:?}"));
            call(&mut h, "sorter").unwrap();
            pseudo::assert_fits(h.output(), screen, &format!("grid, {language:?}"));
            call(&mut h, "normal").unwrap();
            call(&mut h, "from-start").unwrap();
            pseudo::assert_fits(h.output(), screen, &format!("show, {language:?}"));
        });
    }
}

#[test]
fn the_grid_of_all_slides_is_a_view_of_its_own_with_no_bar_around_it() {
    let mut h = drawn(opened("frameless-sorter", true));
    call(&mut h, "sorter").unwrap();
    assert_eq!(h.state().viewer.frame_state().mode.name(), "sorter");
    // The tiles are the grid; the toolbar and the status bar are not drawn.
    assert!(
        h.query_by_label("Open").is_none(),
        "no toolbar over the grid"
    );
    assert!(
        h.query_by_label("Zoom in").is_none(),
        "no status bar under the grid"
    );
    call(&mut h, "normal").unwrap();
    assert_eq!(h.state().viewer.frame_state().mode.name(), "normal");

    // In a show the grid covers the slide: the same command, drawn in the area.
    call(&mut h, "from-start").unwrap();
    call(&mut h, "all-slides").unwrap();
    assert!(h.state().viewer.view().is_show());
    call(&mut h, "all-slides").unwrap();
}

#[test]
fn the_state_event_names_the_fields_that_changed() {
    let mut h = drawn(opened("frameless-state", true));
    let first = events(&mut h);
    let states = state_events(&first);
    assert_eq!(states.len(), 1, "one state event for the frames so far");
    assert!(states[0].contains(&"slides") && states[0].contains(&"slide"));
    assert!(
        first
            .iter()
            .any(|e| matches!(e, FrameEvent::Opened { slides } if *slides > 1))
    );

    h.run();
    assert!(
        events(&mut h).is_empty(),
        "nothing changed, nothing is said"
    );

    call(&mut h, "next-slide").unwrap();
    assert_eq!(state_events(&events(&mut h)), vec![vec!["slide"]]);
    call(&mut h, "zoom-in").unwrap();
    assert_eq!(state_events(&events(&mut h)), vec![vec!["zoom"]]);
    call(&mut h, "from-current").unwrap();
    let changed = state_events(&events(&mut h)).concat();
    assert!(changed.contains(&"mode") && changed.contains(&"show"));
}

#[test]
fn hiding_a_slide_is_read_from_the_build_of_that_slide() {
    let mut h = drawn(opened("frameless-hidden", true));
    let before = h.state().viewer.frame_state().hidden;
    assert_eq!(before, vec![2]);
    h.state_mut().viewer.go_to(1);
    call(&mut h, "hide-slide").unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    let ctx = h.ctx.clone();
    while h.state().viewer.frame_state().hidden == before {
        assert!(Instant::now() < end, "the build never landed");
        std::thread::sleep(Duration::from_millis(5));
        h.state_mut().viewer.logic(&ctx);
        h.run();
    }
    assert_eq!(h.state().viewer.frame_state().hidden, vec![1, 2]);
    assert!(
        state_events(&events(&mut h))
            .iter()
            .any(|changed| changed.contains(&"hidden"))
    );
}

/// A viewer with nothing open asked to open the encrypted file, in a frameless viewer.
fn asked_for_password(dir: &Path) -> Harness<'static, Framed> {
    let file = encrypted_pptx_in(dir, "plan.pptx", "tika2026");
    let mut v = viewer_in(dir);
    v.set_frameless(true);
    v.open_path(&file);
    support::opened(&mut v);
    drawn(v)
}

#[test]
fn a_password_is_asked_as_a_prompt_and_answered_by_a_call() {
    let dir = scratch("frameless-password");
    let mut h = asked_for_password(&dir);
    let asked: Vec<_> = events(&mut h)
        .into_iter()
        .filter_map(|e| match e {
            FrameEvent::Prompt(p) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].kind, PromptKind::Password);
    assert_eq!(asked[0].file.as_deref(), Some("plan.pptx"));
    assert_eq!((asked[0].attempt, asked[0].reason), (Some(1), None));

    let wrong = CallArgs::none().with("password", ArgValue::Text("nope".into()));
    call_with(&mut h, "answer-password", &wrong).unwrap();
    settle_open(&mut h);
    let again: Vec<_> = events(&mut h)
        .into_iter()
        .filter_map(|e| match e {
            FrameEvent::Prompt(p) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(again.len(), 1, "a wrong password asks again");
    assert_eq!(
        (again[0].attempt, again[0].reason),
        (Some(2), Some(PromptReason::WrongPassword))
    );

    // A reply to another question is refused and leaves this one asked.
    let refused = call_with(
        &mut h,
        "answer-repair",
        &CallArgs::none().with("repair", ArgValue::Bool(true)),
    );
    assert_eq!(refused.unwrap_err().code(), "no-prompt");

    let right = CallArgs::none().with("password", ArgValue::Text("tika2026".into()));
    call_with(&mut h, "answer-password", &right).unwrap();
    settle_open(&mut h);
    let opened = events(&mut h);
    assert!(
        opened
            .iter()
            .any(|e| matches!(e, FrameEvent::Opened { slides } if *slides > 0)),
        "the file opened: {opened:?}"
    );
    assert!(h.state().viewer.presentation().is_some());
}

#[test]
fn cancel_dismisses_the_question_and_nothing_is_asked_after() {
    let dir = scratch("frameless-cancel");
    let mut h = asked_for_password(&dir);
    events(&mut h);
    call(&mut h, "cancel").unwrap();
    assert!(h.state().viewer.presentation().is_none());
    assert!(
        events(&mut h)
            .iter()
            .all(|e| !matches!(e, FrameEvent::Prompt(_)))
    );
    assert_eq!(call(&mut h, "cancel").unwrap_err().code(), "no-prompt");
}

#[test]
fn an_open_that_cannot_be_read_is_a_refusal_event() {
    let dir = scratch("frameless-refused");
    let not_a_deck = dir.join("empty");
    std::fs::create_dir_all(&not_a_deck).unwrap();
    let mut v = viewer_in(&dir);
    v.set_frameless(true);
    v.open_path(&not_a_deck);
    support::opened(&mut v);
    let mut h = drawn(v);
    let refused: Vec<_> = events(&mut h)
        .into_iter()
        .filter_map(|e| match e {
            FrameEvent::Refused(r) => Some(r),
            _ => None,
        })
        .collect();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].code, "not-a-presentation-folder");
}

#[test]
fn open_is_a_request_for_the_host_to_answer() {
    let mut h = drawn(opened("frameless-open", true));
    events(&mut h);
    call(&mut h, "open").unwrap();
    assert!(events(&mut h).contains(&FrameEvent::OpenRequest));
}

/// How many ink parts the presentation's first slide holds.
fn ink_parts(v: &Viewer) -> usize {
    v.presentation()
        .map_or(0, |d| slideglance_render::slide_inks(d, 0).len())
}

/// A pen stroke across the show's slide, at the share `y` of its height, by pointer events.
fn pen_stroke(h: &mut Harness<'static, Framed>, y: f32) {
    let margin = support::KITTEST_MARGIN;
    let (w, hh) = (WINDOW.0 - 2.0 * margin, WINDOW.1 - 2.0 * margin);
    let height = (w * 9.0 / 16.0).min(hh);
    let width = height * 16.0 / 9.0;
    let slide = egui::Rect::from_center_size(
        egui::pos2(WINDOW.0 / 2.0, WINDOW.1 / 2.0),
        egui::vec2(width, height),
    );
    let at = |x: f32, y: f32| slide.min + egui::vec2(x * slide.width(), y * slide.height());
    let points: Vec<egui::Pos2> = (0..=6)
        .map(|i| at(0.2 + 0.4 * i as f32 / 6.0, y + 0.002 * (i % 2) as f32))
        .collect();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(points[0]));
    h.run();
    h.event(button(points[0], true));
    h.run();
    for p in &points[1..] {
        h.event(egui::Event::PointerMoved(*p));
        h.step();
    }
    h.event(button(points[6], false));
    h.run();
}

#[test]
fn the_ink_of_a_show_is_asked_about_as_a_prompt_and_kept_by_a_call() {
    let dir = scratch("frameless-keep-ink");
    let file = support::pptx_in(&dir, "ink.pptx");
    let mut v = viewer_in(&dir);
    v.set_frameless(true);
    v.open_path(&file);
    support::opened(&mut v);
    let mut h = drawn(v);
    events(&mut h);
    call(&mut h, "from-start").unwrap();
    support::settle(&mut h, |s| &s.viewer);
    call(&mut h, "pen").unwrap();
    pen_stroke(&mut h, 0.5);
    call(&mut h, "end-show").unwrap();
    let asked: Vec<_> = events(&mut h)
        .into_iter()
        .filter_map(|e| match e {
            FrameEvent::Prompt(p) => Some(p.kind),
            _ => None,
        })
        .collect();
    assert_eq!(asked, vec![PromptKind::KeepInk]);
    assert!(
        h.state().viewer.view().is_show(),
        "the show waits for the answer"
    );

    let keep = CallArgs::none().with("keep", ArgValue::Bool(true));
    call_with(&mut h, "answer-keep-ink", &keep).unwrap();
    assert_eq!(h.state().viewer.view(), View::Normal);
    let end = Instant::now() + Duration::from_secs(60);
    let ctx = h.ctx.clone();
    while ink_parts(&h.state().viewer) == 0 {
        assert!(Instant::now() < end, "the ink was never written");
        std::thread::sleep(Duration::from_millis(5));
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
}

/// The test deck as a PPTX package that states a core properties part: a title and an author.
fn pptx_with_properties(dir: &Path) -> std::path::PathBuf {
    use std::io::{Cursor, Read, Write};
    let file = support::pptx_in(dir, "plan.pptx");
    let mut archive = zip::ZipArchive::new(Cursor::new(std::fs::read(&file).unwrap())).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for i in 0..archive.len() {
        let mut part = archive.by_index(i).unwrap();
        let name = part.name().unwrap().into_owned();
        let mut content = Vec::new();
        part.read_to_end(&mut content).unwrap();
        let text = || String::from_utf8(content.clone()).unwrap();
        if name == "_rels/.rels" {
            content = text()
                .replace(
                    "</Relationships>",
                    "<Relationship Id=\"rIdCore\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>",
                )
                .into_bytes();
        } else if name == "[Content_Types].xml" {
            content = text()
                .replace(
                    "</Types>",
                    "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>",
                )
                .into_bytes();
        }
        out.start_file(name, options).unwrap();
        out.write_all(&content).unwrap();
    }
    out.start_file("docProps/core.xml", options).unwrap();
    out.write_all(
        b"<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>Quarterly plan</dc:title><dc:creator>Ann</dc:creator></cp:coreProperties>",
    )
    .unwrap();
    std::fs::write(&file, out.finish().unwrap().into_inner()).unwrap();
    file
}

#[test]
fn a_package_states_its_properties_and_a_folder_states_none() {
    let dir = scratch("frameless-properties");
    let mut v = viewer_in(&dir);
    v.set_frameless(true);
    v.open_path(&pptx_with_properties(&dir));
    support::opened(&mut v);
    let properties = v.properties().expect("the package states properties");
    assert_eq!(properties.title.as_deref(), Some("Quarterly plan"));
    assert_eq!(properties.author.as_deref(), Some("Ann"));
    assert_eq!(properties.subject, None);
    assert!(v.problems().is_empty(), "the deck builds clean");

    let folder = opened("frameless-properties-folder", true);
    assert_eq!(folder.properties(), None);
}

#[test]
fn every_command_of_the_table_runs_or_is_refused_with_a_reason() {
    use slideglance_viewer::frameless::{Disposition, disposition};
    let mut h = drawn(opened("frameless-disposition", true));
    let (mut runs, mut refused) = (0, 0);
    for spec in commands() {
        match disposition(spec.command) {
            Disposition::Runs => {
                runs += 1;
                assert!(
                    h.state()
                        .viewer
                        .command_infos()
                        .iter()
                        .any(|i| i.id == spec.id),
                    "{} runs and a host lists it",
                    spec.id
                );
            }
            Disposition::Frame(reason) | Disposition::Host(reason) => {
                refused += 1;
                assert!(reason.len() > 10, "{} is refused with a reason", spec.id);
                assert_eq!(
                    call(&mut h, spec.id).unwrap_err().code(),
                    "disabled",
                    "{} is refused",
                    spec.id
                );
                assert!(
                    h.state()
                        .viewer
                        .command_infos()
                        .iter()
                        .all(|i| i.id != spec.id),
                    "{} is not listed to a host",
                    spec.id
                );
            }
        }
    }
    assert_eq!(
        runs + refused,
        commands().count(),
        "every row is classified"
    );
    assert!(
        runs > 40 && refused > 15,
        "{runs} run, {refused} are refused"
    );
}

/// What a frameless viewer tells its host of the ink: the tool that is on in the state, each
/// stroke finished as an event with its points in slide pixels, how the session answered the edit
/// that kept it, and the package of a presentation opened from memory exported with the ink in it.
#[test]
fn the_ink_is_told_to_the_host_and_exported_with_the_package() {
    let dir = scratch("frameless-ink-events");
    let package = std::fs::read(support::pptx_in(&dir, "ink.pptx")).unwrap();
    let mut v = Viewer::default();
    v.set_frameless(true);
    assert!(v.open_bytes("ink.pptx", package, Some(support::common::app_fonts())));
    support::opened(&mut v);
    let mut h = drawn(v);
    events(&mut h);
    assert!(h.state().viewer.frame_state().ink.is_none());
    assert!(!h.state().viewer.frame_state().dirty);
    call(&mut h, "from-start").unwrap();
    support::settle(&mut h, |s| &s.viewer);
    call(&mut h, "pen").unwrap();
    let ink = h.state().viewer.frame_state().ink.expect("the pen is on");
    assert_eq!(
        (ink.tool, ink.width, ink.color),
        ("pen", "medium", [0xD1, 0x34, 0x38])
    );
    pen_stroke(&mut h, 0.5);
    let told = events(&mut h);
    let strokes: Vec<_> = told
        .iter()
        .filter_map(|e| match e {
            FrameEvent::Ink(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(strokes.len(), 1, "{told:?}");
    assert_eq!((strokes[0].tool, strokes[0].slide), ("pen", 0));
    assert!(strokes[0].points.len() >= 4 && strokes[0].points.len() % 2 == 0);
    assert!(
        state_events(&told).concat().contains(&"ink"),
        "the tool on is a state"
    );

    // The show's ink is kept in the presentation when the question is answered, and the
    // session's answer is told: it lives in the memory of the page.
    call(&mut h, "end-show").unwrap();
    let keep = CallArgs::none().with("keep", ArgValue::Bool(true));
    call_with(&mut h, "answer-keep-ink", &keep).unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    let ctx = h.ctx.clone();
    let mut saved = Vec::new();
    while ink_parts(&h.state().viewer) == 0 {
        assert!(Instant::now() < end, "the ink was never written");
        std::thread::sleep(Duration::from_millis(5));
        h.state_mut().viewer.logic(&ctx);
        h.step();
        saved.extend(events(&mut h));
    }
    saved.extend(events(&mut h));
    assert!(
        saved.iter().any(|e| matches!(
            e,
            FrameEvent::InkSaved {
                saved: "memory",
                ..
            }
        )),
        "{saved:?}"
    );
    assert!(h.state().viewer.frame_state().dirty);
    assert!(
        state_events(&saved).concat().contains(&"dirty") || h.state().viewer.frame_state().dirty
    );
    let written = h.state_mut().viewer.export_pptx().unwrap();
    assert!(
        written
            .bytes
            .windows(b"ppt/ink/ink".len())
            .any(|w| w == b"ppt/ink/ink"),
        "the exported package holds the ink"
    );
    assert!(!h.state().viewer.frame_state().dirty, "exported");
}

/// A tool called in the normal view of a frameless viewer opens no ink bar: the bar is the
/// frame's, the host draws its own, and the stroke still reaches the slide.
#[test]
fn an_ink_tool_in_the_normal_view_draws_no_bar() {
    let mut h = drawn(opened("frameless-ink-no-bar", true));
    events(&mut h);
    call(&mut h, "pen").unwrap();
    assert!(
        h.state().viewer.frame_state().ink.is_some(),
        "the pen is on"
    );
    assert_eq!(
        h.query_all_by_role(Role::Button).count(),
        0,
        "no bar over the slide"
    );
    assert!(
        h.query_by_label("Pen").is_none(),
        "no button of the ink bar"
    );
}

/// The options of an ink tool ride on its call: they are checked before the tool turns on and
/// given to it after, the state says what they set, and a stroke drawn after is drawn with them.
#[test]
fn the_options_of_an_ink_tool_ride_on_its_call() {
    let dir = scratch("frameless-ink-options");
    let package = std::fs::read(support::pptx_in(&dir, "ink.pptx")).unwrap();
    let mut v = Viewer::default();
    v.set_frameless(true);
    assert!(v.open_bytes("ink.pptx", package, Some(support::common::app_fonts())));
    support::opened(&mut v);
    let mut h = drawn(v);
    events(&mut h);
    call(&mut h, "from-start").unwrap();
    support::settle(&mut h, |s| &s.viewer);
    let text = |s: &str| ArgValue::Text(s.to_owned());
    for (name, value) in [
        ("color", text("red")),
        ("color", text("#12345")),
        ("width", text("huge")),
        ("eraserSize", ArgValue::Number(3.0)),
        ("shapes", text("yes")),
        ("inkTarget", text("cloud")),
    ] {
        let bad = CallArgs::none().with(name, value);
        assert!(
            matches!(call_with(&mut h, "pen", &bad), Err(CallError::BadArguments { name: n, .. }) if n == name),
            "{name}"
        );
        assert!(
            h.state().viewer.frame_state().ink.is_none(),
            "{name}: the tool stays off"
        );
    }
    let options = CallArgs::none()
        .with("color", text("#00ff7f"))
        .with("width", text("thick"))
        .with("shapes", ArgValue::Bool(true))
        .with("straightLine", ArgValue::Bool(true))
        .with("holdToStraighten", ArgValue::Bool(false))
        .with("snapToText", ArgValue::Bool(false))
        .with("touch", ArgValue::Bool(false))
        .with("eraserSize", text("large"))
        .with("inkTarget", text("host"));
    call_with(&mut h, "highlighter", &options).unwrap();
    let ink = h
        .state()
        .viewer
        .frame_state()
        .ink
        .expect("the highlighter is on");
    assert_eq!(
        (
            ink.tool,
            ink.color,
            ink.width,
            ink.shapes,
            ink.straight_line
        ),
        ("highlighter", [0x00, 0xFF, 0x7F], "thick", true, true)
    );
    assert!(!ink.hold_to_straighten && !ink.snap_to_text && !ink.touch);
    assert_eq!(ink.target.name(), "host");
    // The pen keeps its own colour: the colour went to the highlighter.
    call(&mut h, "pen").unwrap();
    assert_eq!(
        h.state().viewer.frame_state().ink.unwrap().color,
        [0xD1, 0x34, 0x38]
    );
    call(&mut h, "pen-off").unwrap();
    assert!(h.state().viewer.frame_state().ink.is_none());
}

/// How many ink parts the presentation's first slide holds, read again after a wait for the
/// session's write.
fn wait_parts(h: &mut Harness<'static, Framed>, parts: usize) {
    let end = Instant::now() + Duration::from_secs(60);
    let ctx = h.ctx.clone();
    while ink_parts(&h.state().viewer) != parts {
        assert!(Instant::now() < end, "the ink parts never became {parts}");
        std::thread::sleep(Duration::from_millis(5));
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
}

/// With `inkTarget` `host` the viewer writes nothing into the presentation: a stroke is an event,
/// is held and shown by the viewer, is undone and done again, and is given back whole to be shown
/// again; with the default target the same stroke is one edit the session answers.
#[test]
fn the_target_of_the_ink_decides_whether_a_stroke_is_written() {
    let dir = scratch("frameless-ink-target");
    let package = std::fs::read(support::pptx_in(&dir, "ink.pptx")).unwrap();
    let mut v = Viewer::default();
    v.set_frameless(true);
    assert!(v.open_bytes("ink.pptx", package, Some(support::common::app_fonts())));
    support::opened(&mut v);
    let mut h = framed(v, Language::Korean, WINDOW);
    let slide = h.get_by_label("슬라이드 1").rect();
    events(&mut h);

    let host = CallArgs::none().with("inkTarget", ArgValue::Text("host".to_owned()));
    call_with(&mut h, "pen", &host).unwrap();
    support::pointer::drag(&mut h, &support::pointer::line(slide, 0.2, 0.6, 0.5));
    let told = events(&mut h);
    assert_eq!(
        told.iter()
            .filter(|e| matches!(e, FrameEvent::Ink(_)))
            .count(),
        1,
        "{told:?}"
    );
    assert!(
        !told
            .iter()
            .any(|e| matches!(e, FrameEvent::InkSaved { .. })),
        "nothing was asked of the session"
    );
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(
        ink_parts(&h.state().viewer),
        0,
        "the presentation is as it was"
    );
    assert!(!h.state().viewer.frame_state().dirty);
    let held = h.state().viewer.held_strokes(0);
    assert_eq!(held.len(), 1);
    assert_eq!((held[0].tool, held[0].width), ("pen", "medium"));

    // Undone and done again.
    assert!(h.state().viewer.frame_state().can_undo);
    call(&mut h, "undo-ink").unwrap();
    assert!(h.state().viewer.held_strokes(0).is_empty());
    assert!(h.state().viewer.frame_state().can_redo);
    call(&mut h, "redo-ink").unwrap();
    assert_eq!(h.state().viewer.held_strokes(0), held);

    // Given back whole, to be shown where it stood.
    call(&mut h, "clear-ink").unwrap();
    assert!(h.state().viewer.held_strokes(0).is_empty());
    assert!(h.state_mut().viewer.set_held_strokes(0, &held));
    assert_eq!(h.state().viewer.held_strokes(0), held);
    assert!(!h.state_mut().viewer.set_held_strokes(99, &held));
    assert_eq!(ink_parts(&h.state().viewer), 0);

    // The default target is one edit the session answers.
    let deck = CallArgs::none().with("inkTarget", ArgValue::Text("deck".to_owned()));
    call_with(&mut h, "pen", &deck).unwrap();
    support::pointer::drag(&mut h, &support::pointer::line(slide, 0.2, 0.6, 0.7));
    wait_parts(&mut h, 1);
    assert!(h.state().viewer.frame_state().dirty);

    // Undone, the presentation is as it was opened and holds nothing to export; done again, it
    // does.
    call(&mut h, "undo-ink").unwrap();
    wait_parts(&mut h, 0);
    support::settle(&mut h, |s| &s.viewer);
    let undone = h.state().viewer.frame_state();
    assert!(!undone.dirty && !undone.can_undo && undone.can_redo);
    call(&mut h, "redo-ink").unwrap();
    wait_parts(&mut h, 1);
    support::settle(&mut h, |s| &s.viewer);
    assert!(h.state().viewer.frame_state().dirty);
}

#[test]
fn a_show_tells_its_slide_step_screen_tool_and_end() {
    let mut h = drawn(opened("frameless-show-state", true));
    assert!(h.state().viewer.frame_state().show.is_none());
    events(&mut h);
    call(&mut h, "from-start").unwrap();
    let started = events(&mut h);
    let show = h.state().viewer.frame_state().show.expect("a show");
    assert_eq!((show.slide, show.step), (Some(0), 0));
    assert!(show.steps >= 1, "the slide's steps are counted");
    assert_eq!((show.screen, show.tool, show.grid), (None, "arrow", false));
    assert!(show.media.is_empty() && show.digits.is_empty());
    assert!(
        started
            .iter()
            .any(|e| matches!(e, FrameEvent::Show { slide: 0, step: 0 })),
        "{started:?}"
    );

    call(&mut h, "black-screen").unwrap();
    assert_eq!(
        h.state().viewer.frame_state().show.unwrap().screen,
        Some(ShowScreen::Black)
    );
    let events_now = events(&mut h);
    assert!(
        state_events(&events_now)
            .iter()
            .any(|changed| changed.contains(&"show")),
        "a screen is a change of the show"
    );
    assert!(
        !events_now
            .iter()
            .any(|e| matches!(e, FrameEvent::Show { .. })),
        "the slide and step did not move"
    );
    call(&mut h, "black-screen").unwrap();
    call(&mut h, "laser").unwrap();
    assert_eq!(h.state().viewer.frame_state().show.unwrap().tool, "laser");
    call(&mut h, "laser").unwrap();
    call(&mut h, "all-slides").unwrap();
    assert!(h.state().viewer.frame_state().show.unwrap().grid);
    call(&mut h, "all-slides").unwrap();

    call_with(
        &mut h,
        "go-to-number",
        &CallArgs::none().with("slide", ArgValue::Number(2.0)),
    )
    .unwrap();
    let moved = events(&mut h);
    assert!(
        moved
            .iter()
            .any(|e| matches!(e, FrameEvent::Show { slide: 1, .. })),
        "{moved:?}"
    );
    call(&mut h, "end-show").unwrap();
    let ended = events(&mut h);
    assert!(
        ended
            .iter()
            .any(|e| matches!(e, FrameEvent::ShowEnded(ShowEnd::Api))),
        "{ended:?}"
    );
    assert!(h.state().viewer.frame_state().show.is_none());
}

#[test]
fn a_show_leaves_by_the_end_screen_and_by_a_key_for_other_reasons() {
    let mut h = drawn(opened("frameless-show-end", true));
    call(&mut h, "from-start").unwrap();
    events(&mut h);
    // Escape from a key is the show's own end.
    let ctx = h.ctx.clone();
    h.state_mut()
        .viewer
        .run(&ctx, Command::Product(ViewerCommand::EndShow));
    h.run();
    let ended = events(&mut h);
    assert!(
        ended
            .iter()
            .any(|e| matches!(e, FrameEvent::ShowEnded(ShowEnd::Escape))),
        "{ended:?}"
    );
    // Forward from the end screen ends it.
    call(&mut h, "from-start").unwrap();
    call(&mut h, "last-slide").unwrap();
    let mut guard = 0;
    while h
        .state()
        .viewer
        .frame_state()
        .show
        .is_some_and(|s| s.slide.is_some())
    {
        call(&mut h, "next").unwrap();
        guard += 1;
        assert!(guard < 100, "the show never reached its end screen");
    }
    events(&mut h);
    call(&mut h, "next").unwrap();
    let ended = events(&mut h);
    assert!(
        ended
            .iter()
            .any(|e| matches!(e, FrameEvent::ShowEnded(ShowEnd::End))),
        "{ended:?}"
    );
    // The browser leaving full screen ends a show for that reason.
    call(&mut h, "from-start").unwrap();
    events(&mut h);
    h.state_mut().viewer.end_show_for_fullscreen();
    h.run();
    let ended = events(&mut h);
    assert!(
        ended
            .iter()
            .any(|e| matches!(e, FrameEvent::ShowEnded(ShowEnd::Fullscreen))),
        "{ended:?}"
    );
}

#[test]
fn a_presenter_pane_reads_the_slide_the_next_press_and_the_notes() {
    let mut h = drawn(opened("frameless-presenter", true));
    assert!(h.state_mut().viewer.presenter_data().is_none());
    call(&mut h, "from-start").unwrap();
    let data = h.state_mut().viewer.presenter_data().expect("a show");
    assert_eq!((data.slide, data.step), (Some(0), 0));
    assert!(data.steps >= 1);
    assert!(data.next.is_some(), "the next press shows something");
    call(&mut h, "last-slide").unwrap();
    let last = h.state_mut().viewer.presenter_data().expect("a show");
    assert!(last.slide.is_some_and(|slide| slide > 0));
    assert!(last.elapsed_ms == 0 || last.slide_ms <= last.elapsed_ms);
}

/// Presses and releases `key` in the harness, then runs its frames.
fn tap(h: &mut Harness<'_, Framed>, key: egui::Key) {
    for pressed in [true, false] {
        h.event(egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run();
}

/// The show state a host reads: each tool by its name, the number typed before Return and the
/// magnified slide, each field read from the show's own tools.
#[test]
fn the_show_state_names_each_tool_the_typed_number_and_the_zoom() {
    let mut h = drawn(opened("frameless-show-fields", true));
    call(&mut h, "from-start").unwrap();
    for (id, tool) in [
        ("pen", "pen"),
        ("pencil", "pencil"),
        ("highlighter", "highlighter"),
        ("eraser", "eraser"),
        ("part-eraser", "part-eraser"),
        ("segment-eraser", "segment-eraser"),
        ("ink-select", "ink-select"),
        ("laser", "laser"),
        ("slide-zoom", "zoom"),
        ("pen-off", "arrow"),
    ] {
        call(&mut h, id).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let now = h.state().viewer.frame_state().show.expect("a show").tool;
        assert_eq!(now, tool, "after {id}");
    }

    // A number typed before Return is told as typed, and a key that is not a digit drops it.
    assert_eq!(h.state().viewer.frame_state().show.unwrap().digits, "");
    tap(&mut h, egui::Key::Num2);
    tap(&mut h, egui::Key::Num5);
    assert_eq!(h.state().viewer.frame_state().show.unwrap().digits, "25");
    tap(&mut h, egui::Key::Enter);
    let after = h.state().viewer.frame_state().show.unwrap();
    assert_eq!(after.digits, "", "Return takes the number");
    assert!(
        after.slide.is_some_and(|slide| slide > 0),
        "and goes to its slide"
    );

    // A press with the zoom tool magnifies the slide; the zoom button again leaves it.
    assert!(!after.zoomed);
    call(&mut h, "slide-zoom").unwrap();
    let at = egui::pos2(640.0, 400.0);
    h.event(egui::Event::PointerMoved(at));
    h.step();
    for pressed in [true, false] {
        h.event(support::pointer::button(at, pressed));
        h.step();
    }
    h.run();
    assert!(h.state().viewer.frame_state().show.unwrap().zoomed);
    call(&mut h, "slide-zoom").unwrap();
    assert!(!h.state().viewer.frame_state().show.unwrap().zoomed);
}
