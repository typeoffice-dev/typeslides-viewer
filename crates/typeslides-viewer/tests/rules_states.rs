//! Rules of the states a presentation stands in (viewer.md 「상태와 문구」): a folder that is
//! gone leaves the show and the PDF export to the slides last built.

use crate::support;

use std::time::{Duration, Instant};

use egui::Context;
use support::export::RecordingHost;
use support::{deck_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::export::ExportStage;
use typecore_app::hosts::HostsCore;
use typecore_app::opening::OpeningCore;
use typecore_commands::CoreCommand;
use typecore_look::widgets::MessageKind;
use typeslides_viewer::View;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;

/// A viewer of the test deck's folder, which is then moved away: the folder is gone and its
/// slides stay as they were last built.
fn gone(name: &str) -> Viewer {
    let dir = scratch(name);
    let deck = deck_in(&dir, "분기 보고");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    std::fs::rename(&deck, dir.join("옮긴 곳")).unwrap();
    let ctx = Context::default();
    let end = Instant::now() + Duration::from_secs(60);
    while !viewer
        .bar()
        .is_some_and(|bar| bar.kind == MessageKind::Error)
    {
        assert!(Instant::now() < end, "the folder never showed as gone");
        std::thread::sleep(Duration::from_millis(10));
        viewer.logic(&ctx);
    }
    viewer
}

/// With the folder gone a show can be started and the PDF export asks where to save.
#[test]
fn a_folder_that_is_gone_leaves_the_show_and_the_pdf_export_to_the_last_slides() {
    let ctx = Context::default();
    let mut viewer = gone("rules-states-gone-show");
    assert!(viewer.enabled(Command::Product(ViewerCommand::FromStart)));
    assert!(viewer.run(&ctx, Command::Product(ViewerCommand::FromStart)));
    assert_eq!(viewer.view(), View::Show);
    assert_eq!(viewer.showing(), Some(0));

    let out = scratch("rules-states-gone-pdf-out");
    let host = RecordingHost::new("deck", Some(&out));
    let mut viewer = gone("rules-states-gone-pdf");
    viewer.set_export_host(host);
    assert!(viewer.enabled(Command::Core(CoreCommand::ExportPdf)));
    assert!(viewer.run(&ctx, Command::Core(CoreCommand::ExportPdf)));
    assert_eq!(viewer.pdf_export_stage(), ExportStage::Dialog);
    let exported = viewer
        .export_pdf(false)
        .expect("the slides last built export");
    let needle = b"/Type /Page";
    let pages = exported
        .pdf
        .windows(needle.len() + 1)
        .filter(|w| &w[..needle.len()] == needle && w[needle.len()] != b's')
        .count();
    assert_eq!(
        pages, 2,
        "the shown slides of the last build, the hidden one left out"
    );
}
