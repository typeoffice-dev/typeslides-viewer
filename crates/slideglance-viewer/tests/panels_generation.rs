//! Every shared panel and the centre slide draw one build in a frame (viewer.md 「공용 패널」 시험):
//! the slide list, the notes pane, the comments pane, the status bar and the normal view's slide
//! each note the generation of the build they drew, and after an edit made from outside the
//! frame that shows it has them all draw the new one.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::collections::BTreeSet;

use slideglance_panels::Panel;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::{View, Viewer};
use support::live::{Live, replace_in};
use support::{commented_deck, scratch};

/// The panels that drew, each with the generation it drew, all equal to the build shown's.
fn drew_one_build(viewer: &Viewer, what: &str) -> u64 {
    let (generation, drawn) = viewer.generations().expect("a presentation is shown");
    let panels: BTreeSet<Panel> = drawn.keys().copied().collect();
    let expected = BTreeSet::from([
        Panel::SlideList,
        Panel::Notes,
        Panel::Comments,
        Panel::StatusBar,
        Panel::Canvas,
    ]);
    assert_eq!(panels, expected, "{what}: the panels that drew");
    for (panel, drew) in drawn {
        assert_eq!(*drew, generation, "{what}: {panel:?} drew another build");
    }
    generation
}

#[test]
fn every_panel_and_the_slide_draw_the_same_build_in_a_frame() {
    let dir = scratch("panels-generation");
    let mut live = Live::over(commented_deck(&dir), View::Normal);
    if !live.viewer.comments_open() {
        live.viewer
            .run(&live.ctx, Command::Product(ViewerCommand::Comments));
    }
    if !live.viewer.notes_open() {
        live.viewer
            .run(&live.ctx, Command::Product(ViewerCommand::Notes));
    }
    live.draw();
    let before = drew_one_build(&live.viewer, "opened");
    live.edit(|root| {
        replace_in(
            root,
            "slides/words.tsx",
            "Is this final?",
            "Is it final now?",
        )
    });
    let after = drew_one_build(&live.viewer, "after an edit from outside");
    assert!(after > before, "the edit's build is a later generation");
}
