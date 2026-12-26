//! Hiding slides from the slide show (viewer.md 「슬라이드 숨기기」): the commands write the
//! slide's state where the presentation lives and the show follows it, and the frames are kept
//! as snapshots under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 슬라이드 목록 바로 가기 메뉴」 | `hide_list_menu` |
//! | 「뷰어 · 숨긴 슬라이드 바로 가기 메뉴」 | `hide_hidden_menu` |
//! | 「뷰어 · 슬라이드를 숨기지 못함」 | `hide_locked` |
//! | 「뷰어 웹 · 숨긴 슬라이드를 저장하지 않음」 | `hide_memory` |
//! | 「뷰어 · 서명을 제거함」 | `hide_signed` |
//!
//! The presentation is the canvas's test deck: 「words」, 「columns」 and 「hidden」, whose slide
//! element states `show={false}`.

use crate::support;
use typecore_look::fit as pseudo;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{Context, Event, Modifiers, PointerButton, Rect, Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{Framed, deck_in, framed, scratch, signed_pptx_in, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::hosts::HostsCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::Language;
use typecore_l10n::Localizer;
use typecore_look::widgets::MessageKind;
use typecore_session::Session;
use typeslides_doc::ENTRY;
use typeslides_session::SlidesSession;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::keys::{VIEWER_HIDE_FAILED, VIEWER_HIDE_MEMORY, VIEWER_SIGNATURE_DROPPED};
use typeslides_viewer::{View, Viewer, resources};

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// A viewer showing the test deck opened from the folder it copies into `name`'s scratch folder.
fn opened(name: &str) -> (Viewer, PathBuf) {
    let dir = scratch(name);
    let deck = deck_in(&dir, "분기 보고");
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    (v, deck)
}

fn hidden(v: &Viewer) -> Vec<usize> {
    let deck = v.presentation().unwrap();
    (0..deck.slides.len())
        .filter(|i| deck.slides[*i].slide.show == Some(false))
        .collect()
}

/// Runs the viewer's logic until `done`, the session's thread answering.
fn until(ctx: &Context, v: &mut Viewer, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(v) {
        assert!(Instant::now() < end, "the session never answered");
        std::thread::sleep(Duration::from_millis(5));
        v.logic(ctx);
    }
}

fn source(deck: &Path, file: &str) -> String {
    std::fs::read_to_string(deck.join(file)).unwrap()
}

#[test]
fn hiding_writes_the_slides_source_and_showing_again_gives_it_back() {
    let ctx = Context::default();
    let (mut v, deck) = opened("hide-folder");
    let written = source(&deck, "slides/columns.tsx");
    assert_eq!(hidden(&v), vec![2]);
    v.go_to(1);
    assert!(v.enabled(Command::Product(ViewerCommand::HideSlide)));
    assert!(
        !v.enabled(Command::Product(ViewerCommand::UnhideSlide)),
        "the slide shown is played"
    );
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    until(&ctx, &mut v, |v| hidden(v) == vec![1, 2]);
    assert!(source(&deck, "slides/columns.tsx").contains("<Slide hidden"));
    assert!(
        !v.refresh_updated(),
        "its own change is no change from outside"
    );
    assert!(v.bar().is_none(), "written to the folder: nothing to say");
    assert!(v.run(&ctx, Command::Product(ViewerCommand::UnhideSlide)));
    until(&ctx, &mut v, |v| hidden(v) == vec![2]);
    assert_eq!(source(&deck, "slides/columns.tsx"), written);
    // A slide whose element states show={false} loses it.
    v.go_to(2);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::UnhideSlide)));
    until(&ctx, &mut v, |v| hidden(v).is_empty());
    assert!(!source(&deck, "slides/aside.tsx").contains("show={false}"));
}

#[test]
fn the_picked_slides_are_hidden_together() {
    let ctx = Context::default();
    let (mut v, deck) = opened("hide-picked");
    v.pick_slide(0, Modifiers::NONE);
    v.pick_slide(1, Modifiers::COMMAND);
    assert_eq!(
        v.slide_targets().into_iter().collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    until(&ctx, &mut v, |v| hidden(v) == vec![0, 1, 2]);
    assert!(source(&deck, "slides/words.tsx").contains("<Slide hidden"));
    // ⇧ picks the run from the slide shown; a press alone picks one again.
    v.pick_slide(2, Modifiers::SHIFT);
    assert_eq!(v.slide_targets().len(), 3);
    v.pick_slide(1, Modifiers::NONE);
    assert_eq!(v.slide_targets().into_iter().collect::<Vec<_>>(), vec![1]);
}

#[test]
fn the_show_skips_the_hidden_slide_unless_the_setting_plays_it() {
    let ctx = Context::default();
    let (mut v, _) = opened("hide-show");
    assert!(!v.checked(Command::Product(ViewerCommand::ShowHidden)));
    v.go_to(1);
    v.set_view(View::Show);
    assert_eq!(v.showing(), Some(1));
    v.run(&ctx, Command::Product(ViewerCommand::Next));
    assert_eq!(v.showing(), None, "past the last slide played: the end");
    v.end_show();
    // On during the show: the hidden slide is played in its place.
    v.go_to(1);
    v.set_view(View::Show);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::ShowHidden)));
    assert!(v.checked(Command::Product(ViewerCommand::ShowHidden)));
    assert!(v.settings().show_hidden);
    v.run(&ctx, Command::Product(ViewerCommand::Next));
    assert_eq!(v.showing(), Some(2));
    v.end_show();
    // A show started with it on starts on the hidden slide shown.
    v.go_to(2);
    v.set_view(View::Show);
    assert_eq!(v.showing(), Some(2));
}

#[test]
fn a_folder_another_program_writes_is_left_as_it_is_with_a_warning() {
    let ctx = Context::default();
    let (mut v, deck) = opened("hide-locked");
    let _writer = Session::open(&deck, None).unwrap();
    let written = source(&deck, "slides/words.tsx");
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    until(&ctx, &mut v, |v| v.bar().is_some());
    let bar = v.bar().unwrap();
    assert_eq!(bar.kind, MessageKind::Warning);
    assert_eq!(bar.message.key, VIEWER_HIDE_FAILED);
    assert_eq!(hidden(&v), vec![2]);
    assert_eq!(source(&deck, "slides/words.tsx"), written);
}

/// A viewer over the canvas's deck read into memory, its app data in the scratch folder `name`.
fn memory_viewer(name: &str) -> Viewer {
    let files = typeslides_doc::read_folder(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck"),
    )
    .unwrap();
    let mut v = viewer_in(&scratch(name));
    v.open(Session::view_files(files, ENTRY, None));
    v
}

#[test]
fn a_presentation_in_memory_is_hidden_there_and_says_so_once() {
    let ctx = Context::default();
    let mut v = memory_viewer("hide-memory-once");
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    assert_eq!(hidden(&v), vec![0, 2]);
    let bar = v.bar().unwrap();
    assert_eq!(
        (bar.kind, bar.message.key),
        (MessageKind::Info, VIEWER_HIDE_MEMORY)
    );
    v.go_to(1);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    assert_eq!(hidden(&v), vec![0, 1, 2]);
    assert!(v.bar().is_none(), "said once");
}

/// A viewer showing the signed PPTX file `Plan.pptx` in the scratch folder `name`, and that file.
fn signed_viewer(name: &str) -> (Viewer, PathBuf) {
    let dir = scratch(name);
    let file = signed_pptx_in(&dir, "Plan.pptx");
    let mut v = viewer_in(&dir);
    v.open_path(&file);
    support::opened(&mut v);
    (v, file)
}

/// The names of the entries of the package `file`.
fn entries(file: &Path) -> Vec<String> {
    let zip = zip::ZipArchive::new(std::io::Cursor::new(std::fs::read(file).unwrap())).unwrap();
    zip.file_names().map(|n| n.unwrap().to_string()).collect()
}

#[test]
fn hiding_a_slide_of_a_signed_file_says_that_its_signature_was_removed() {
    let ctx = Context::default();
    let (mut v, file) = signed_viewer("hide-signed");
    assert!(entries(&file).contains(&"_xmlsignatures/sig1.xml".to_string()));
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    until(&ctx, &mut v, |v| v.bar().is_some());
    let bar = v.bar().unwrap();
    assert_eq!(
        (bar.kind, bar.message.key),
        (MessageKind::Warning, VIEWER_SIGNATURE_DROPPED)
    );
    assert_eq!(hidden(&v), vec![0, 2]);
    assert!(
        !entries(&file)
            .iter()
            .any(|n| n.starts_with("_xmlsignatures/")),
        "{:?}",
        entries(&file)
    );
}

fn harness(v: Viewer) -> Harness<'static, Framed> {
    harness_in(v, Language::Korean)
}

fn harness_in(v: Viewer, language: Language) -> Harness<'static, Framed> {
    let mut h = framed(v, language, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    h
}

/// A secondary press on the slide list's row of slide `number`, named by its number and the
/// states it is marked with.
fn menu_on(h: &mut Harness<'static, Framed>, number: &str) {
    let marked = format!("{number}, ");
    let p = h
        .get_all_by_role(Role::ListItem)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l == number || l.starts_with(&marked))
        })
        .expect("the slide list has the row")
        .rect()
        .center();
    h.hover_at(p);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: p,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    // The press shows the row's slide, which the canvas draws on its own threads: a picture
    // taken before that holds the thumbnail stretched over the slide.
    support::settle(h, |s| &s.viewer);
}

#[test]
fn list_menu_snapshot() {
    let (mut v, _) = opened("hide-list-menu-shot");
    v.pick_slide(0, Modifiers::NONE);
    v.pick_slide(1, Modifiers::COMMAND);
    let mut h = harness(v);
    menu_on(&mut h, "2");
    h.get_by_label("슬라이드 숨기기");
    assert!(h.query_by_label("숨기기 취소").is_none());
    h.snapshot("hide_list_menu");
}

#[test]
fn hidden_menu_snapshot() {
    let (v, _) = opened("hide-hidden-menu-shot");
    let mut h = harness(v);
    menu_on(&mut h, "3");
    h.get_by_label("숨기기 취소");
    assert!(h.query_by_label("슬라이드 숨기기").is_none());
    h.snapshot("hide_hidden_menu");
}

#[test]
fn locked_snapshot() {
    let ctx = Context::default();
    let (mut v, deck) = opened("hide-locked-shot");
    let _writer = Session::open(&deck, None).unwrap();
    v.run(&ctx, Command::Product(ViewerCommand::HideSlide));
    until(&ctx, &mut v, |v| v.bar().is_some());
    harness(v).snapshot("hide_locked");
}

#[test]
fn memory_snapshot() {
    let ctx = Context::default();
    let mut v = memory_viewer("hide-memory-snapshot");
    v.run(&ctx, Command::Product(ViewerCommand::HideSlide));
    harness(v).snapshot("hide_memory");
}

#[test]
fn signed_snapshot() {
    let ctx = Context::default();
    let (mut v, _) = signed_viewer("hide-signed-shot");
    v.run(&ctx, Command::Product(ViewerCommand::HideSlide));
    until(&ctx, &mut v, |v| v.bar().is_some());
    harness(v).snapshot("hide_signed");
}

/// The list's menu and the three bars fit in the pseudo language, Korean and English.
#[test]
fn every_hiding_frame_fits_in_every_language() {
    let ctx = Context::default();
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1));
    pseudo::every_language(|language| {
        let (v, deck) = opened(&format!("hide-fits-{language:?}"));
        let mut h = harness_in(v, language);
        let two = Localizer::new(language, &resources()).number(2.0, Some(0));
        menu_on(&mut h, two.as_str());
        pseudo::assert_fits(h.output(), screen, &format!("list menu, {language:?}"));
        h.key_press(egui::Key::Escape);
        h.run();
        let _writer = Session::open(&deck, None).unwrap();
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::HideSlide));
        until(&ctx, &mut h.state_mut().viewer, |v| v.bar().is_some());
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("locked bar, {language:?}"));

        let mut v = memory_viewer(&format!("hide-memory-fits-{language:?}"));
        v.run(&ctx, Command::Product(ViewerCommand::HideSlide));
        let h = harness_in(v, language);
        pseudo::assert_fits(h.output(), screen, &format!("memory bar, {language:?}"));

        let (mut v, _) = signed_viewer(&format!("hide-signed-fits-{language:?}"));
        v.run(&ctx, Command::Product(ViewerCommand::HideSlide));
        until(&ctx, &mut v, |v| v.bar().is_some());
        let h = harness_in(v, language);
        pseudo::assert_fits(h.output(), screen, &format!("signature bar, {language:?}"));
    });
}
