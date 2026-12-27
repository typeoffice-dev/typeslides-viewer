//! A presentation the viewer saves or exports says when: the file it follows as a slide is hidden
//! in it, and the package it exports from memory, by the time on the system's clock.

use crate::support;

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::Context;
use support::{common::app_fonts, pptx_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_app::refusal::RefusalCore;
use typeslides_doc::{DeckModel, ENTRY, Properties, build, import_pptx};
use typeslides_panels::show::platform::saved_now;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::{Command, ViewerCommand};

/// The time `package` says it was saved at.
fn modified(package: &[u8]) -> Option<String> {
    let files = import_pptx(package).unwrap().files;
    let built = build(&files, ENTRY, Some(&app_fonts())).unwrap();
    Properties::of(&DeckModel::of(&built).deck)?.modified
}

/// The time on the clock, as a package states it.
fn now() -> String {
    saved_now().expect("the clock states a time").to_string()
}

/// Draws frames until `file` is another than `opened`: the session answers on its thread.
fn answered(v: &mut Viewer, file: &Path, opened: &[u8]) {
    let ctx = Context::default();
    let end = Instant::now() + Duration::from_secs(60);
    while std::fs::read(file).unwrap() == opened {
        assert!(Instant::now() < end, "the file was never written");
        sleep(Duration::from_millis(5));
        v.logic(&ctx);
    }
}

#[test]
fn a_file_a_slide_is_hidden_in_says_when_it_was_saved() {
    let dir = scratch("saved-at-hidden");
    let file = pptx_in(&dir, "Plan.pptx");
    let opened = std::fs::read(&file).unwrap();
    let before = modified(&opened);
    let mut v = viewer_in(&dir);
    v.open_path(&file);
    support::opened(&mut v);
    let pressed = now();
    assert!(before.is_none_or(|b| b < pressed), "saved before the press");
    assert!(v.run(
        &Context::default(),
        Command::Product(ViewerCommand::HideSlide)
    ));
    answered(&mut v, &file, &opened);
    let saved = modified(&std::fs::read(&file).unwrap()).expect("the file says when");
    assert!((pressed..=now()).contains(&saved), "{saved}");
}

#[test]
fn a_package_exported_from_memory_says_when_it_was_exported() {
    let dir = scratch("saved-at-export");
    let package = std::fs::read(pptx_in(&dir, "Plan.pptx")).unwrap();
    let mut v = Viewer::default();
    assert!(v.open_bytes("Plan.pptx", package.clone(), Some(app_fonts())));
    support::opened(&mut v);
    assert_eq!(
        v.export_pptx().unwrap().bytes,
        package,
        "nothing changed: the package opened comes back"
    );
    assert!(v.run(
        &Context::default(),
        Command::Product(ViewerCommand::HideSlide)
    ));
    let pressed = now();
    let saved = modified(&v.export_pptx().unwrap().bytes).expect("the package says when");
    assert!((pressed..=now()).contains(&saved), "{saved}");
}
