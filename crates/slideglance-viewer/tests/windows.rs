//! Several windows (viewer.md 「여러 창」): each window's viewer owns its session, so two windows
//! hold two presentations independently, a change from outside to one window's presentation is
//! built by that window alone, and two windows on the same presentation build it each on their
//! own session. A viewer whose app answers windows hands what its user chooses to the app.

#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::path::Path;
use std::ptr;
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, pos2, vec2};
use slideglance_viewer::AppCore;
use slideglance_viewer::Viewer;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::windows::WindowRequest;
use support::{deck_in, scratch, viewer_in};
use typecore_commands::CoreCommand;

/// How long a test waits for a thread before it calls the change lost.
const PATIENCE: Duration = Duration::from_secs(60);

/// One frame of `v`'s window.
fn frame(ctx: &Context, v: &mut Viewer) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic(ui.ctx());
        v.show(ui);
    });
    output.textures_delta.clear();
}

/// Runs frames of every window until `done` holds for `windows`.
fn frames_until(
    windows: &mut [(&Context, &mut Viewer)],
    done: impl Fn(&[(&Context, &mut Viewer)]) -> bool,
) {
    let end = Instant::now() + PATIENCE;
    while !done(windows) {
        assert!(Instant::now() < end, "the change never came");
        for (ctx, v) in windows.iter_mut() {
            frame(ctx, v);
        }
        sleep(Duration::from_millis(5));
    }
}

/// The first slide of the deck shown, written out, to tell one build from the next.
fn first_words(v: &Viewer) -> String {
    let Some(deck) = v.presentation() else {
        return String::new();
    };
    format!("{:?}", deck.slides.first().map(|s| &s.slide))
}

fn retitle(deck: &Path, title: &str) {
    let file = deck.join("slides/words.tsx");
    let text = std::fs::read_to_string(&file).unwrap();
    let start = text.find("<Title>").unwrap() + "<Title>".len();
    let end = start + text[start..].find("</Title>").unwrap();
    std::fs::write(&file, format!("{}{title}{}", &text[..start], &text[end..])).unwrap();
}

/// Two windows hold two presentations; a change from outside to the first is built and shown
/// by the first window, and the second keeps its very build: nothing of it is built again.
#[test]
fn a_change_to_one_window_leaves_the_other_untouched() {
    let dir = scratch("windows-two-decks");
    let (a_deck, b_deck) = (deck_in(&dir, "a"), deck_in(&dir, "b"));
    let (a_ctx, b_ctx) = (Context::default(), Context::default());
    let (mut a, mut b) = (viewer_in(&dir), viewer_in(&dir));
    a.open_path(&a_deck);
    b.open_path(&b_deck);
    frames_until(&mut [(&a_ctx, &mut a), (&b_ctx, &mut b)], |w| {
        w.iter()
            .all(|(_, v)| !v.opening_pending() && v.presentation().is_some())
    });
    let a_before = first_words(&a);
    let b_deck_before: *const _ = b.presentation().unwrap();
    let b_words = first_words(&b);

    retitle(&a_deck, "Changed in the first window's deck");
    frames_until(&mut [(&a_ctx, &mut a), (&b_ctx, &mut b)], |w| {
        first_words(w[0].1) != a_before
    });
    for _ in 0..20 {
        frame(&b_ctx, &mut b);
        sleep(Duration::from_millis(10));
    }
    assert!(first_words(&a).contains("Changed in the first window's deck"));
    assert_eq!(first_words(&b), b_words);
    assert!(
        ptr::eq(b.presentation().unwrap(), b_deck_before),
        "the second window's build is the one it had"
    );
    assert!(!b.refresh_updated(), "the second window took no change");
}

/// Two windows on the same presentation (「새 창」) follow a change each on its own session.
#[test]
fn two_windows_on_one_presentation_build_it_each() {
    let dir = scratch("windows-one-deck");
    let deck = deck_in(&dir, "shared");
    let (a_ctx, b_ctx) = (Context::default(), Context::default());
    let (mut a, mut b) = (viewer_in(&dir), viewer_in(&dir));
    a.open_path(&deck);
    b.start_at_slide(1);
    b.open_path(&deck);
    frames_until(&mut [(&a_ctx, &mut a), (&b_ctx, &mut b)], |w| {
        w.iter()
            .all(|(_, v)| !v.opening_pending() && v.presentation().is_some())
    });
    assert_eq!(a.slide(), 0);
    assert_eq!(
        b.slide(),
        1,
        "the second window shows the slide it was opened on"
    );
    assert!(!ptr::eq(
        a.presentation().unwrap(),
        b.presentation().unwrap()
    ));
    let before = first_words(&a);
    retitle(&deck, "Both follow");
    frames_until(&mut [(&a_ctx, &mut a), (&b_ctx, &mut b)], |w| {
        w.iter().all(|(_, v)| first_words(v) != before)
    });
}

/// A viewer whose app answers windows opens nothing itself: a recent entry chosen, 「새 창에서
/// 열기」, 「새 창」 and 「다음 창」 are requests to the app, and the window commands are enabled
/// only as their needs say.
#[test]
fn an_answered_viewer_hands_its_choices_to_the_window_host() {
    let dir = scratch("windows-requests");
    let deck = deck_in(&dir, "listed");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    frames_until(&mut [(&ctx, &mut v)], |w| !w[0].1.opening_pending());
    // A start page that lists the deck, in an app that opens windows.
    let mut start = viewer_in(&dir);
    assert!(
        !start.enabled(Command::Product(ViewerCommand::OpenInNewWindow)),
        "no app opens windows yet"
    );
    start.answer_windows();
    start.set_window_count(1);
    assert!(start.enabled(Command::Product(ViewerCommand::OpenInNewWindow)));
    assert!(
        !start.enabled(Command::Core(CoreCommand::NewWindow)),
        "no presentation is shown"
    );
    assert!(
        !start.enabled(Command::Core(CoreCommand::NextWindow)),
        "no other window"
    );
    let listed = std::fs::canonicalize(&deck).unwrap();
    start.open_recent(0);
    assert!(
        !start.shows_presentation(),
        "the host decides where it opens"
    );
    assert_eq!(
        start.take_window_requests(),
        vec![WindowRequest::Open(listed.clone())]
    );
    assert!(start.run(&ctx, Command::Product(ViewerCommand::OpenInNewWindow)));
    assert_eq!(
        start.take_window_requests(),
        vec![WindowRequest::OpenInNewWindow(listed.clone())]
    );

    v.answer_windows();
    v.set_window_count(2);
    v.go_to(1);
    assert!(v.run(&ctx, Command::Core(CoreCommand::NewWindow)));
    assert!(v.run(&ctx, Command::Core(CoreCommand::NextWindow)));
    assert_eq!(
        v.take_window_requests(),
        vec![
            WindowRequest::NewWindow {
                path: listed.clone(),
                slide: 1
            },
            WindowRequest::NextWindow
        ]
    );
    assert_eq!(v.presentation_path(), Some(listed));
}
