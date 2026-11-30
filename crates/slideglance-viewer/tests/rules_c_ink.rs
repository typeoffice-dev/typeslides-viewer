//! What a window holds of the ink it draws and when it lets go (viewer.md 「상태의 소유와 한도」):
//! the writes asked are finished before the window closes, and another presentation lets go of
//! the history of the first.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use support::draw::{drawing, opened, run, traces, until};
use support::pointer::{drag, line};
use support::viewer_in;

/// The window's close waits for the write it asked: a stroke drawn and the window dropped at
/// once is in the file when the file is opened again.
#[test]
fn a_write_asked_is_finished_before_the_window_goes() {
    let (mut h, file, slide) = drawing("rules-c-ink-close");
    let before = std::fs::read(&file).unwrap();
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    // The app runs the viewer's logic beside its frames: the stroke is asked of the session
    // there. The window closes before the session answers.
    let ctx = h.ctx.clone();
    h.state_mut().viewer.logic(&ctx);
    drop(h);
    assert_ne!(
        std::fs::read(&file).unwrap(),
        before,
        "the stroke is written"
    );
    let dir = support::scratch("rules-c-ink-close-again");
    let mut v = viewer_in(&dir);
    v.open_path(&file);
    support::opened(&mut v);
    assert_eq!(traces(&v), [1], "the file holds the stroke");
}

/// Another presentation shown lets go of the ink history: what was undoable cannot be undone in
/// the next one.
#[test]
fn another_presentation_lets_go_of_the_ink_history() {
    let (mut h, _, slide) = drawing("rules-c-ink-history");
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::UndoInk)),
        "a step to undo"
    );
    let (_, other) = opened("rules-c-ink-history-other");
    h.state_mut().viewer.open_path(&other);
    support::opened(&mut h.state_mut().viewer);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        !h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::UndoInk)),
        "the first presentation's steps are gone"
    );
    run(&mut h, Command::Product(ViewerCommand::Draw));
    drag(&mut h, &line(slide, 0.2, 0.6, 0.4));
    until(&mut h, |v| traces(v) == [1]);
    assert!(
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::UndoInk))
    );
}
