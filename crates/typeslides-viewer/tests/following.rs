//! A presentation opened from a path is followed on a thread of its own: its frames keep running
//! while it builds, a change made from outside replaces what is shown once it is built and the
//! header says so, and during a slide show or with 「파일이 수정되면 자동으로 새로 고침」 off the
//! change waits for 「새로 고침」 (or the show's end).

#![cfg(not(target_arch = "wasm32"))]

use crate::drawn;
use crate::support;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use cpu_time::ThreadTime;
use drawn::texts;
use egui::{Context, RawInput, Rect, pos2, vec2};
use support::{deck_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::hooks::AppHooks;
use typecore_app::hosts::HostsCore;
use typecore_app::keys::{APP_REFRESH_DETAILS, APP_REFRESH_FAILED};
use typecore_app::opening::OpeningCore;
use typecore_look::widgets::{BarOutcome, MessageKind};
use typecore_session::SessionError;
use typeslides_viewer::{View, Viewer};

/// How long a test waits for the thread before it calls the change lost.
const PATIENCE: Duration = Duration::from_secs(60);

/// One frame of the window: the viewer's logic and its drawing, and the processor time the
/// thread spent on it (what the frame worked, which another process taking the processor does
/// not add to).
fn frame(ctx: &Context, v: &mut Viewer) -> Duration {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    let started = ThreadTime::now();
    let mut output = ctx.run_ui(input, |ui| {
        v.logic(ui.ctx());
        v.show(ui);
    });
    output.textures_delta.clear();
    started.elapsed()
}

/// Runs frames until `done` holds, keeping the most work a frame did.
fn frames_until(ctx: &Context, v: &mut Viewer, done: impl Fn(&Viewer) -> bool) -> Duration {
    let end = Instant::now() + PATIENCE;
    let mut longest = Duration::ZERO;
    while !done(v) {
        assert!(Instant::now() < end, "the change never came");
        longest = longest.max(frame(ctx, v));
        sleep(Duration::from_millis(5));
    }
    longest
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

/// A deck of `count` slides of words each, generated beside the test deck's master.
fn large_deck(dir: &Path, count: usize) -> PathBuf {
    let deck = deck_in(dir, "large");
    let mut slides = String::new();
    for i in 0..count {
        slides.push_str(&format!(
            "    <Slide layout=\"title-content\" key=\"many-{i}\">\n      <Title>Slide {i}</Title>\n      <TextBox key=\"body\" frame={{{{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"8cm\" }}}}>\n        <P>Sales grew in every region this quarter, led by the north, and costs held in slide {i}.</P>\n        <P>The second paragraph wraps over more than one line so that every slide is laid out.</P>\n      </TextBox>\n    </Slide>\n"
        ));
    }
    let source = format!(
        "import {{ P, Presentation, Slide, TextBox, Title }} from \"@typeslides/components\";\nimport {{ CorporateMaster }} from \"./masters/corporate\";\nimport Words from \"./slides/words\";\n\nexport default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n    <Words />\n{slides}  </Presentation>\n);\n"
    );
    std::fs::write(deck.join("deck.tsx"), source).unwrap();
    deck
}

#[test]
fn opening_and_building_again_never_hold_up_a_frame() {
    let dir = scratch("following-large");
    let deck = large_deck(&dir, 120);
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    let asked = ThreadTime::now();
    v.open_path(&deck);
    // The call hands the folder to the thread: the work it does itself is small.
    assert!(
        asked.elapsed() < Duration::from_millis(200),
        "{:?}",
        asked.elapsed()
    );
    assert!(v.opening_pending());
    let opening = frames_until(&ctx, &mut v, |v| !v.opening_pending());
    assert!(v.presentation().is_some(), "{:?}", v.open_refusal());
    let before = first_words(&v);
    retitle(&deck, "Rewritten while shown");
    let building = frames_until(&ctx, &mut v, |v| first_words(v) != before);
    assert!(v.refresh_updated(), "the header says the change was taken");
    // A frame draws what it holds and never waits for the thread.
    let bound = Duration::from_millis(250);
    assert!(opening < bound, "a frame while opening took {opening:?}");
    assert!(building < bound, "a frame while building took {building:?}");
}

#[test]
fn with_the_setting_off_a_change_waits_for_apply() {
    let dir = scratch("following-manual");
    let deck = deck_in(&dir, "quarterly");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.change_settings(|s| s.auto_apply = false);
    v.open_path(&deck);
    frames_until(&ctx, &mut v, |v| !v.opening_pending());
    let before = first_words(&v);
    retitle(&deck, "Held back");
    frames_until(&ctx, &mut v, |v| v.refresh_waiting());
    for _ in 0..40 {
        frame(&ctx, &mut v);
        sleep(Duration::from_millis(25));
    }
    assert_eq!(
        first_words(&v),
        before,
        "nothing is taken before 「새로 고침」"
    );
    v.apply_refresh();
    frames_until(&ctx, &mut v, |v| first_words(v) != before);
    assert!(!v.refresh_waiting());
}

#[test]
fn a_change_during_a_show_is_taken_when_the_show_ends() {
    let dir = scratch("following-show");
    let deck = deck_in(&dir, "quarterly");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    frames_until(&ctx, &mut v, |v| !v.opening_pending());
    let before = first_words(&v);
    v.set_view(View::Show);
    frame(&ctx, &mut v);
    retitle(&deck, "After the show");
    frames_until(&ctx, &mut v, |v| v.refresh_waiting());
    assert_eq!(first_words(&v), before, "the show keeps what it shows");
    v.set_view(View::Normal);
    frames_until(&ctx, &mut v, |v| first_words(v) != before);
}

/// A job the window asks that builds nothing is followed by no build of its own, so the change
/// made from outside after it is told as one: the header says the presentation was updated.
#[test]
fn a_change_from_outside_after_a_job_that_built_nothing_is_told_as_one() {
    let dir = scratch("following-after-a-job");
    let deck = deck_in(&dir, "deck");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    frames_until(&ctx, &mut v, |v| !v.opening_pending());
    let (sent, read) = mpsc::channel();
    v.app().thread().as_ref().expect("a followed deck").run(
        1,
        Box::new(move |session| {
            sent.send(session.build_number())
                .map_err(|_| SessionError::Unbuilt)
        }),
    );
    read.recv_timeout(PATIENCE).expect("the job ran");
    // The frames that take the job's answer: it is sent as the job returns.
    for _ in 0..10 {
        frame(&ctx, &mut v);
        sleep(Duration::from_millis(5));
    }
    assert!(!v.refresh_updated(), "the job changed nothing shown");
    let before = first_words(&v);
    retitle(&deck, "Rewritten after the job");
    frames_until(&ctx, &mut v, |v| first_words(v) != before);
    assert!(
        v.refresh_updated(),
        "the header says a change from outside was taken"
    );
}

#[test]
fn a_pptx_file_that_changed_is_imported_again_when_asked() {
    let dir = scratch("following-pptx");
    let file = support::pptx_in(&dir, "deck.pptx");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.open_path(&file);
    frames_until(&ctx, &mut v, |v| !v.opening_pending());
    let slides = v.presentation().map(|d| d.slides.len());
    // Saved again by another program: the same bytes written over it.
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, bytes).unwrap();
    frames_until(&ctx, &mut v, |v| v.refresh_waiting());
    v.apply_refresh();
    frames_until(&ctx, &mut v, |v| {
        !v.refresh_waiting() && v.refresh_updated()
    });
    assert_eq!(v.presentation().map(|d| d.slides.len()), slides);
}

/// Whether the header says that the folder or the file is gone.
fn told_gone(v: &Viewer) -> bool {
    v.bar().is_some_and(|bar| bar.kind == MessageKind::Error)
}

/// Opens `document`, takes it away and waits until the header says so; returns where it lies
/// meanwhile.
fn taken_away(ctx: &Context, v: &mut Viewer, document: &Path) -> PathBuf {
    v.open_path(document);
    frames_until(ctx, v, |v| !v.opening_pending());
    let away = document.with_file_name("away");
    std::fs::rename(document, &away).unwrap();
    frames_until(ctx, v, told_gone);
    away
}

/// A PPTX file that is back where it was is imported again at once, though a change of one waits
/// for 「새로 고침」 (viewer.md 「PPTX 파일이 없어짐」).
#[test]
fn a_pptx_file_that_is_back_is_imported_again() {
    let dir = scratch("following-pptx-back");
    let file = support::pptx_in(&dir, "deck.pptx");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    let away = taken_away(&ctx, &mut v, &file);
    std::fs::rename(&away, &file).unwrap();
    frames_until(&ctx, &mut v, |v| v.refresh_updated());
    assert!(!told_gone(&v) && !v.refresh_waiting());
    // It is followed again: gone once more, the header says so again.
    std::fs::rename(&file, &away).unwrap();
    frames_until(&ctx, &mut v, told_gone);
}

/// So is a folder with 「파일이 수정되면 자동으로 새로 고침」 off (viewer.md 「폴더가 없어짐」).
#[test]
fn a_folder_that_is_back_is_followed_again_with_the_setting_off() {
    let dir = scratch("following-folder-back");
    let deck = deck_in(&dir, "quarterly");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.change_settings(|s| s.auto_apply = false);
    let away = taken_away(&ctx, &mut v, &deck);
    let before = first_words(&v);
    retitle(&away, "Changed while it was away");
    std::fs::rename(&away, &deck).unwrap();
    frames_until(&ctx, &mut v, |v| first_words(v) != before);
    assert!(!told_gone(&v) && !v.refresh_waiting());
}

/// A file that is back during a slide show waits for the show's end, as a change does.
#[test]
fn a_file_that_is_back_during_a_show_is_imported_when_the_show_ends() {
    let dir = scratch("following-back-in-a-show");
    let file = support::pptx_in(&dir, "deck.pptx");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    let away = taken_away(&ctx, &mut v, &file);
    v.set_view(View::Show);
    frame(&ctx, &mut v);
    std::fs::rename(&away, &file).unwrap();
    frames_until(&ctx, &mut v, |v| v.refresh_waiting());
    for _ in 0..40 {
        frame(&ctx, &mut v);
        sleep(Duration::from_millis(25));
    }
    assert!(
        v.refresh_waiting() && !v.refresh_updated(),
        "the show keeps what it shows"
    );
    v.set_view(View::Normal);
    frames_until(&ctx, &mut v, |v| v.refresh_updated());
    assert!(!told_gone(&v));
}

/// Files changed so that they no longer build keep the last build shown, and the header says
/// so with 「자세히」, which tells why.
#[test]
fn a_change_that_does_not_build_keeps_the_last_build_and_says_why() {
    let dir = scratch("following-broken");
    let deck = deck_in(&dir, "quarterly");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    frames_until(&ctx, &mut v, |v| !v.opening_pending());
    let before = first_words(&v);
    let file = deck.join("slides/words.tsx");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("</Title>", "")).unwrap();
    let failed = |v: &Viewer| {
        v.bar()
            .is_some_and(|bar| bar.message.key == APP_REFRESH_FAILED)
    };
    frames_until(&ctx, &mut v, failed);
    assert_eq!(first_words(&v), before, "the last build stays shown");
    let bar = v.bar().unwrap();
    assert_eq!(bar.actions[0].text, APP_REFRESH_DETAILS);
    let shown = |v: &mut Viewer| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
            ..RawInput::default()
        };
        let mut out = ctx.run_ui(input, |ui| v.show(ui));
        out.textures_delta.clear();
        let said = [
            "수정된 파일을 열 수 없어 이전 내용을 표시합니다.",
            "Couldn't open the changed file. Showing the previous version.",
        ];
        texts(&out)
            .iter()
            .filter(|t| said.contains(&t.as_str()))
            .count()
    };
    assert_eq!(shown(&mut v), 1, "the bar says it");
    v.bar_pressed(&ctx, BarOutcome::Action(bar.actions[0].action));
    shown(&mut v);
    assert_eq!(shown(&mut v), 2, "「자세히」 opens a dialog titled with it");
}
