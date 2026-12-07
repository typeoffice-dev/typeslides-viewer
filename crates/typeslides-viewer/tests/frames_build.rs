//! The build and outside-change frames of the mockup's 「뷰어」 group, each drawn by the viewer in
//! the state the frame shows and kept as a snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1`
//! writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 빌드하지 못한 프레젠테이션」 | `build_failed` |
//! | 「뷰어 · 빌드하지 못한 프레젠테이션 · 편집기에서 열기」 | `build_failed_editor` |
//! | 「뷰어 · 편집기에서 열지 못함」 | `build_editor_failed` |
//! | 「뷰어 · 슬라이드 없는 프레젠테이션」 | `build_no_slides` |
//! | 「뷰어 · 그리지 못한 슬라이드」 | `build_slide_failed` |
//! | 「뷰어 · 프레젠테이션 폴더가 없어짐」 | `build_folder_gone` |
//! | 「뷰어 · PPTX 파일이 없어짐」 | `build_pptx_gone` |
//!
//! The states are the real ones: the canvas's test deck with a value its schema refuses, with
//! no slide, exported to a PPTX file whose second slide names a colour no table holds, and the
//! folder or the file moved away after it opened. The writer's name is read from a lock file
//! held the way a writer holds it.

#[path = "support/pseudo.rs"]
mod pseudo;
mod support;

use std::io;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Rect, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use image::{ImageFormat, Rgba, RgbaImage};
use support::{common, deck_in, hold_lock, pptx_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::editor::EditorHost;
use typecore_app::hosts::HostsCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::{Args, Language, Localizer};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typecore_look::widgets::MessageKind;
use typeslides_panels::keys::VIEWER_SLIDES_SHOWN;
use typeslides_viewer::{PdfExportError, Viewer, resources};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The windows the fit run draws each frame in.
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

struct State {
    viewer: Viewer,
    ready: bool,
}

fn harness_in(mut viewer: Viewer, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    viewer.set_language(language);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    let mut harness = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(size.0, size.1))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    ui.ctx().set_os(egui::os::OperatingSystem::Mac);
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

fn harness(viewer: Viewer) -> Harness<'static, State> {
    harness_in(viewer, Language::Korean, WINDOW)
}

/// Replaces `from` with `to` once in the file `path`.
fn edit(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{} has no {from:?}", path.display());
    std::fs::write(path, text.replacen(from, to, 1)).unwrap();
}

/// A viewer of `dir`'s app data with `path` opened.
fn opened(dir: &Path, path: &Path) -> Viewer {
    let mut viewer = viewer_in(dir);
    viewer.open_path(path);
    support::opened(&mut viewer);
    viewer
}

/// Runs `viewer`'s logic until `done` holds of it.
fn until(viewer: &mut Viewer, done: impl Fn(&Viewer) -> bool) {
    let ctx = egui::Context::default();
    let end = Instant::now() + Duration::from_secs(60);
    while !done(viewer) {
        assert!(Instant::now() < end, "the viewer never came to the state");
        sleep(Duration::from_millis(10));
        viewer.logic(&ctx);
    }
}

/// The canvas's test deck with its second slide's shape `down` given a geometry the schema does
/// not list: the deck does not build, and the error stands on slide 2 by the shape's words.
fn failed_deck(dir: &Path) -> PathBuf {
    let deck = deck_in(dir, "분기 보고");
    edit(
        &deck.join("slides/columns.tsx"),
        r#"<Shape key="down" geometry="rect""#,
        r#"<Shape key="down" geometry="no-such-geometry""#,
    );
    deck
}

fn build_failed_state(dir: &Path) -> Viewer {
    let deck = failed_deck(dir);
    opened(dir, &deck)
}

fn no_slides_state(dir: &Path) -> Viewer {
    let deck = deck_in(dir, "분기 보고");
    let entry = deck.join("deck.tsx");
    edit(
        &entry,
        "    <Words />\n    <Columns />\n    <Aside />\n",
        "",
    );
    edit(&entry, "import Words from \"./slides/words\";\n", "");
    edit(&entry, "import Columns from \"./slides/columns\";\n", "");
    edit(&entry, "import Aside from \"./slides/aside\";\n", "");
    opened(dir, &deck)
}

/// The canvas's test deck as a PPTX file whose second slide fills its first shape with a
/// preset colour no table holds: the file reads, and that slide cannot be drawn.
fn failing_pptx(dir: &Path) -> PathBuf {
    let file = pptx_in(dir, "분기 보고.pptx");
    let bytes = std::fs::read(&file).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let mut changed = false;
    for i in 0..archive.len() {
        let mut part = archive.by_index(i).unwrap();
        let path = part.name().unwrap().into_owned();
        let mut content = Vec::new();
        part.read_to_end(&mut content).unwrap();
        if path == "ppt/slides/slide2.xml" {
            let xml = String::from_utf8(content).unwrap();
            let at = xml.find("<p:spPr>").expect("slide 2 has a shape");
            let mut patched = xml.clone();
            patched.insert_str(
                at + "<p:spPr>".len(),
                r#"<a:solidFill><a:prstClr val="noSuchColour"/></a:solidFill>"#,
            );
            changed = true;
            content = patched.into_bytes();
        }
        out.start_file(path, SimpleFileOptions::default()).unwrap();
        out.write_all(&content).unwrap();
    }
    assert!(changed, "the PPTX has a second slide");
    std::fs::write(&file, out.finish().unwrap().into_inner()).unwrap();
    file
}

fn slide_failed_state(dir: &Path) -> Viewer {
    let file = failing_pptx(dir);
    let mut viewer = opened(dir, &file);
    viewer.go_to(1);
    viewer
}

fn folder_gone_state(dir: &Path) -> Viewer {
    let deck = deck_in(dir, "분기 보고");
    let mut viewer = opened(dir, &deck);
    std::fs::rename(&deck, dir.join("옮긴 곳")).unwrap();
    until(&mut viewer, gone_bar);
    viewer
}

fn pptx_gone_state(dir: &Path) -> Viewer {
    let file = pptx_in(dir, "Plan 2026.pptx");
    let mut viewer = opened(dir, &file);
    std::fs::remove_file(&file).unwrap();
    until(&mut viewer, gone_bar);
    viewer
}

/// Whether `viewer` shows an error bar: the one of a folder or a file gone.
fn gone_bar(viewer: &Viewer) -> bool {
    viewer.bar().is_some_and(|b| b.kind == MessageKind::Error)
}

/// The editor app the viewer hands a folder to: whether it is installed, whether it refuses the
/// folder, and the folders it was handed.
struct Editor {
    installed: bool,
    refuses: bool,
    handed: Mutex<Vec<PathBuf>>,
}

impl Editor {
    fn new(installed: bool, refuses: bool) -> Arc<Editor> {
        Arc::new(Editor {
            installed,
            refuses,
            handed: Mutex::new(Vec::new()),
        })
    }
}

impl EditorHost for Editor {
    fn installed(&self) -> bool {
        self.installed
    }

    fn open(&self, deck: &Path) -> io::Result<()> {
        self.handed.lock().unwrap().push(deck.to_path_buf());
        if self.refuses {
            Err(io::Error::other("the editor did not take the folder"))
        } else {
            Ok(())
        }
    }
}

/// The build failure of `build_failed_state` with an editor installed.
fn build_failed_editor_state(dir: &Path) -> Viewer {
    let mut viewer = build_failed_state(dir);
    viewer.set_editor_host(Editor::new(true, false));
    viewer
}

/// What the frames of a failed build say of their example presentation: its errors and their count
/// are the test deck's own.
fn build_errors() -> support::board::Options {
    support::board::Options::new().ignore(&[
        "슬라이드 3의 내용을*",
        "슬라이드 3 · *",
        "차트에 표시할 데이터가*",
        "오류 *",
    ])
}

/// Makes the state a frame draws in a folder of its own.
type MakeState = fn(&Path) -> Viewer;

const FRAMES: &[(&str, MakeState)] = &[
    ("build_failed", build_failed_state),
    ("build_failed_editor", build_failed_editor_state),
    ("build_no_slides", no_slides_state),
    ("build_slide_failed", slide_failed_state),
    ("build_folder_gone", folder_gone_state),
    ("build_pptx_gone", pptx_gone_state),
];

#[test]
fn build_failed() {
    let mut h = harness(build_failed_state(&scratch("frame-build-failed")));
    assert!(h.state().viewer.presentation().is_none());
    h.get_by_label("프레젠테이션을 만들지 못했습니다");
    h.get_by_label("오류 1");
    let error = h.get_by_label("고를 수 있는 값이 아닙니다.");
    let _ = error;
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("build_failed");
}

/// 「편집기에서 열기」 stands under the hint when the app has an editor host that finds the editor
/// installed (viewer.md 「상태와 문구」 빌드하지 못함), and nowhere else.
#[test]
fn build_failed_editor() {
    let frame = "뷰어 · 빌드하지 못한 프레젠테이션 · 편집기에서 열기";
    let mut h = harness_in(
        build_failed_editor_state(&scratch("frame-build-editor")),
        Language::Korean,
        support::board::window(frame),
    );
    h.get_by_label("프레젠테이션을 만들지 못했습니다");
    h.get_by_label("편집기에서 열기");
    support::settle(&mut h, |s| &s.viewer);
    support::board::hold(&mut h, frame, &build_errors());
    h.snapshot("build_failed_editor");
}

#[test]
fn the_hand_off_is_not_offered_without_an_editor_host_or_an_installed_editor() {
    let dir = scratch("frame-build-no-editor");
    let without_host = harness(build_failed_state(&dir));
    assert!(without_host.query_by_label("편집기에서 열기").is_none());
    let mut absent = build_failed_state(&scratch("frame-build-editor-absent"));
    absent.set_editor_host(Editor::new(false, false));
    let h = harness(absent);
    h.get_by_label("프레젠테이션을 만들지 못했습니다");
    assert!(h.query_by_label("편집기에서 열기").is_none());
}

/// A press hands the folder shown to the editor, once, and says nothing when the editor takes it.
#[test]
fn a_press_hands_the_presentation_folder_to_the_editor() {
    let dir = scratch("frame-build-hand-over");
    let deck = failed_deck(&dir);
    let editor = Editor::new(true, false);
    let mut viewer = opened(&dir, &deck);
    viewer.set_editor_host(editor.clone());
    let mut h = harness(viewer);
    h.get_by_label("편집기에서 열기").click();
    h.run();
    let handed = editor.handed.lock().unwrap().clone();
    assert_eq!(handed, vec![std::fs::canonicalize(&deck).unwrap()]);
    assert!(h.state().viewer.bar().is_none());
}

/// An editor that does not take the folder is an error bar naming the presentation; the page
/// of the build failure stays.
#[test]
fn an_editor_that_does_not_take_the_folder_is_an_error_bar() {
    let dir = scratch("frame-build-editor-failed");
    let deck = failed_deck(&dir);
    let mut viewer = opened(&dir, &deck);
    viewer.set_editor_host(Editor::new(true, true));
    let frame = "뷰어 · 편집기에서 열지 못함";
    let mut h = harness_in(viewer, Language::Korean, support::board::window(frame));
    h.get_by_label("편집기에서 열기").click();
    h.run();
    let state = h.state();
    let bar = state.viewer.bar().expect("a bar");
    assert_eq!(bar.kind, MessageKind::Error);
    assert_eq!(
        state.viewer.text(&bar.message).as_str(),
        "편집기에서 「분기 보고」 프레젠테이션을 열지 못했습니다."
    );
    h.get_by_label("프레젠테이션을 만들지 못했습니다");
    support::settle(&mut h, |s| &s.viewer);
    support::board::hold(&mut h, frame, &build_errors());
    h.snapshot("build_editor_failed");
}

/// The error list says where each error stands as the reader finds it: the slide and the
/// shape's words, never a file or a source position.
#[test]
fn a_build_error_is_placed_on_its_slide_by_its_words() {
    let h = harness(build_failed_state(&scratch("frame-build-placed")));
    let row = h.get_by_label("고를 수 있는 값이 아닙니다.");
    let place = row.accesskit_node().description();
    assert_eq!(place.as_deref(), Some("슬라이드 2 · Down the column"));
}

/// Once the source is fixed, the folder watched builds it and the slides are shown.
#[test]
fn a_fixed_source_builds_and_shows_the_slides() {
    let dir = scratch("frame-build-fixed");
    let deck = failed_deck(&dir);
    let mut viewer = opened(&dir, &deck);
    assert!(viewer.presentation().is_none());
    edit(
        &deck.join("slides/columns.tsx"),
        r#"geometry="no-such-geometry""#,
        r#"geometry="rect""#,
    );
    until(&mut viewer, |v| v.presentation().is_some());
    assert_eq!(viewer.presentation().unwrap().slides.len(), 3);
}

/// A deck that built once and then breaks keeps its slides and says which slide is being
/// fixed (「다시 빌드가 깨짐」).
#[test]
fn a_broken_rebuild_keeps_the_slides_and_names_the_slide() {
    let dir = scratch("frame-build-broken");
    let deck = deck_in(&dir, "분기 보고");
    let mut viewer = opened(&dir, &deck);
    viewer.set_language(Language::Korean);
    edit(
        &deck.join("slides/columns.tsx"),
        r#"<Shape key="down" geometry="rect""#,
        r#"<Shape key="down" geometry="no-such-geometry""#,
    );
    until(&mut viewer, |v| v.bar().is_some());
    assert!(viewer.presentation().is_some());
    let bar = viewer.bar().unwrap();
    assert_eq!(bar.kind, MessageKind::Warning);
    assert_eq!(
        viewer.text(&bar.message).as_str(),
        "슬라이드 2를 고치는 중이라 마지막으로 만든 슬라이드를 표시합니다."
    );
}

#[test]
fn no_slides() {
    let mut h = harness(no_slides_state(&scratch("frame-build-no-slides")));
    assert_eq!(
        h.state().viewer.presentation().map(|d| d.slides.len()),
        Some(0)
    );
    h.get_by_label("이 프레젠테이션에는 슬라이드가 없습니다");
    h.get_by_label("슬라이드 0/0");
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("build_no_slides");
}

#[test]
fn slide_failed() {
    let mut h = harness(slide_failed_state(&scratch("frame-build-slide-failed")));
    support::settle(&mut h, |s| &s.viewer);
    h.get_by_label("슬라이드 2를 그리지 못했습니다");
    assert!(h.state().viewer.slide_problem().is_some());
    h.snapshot("build_slide_failed");
}

/// A PDF export meeting a slide the renderer cannot draw stops at that slide and says which
/// one: the slides before it were drawn, none after it was.
#[test]
fn an_export_stops_at_the_slide_that_cannot_be_drawn_and_says_which() {
    let dir = scratch("frame-build-export-stops");
    let file = failing_pptx(&dir);
    let viewer = opened(&dir, &file);
    let snapshot = viewer.pdf_snapshot(true).unwrap();
    assert_eq!(snapshot.page_count(), 3);
    let mut steps = Vec::new();
    let stopped = snapshot.export_with(&mut |drawn| {
        steps.push(drawn);
        true
    });
    match stopped {
        Err(PdfExportError::Render { slide, .. }) => assert_eq!(slide, 1, "the second slide"),
        other => panic!("the export did not stop at the slide: {other:?}"),
    }
    assert_eq!(steps, [1], "the first slide was drawn, the third never was");
}

#[test]
fn a_slide_that_cannot_be_drawn_is_drawn_alike_with_and_without_the_frame() {
    let slide = Localizer::new(Language::Korean, &resources())
        .text_with(VIEWER_SLIDES_SHOWN, &Args::new().number("number", 2.0))
        .as_str()
        .to_owned();
    let mut images = Vec::new();
    for (name, frameless) in [("framed", false), ("frameless", true)] {
        let mut viewer = slide_failed_state(&scratch(&format!("frame-build-failed-{name}")));
        viewer.set_frameless(frameless);
        viewer.set_zoom(Some(0.5));
        let mut h = harness(viewer);
        support::settle(&mut h, |s| &s.viewer);
        h.get_by_label("슬라이드 2를 그리지 못했습니다");
        let rect = h.get_by_label(&slide).rect();
        let image = h.render().expect("the harness renders");
        let (x, y) = (rect.min.x.round() as u32, rect.min.y.round() as u32);
        let (w, hh) = (rect.width().round() as u32, rect.height().round() as u32);
        images.push(image::imageops::crop_imm(&image, x, y, w, hh).to_image());
    }
    let best = support::differing_within_a_pixel(&images[0], &images[1]);
    assert_eq!(
        best, 0,
        "the card of the failed slide: {best} pixels differ at the best shift"
    );
}

#[test]
fn a_frameless_viewer_lists_the_build_errors_as_data() {
    let mut viewer = build_failed_state(&scratch("frame-build-problems"));
    viewer.set_frameless(true);
    let problems = viewer.problems();
    assert!(!problems.is_empty(), "the deck does not build");
    assert_eq!(problems.len(), viewer.frame_state().problems);
    // The error stands on the second slide, by its shape's words.
    assert_eq!(problems[0].slide, Some(1));
    assert!(!problems[0].code.is_empty() && !problems[0].text.is_empty());
}

#[test]
fn folder_gone() {
    let mut h = harness(folder_gone_state(&scratch("frame-build-folder-gone")));
    assert!(h.state().viewer.presentation().is_some());
    assert_eq!(
        h.state().viewer.bar().map(|b| b.kind),
        Some(MessageKind::Error)
    );
    h.get_by_label("다시 열기…");
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("build_folder_gone");
}

/// 「다시 열기…」 asks for the open dialog; closing the bar keeps it closed until the folder is
/// back and gone again.
#[test]
fn the_gone_bar_reopens_and_closes() {
    let dir = scratch("frame-build-gone-acts");
    let mut h = harness(folder_gone_state(&dir));
    h.get_by_label("다시 열기…").click();
    h.run();
    assert!(h.state_mut().viewer.take_open_request());
    h.get_by_label("닫기").click();
    h.run();
    assert!(h.state().viewer.bar().is_none());
    // Back where it was, the folder is followed again; gone again, the bar says so again.
    std::fs::rename(dir.join("옮긴 곳"), dir.join("분기 보고")).unwrap();
    until(&mut h.state_mut().viewer, |v| {
        v.presentation().is_some() && v.refresh_updated()
    });
    std::fs::rename(dir.join("분기 보고"), dir.join("옮긴 곳")).unwrap();
    until(&mut h.state_mut().viewer, gone_bar);
}

#[test]
fn pptx_gone() {
    let mut h = harness(pptx_gone_state(&scratch("frame-build-pptx-gone")));
    assert!(h.state().viewer.presentation().is_some());
    h.get_by_label("PPTX 파일을 찾을 수 없습니다. 마지막으로 그린 슬라이드를 표시합니다.");
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("build_pptx_gone");
}

/// The program writing the presentation is named in the status bar while it holds the lock,
/// the editor as 「편집기」, and the name goes when the lock does (「쓰는 프로그램」).
#[test]
fn the_writer_is_named_while_it_holds_the_lock() {
    let dir = scratch("frame-build-writer");
    let deck = deck_in(&dir, "분기 보고");
    let lock = hold_lock(&deck, "typeslides-editor");
    let mut h = harness(opened(&dir, &deck));
    h.run();
    h.get_by_label("편집기에서 고치는 중");
    drop(lock);
    // The viewer reads the holder again when the lock file changes.
    std::fs::write(deck.join(".typeslides/lock"), b"").unwrap();
    until(&mut h.state_mut().viewer, |v| {
        v.presentation().is_some() && v.writer().is_none()
    });
    let other = hold_lock(&deck, "typeslides");
    until(&mut h.state_mut().viewer, |v| v.writer().is_some());
    h.run();
    h.get_by_label("typeslides에서 고치는 중");
    drop(other);
}

/// Every frame fits in the pseudo language, Korean and English, in every window.
#[test]
fn every_build_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            for (name, state) in FRAMES {
                let dir = scratch(&format!("fits-{name}"));
                let harness = harness_in(state(&dir), language, size);
                pseudo::assert_fits_with_status_bar(
                    harness.output(),
                    Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)),
                    &format!("{name}, {language:?}, {size:?}"),
                );
            }
        }
    });
}

/// A picture whose file does not decode past its header, or whose header no reader
/// recognises, leaves its slide drawn: its box is marked as a picture that cannot be shown,
/// on the slide and on its preview, and the slide is no failed slide (PowerPoint 16.114 draws
/// both so, measured).
#[test]
fn a_picture_that_does_not_decode_leaves_its_slide_drawn() {
    // A PNG cut after its header: its size reads, its pixels do not.
    let mut png = Vec::new();
    RgbaImage::from_pixel(40, 30, Rgba([0, 120, 200, 255]))
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    for (name, bytes) in [("header", png[..40].to_vec()), ("junk", vec![7u8; 64])] {
        undecodable_picture_drawn(name, &bytes);
    }
}

/// The deck's first slide with a picture of `bytes`, drawn with its box marked.
fn undecodable_picture_drawn(name: &str, bytes: &[u8]) {
    let dir = scratch(&format!("frame-build-undecodable-{name}"));
    let deck = deck_in(&dir, "분기 보고");
    std::fs::create_dir_all(deck.join("img")).unwrap();
    std::fs::write(deck.join("img/bad.png"), bytes).unwrap();
    let slide = deck.join("slides/words.tsx");
    edit(
        &slide,
        "import { Notes, P, Slide, TextBox, Title }",
        "import { Notes, P, Picture, Slide, TextBox, Title }",
    );
    edit(
        &slide,
        "      <Title>Quarterly report</Title>\n",
        "      <Title>Quarterly report</Title>\n      <Picture key=\"bad\" src=\"img/bad.png\" geometry=\"rect\" frame={{ x: \"14cm\", y: \"8cm\", width: \"8cm\", height: \"6cm\" }} />\n",
    );
    let mut h = harness(opened(&dir, &deck));
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(
        h.state().viewer.presentation().map(|d| d.slides.len()),
        Some(3),
        "{name}: the presentation builds"
    );
    assert!(h.state().viewer.slide_problem().is_none(), "{name}");
    // The box is marked: its icon, drawn in the mark's red, is on the screen.
    let image = h.render().expect("the harness renders");
    let cross = |p: &Rgba<u8>| p.0[0] > 200 && p.0[1] < 170 && p.0[2] < 170 && p.0[0] - p.0[1] > 60;
    // The slide shown stands right of the slide list.
    let slide = h.get_by_label("슬라이드 1").rect();
    let (on_list, on_slide) = image.enumerate_pixels().filter(|(_, _, p)| cross(p)).fold(
        (false, false),
        |(l, s), (x, _, _)| match (x as f32) < slide.left() {
            true => (true, s),
            false => (l, true),
        },
    );
    assert!(on_slide, "{name}: the mark's icon is drawn on the slide");
    assert!(on_list, "{name}: and on its preview in the slide list");
    assert_eq!(
        h.query_all_by_label("슬라이드 1을 그리지 못했습니다")
            .count(),
        0
    );
}
