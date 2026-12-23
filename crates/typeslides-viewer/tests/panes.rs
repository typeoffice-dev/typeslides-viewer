//! The normal view's panes and marks over the canvas's test deck (three slides, notes on the
//! first): the notes pane and its command, the find across the slides and their notes with the
//! results' places, the hits searched again after a writer's edit (only the slides it changed)
//! and bound over K edits, 「방금 바뀜」 and 「바뀐 슬라이드로 이동」, the comments read from a TSX
//! deck's modern and legacy comments, and the 「보기」 settings each reaching its behaviour.

use crate::support;

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, pos2, vec2};
use support::{commented_deck, common, deck_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_canvas::Zoom;
use typecore_commands::CoreCommand;
use typecore_session::DRAIN_INTERVAL;
use typecore_session::Session;
use typeslides_doc::DeckModel;
use typeslides_panels::FindPage;
use typeslides_session::SlidesSession;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::settings::{OpenView, OpenZoom};
use typeslides_viewer::{HitPlace, View, Viewer};

/// One frame at the clock `now` with egui's input time `time`.
fn frame_at(ctx: &Context, v: &mut Viewer, now: Instant, time: f64) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(time),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic_at(ui.ctx(), now);
        v.show(ui);
    });
    output.textures_delta.clear();
}

/// A viewer watching a copy of the canvas's test deck in `dir`, opened.
fn watching(dir: &Path) -> (Viewer, PathBuf) {
    let root = deck_in(dir, "deck");
    let mut v = viewer_in(dir);
    v.open(Session::view(&root, Some(common::app_fonts())).unwrap());
    (v, root)
}

/// Waits until the session's watch holds a change, at most five seconds.
fn until_reported(v: &Viewer) {
    let start = Instant::now();
    while v.session().unwrap().watch_pending() == Some(0) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the watch reported nothing"
        );
        sleep(Duration::from_millis(10));
    }
}

/// Writes `to` in place of `from` in the slide file `slide` of the deck at `root`, and drains
/// the change at the clock `at`, egui's input time `time`.
fn edit(
    (ctx, v): (&Context, &mut Viewer),
    root: &Path,
    slide: &str,
    (from, to): (&str, &str),
    (at, time): (Instant, f64),
) {
    let file = root.join("slides").join(slide);
    let source = std::fs::read_to_string(&file).unwrap();
    assert!(source.contains(from), "{from:?} in {slide}");
    std::fs::write(&file, source.replace(from, to)).unwrap();
    until_reported(v);
    frame_at(ctx, v, at, time);
    assert_eq!(v.session().unwrap().watch_pending(), Some(0));
}

#[test]
fn the_notes_command_folds_and_opens_the_notes_pane() {
    let dir = scratch("panes-notes");
    let (mut v, _) = watching(&dir);
    let ctx = Context::default();
    frame_at(&ctx, &mut v, Instant::now(), 0.0);
    assert!(v.notes_open(), "the pane opens with the presentation");
    assert!(
        v.enabled(Command::Product(ViewerCommand::Notes))
            && v.checked(Command::Product(ViewerCommand::Notes))
    );
    assert!(v.run(&ctx, Command::Product(ViewerCommand::Notes)));
    assert!(!v.notes_open() && !v.checked(Command::Product(ViewerCommand::Notes)));
    assert!(v.run(&ctx, Command::Product(ViewerCommand::Notes)));
    assert!(v.notes_open());
    v.set_view(View::Sorter);
    assert!(
        !v.enabled(Command::Product(ViewerCommand::Notes)),
        "the sorter has no notes pane"
    );
}

#[test]
fn the_find_finds_the_notes_and_a_notes_hit_opens_a_folded_pane() {
    let dir = scratch("panes-notes-find");
    let (mut v, _) = watching(&dir);
    let ctx = Context::default();
    frame_at(&ctx, &mut v, Instant::now(), 0.0);
    v.run(&ctx, Command::Product(ViewerCommand::Notes));
    assert!(!v.notes_open());
    v.search("regions");
    let (hits, current) = v.hits();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(
        (hits[0].page, hits[0].place),
        (FindPage::Slide(0), HitPlace::Notes)
    );
    assert!(!hits[0].boxes.is_empty(), "the notes hit has its boxes");
    assert_eq!(hits[0].excerpt.matched, "regions");
    assert_eq!(current, Some(0));
    assert!(v.notes_open(), "a hit in the notes opens the folded pane");
    assert!(
        v.canvas().highlights.is_empty(),
        "a notes hit marks nothing on the slide"
    );

    // 「region」 is on the slide and in its notes: the slide's own hit comes first.
    v.search("region");
    let places: Vec<_> = v.hits().0.iter().map(|h| (h.page, h.place)).collect();
    assert_eq!(
        places,
        vec![
            (FindPage::Slide(0), HitPlace::Slide),
            (FindPage::Slide(0), HitPlace::Notes)
        ]
    );
    assert_eq!(v.canvas().highlights.len(), v.hits().0[0].boxes.len());

    v.close_find();
    assert!(v.hits().0.is_empty() && v.canvas().highlights.is_empty());
}

#[test]
fn an_edit_searches_again_only_its_slide_and_k_edits_keep_the_hits_flat() {
    let dir = scratch("panes-find-edit");
    let (mut v, root) = watching(&dir);
    let ctx = Context::default();
    let start = Instant::now();
    for k in 0..10 {
        sleep(Duration::from_millis(25));
        frame_at(&ctx, &mut v, start + DRAIN_INTERVAL * k, 0.0);
    }
    let mut at = start + DRAIN_INTERVAL * 11;
    frame_at(&ctx, &mut v, at, 0.0);
    v.search("column");
    assert_eq!(v.hits().0.len(), 2);
    v.next_hit(true);
    let current = v.hits().1;
    let notes_before = v.canvas().notes.cache().work();
    let words = ["Costs fell.", "Costs held."];
    for k in 0..6 {
        at += DRAIN_INTERVAL * 2;
        let (from, to) = (words[(k + 1) % 2], words[k % 2]);
        edit(
            (&ctx, &mut v),
            &root,
            "words.tsx",
            (from, to),
            (at, k as f64),
        );
        assert_eq!(v.hits().0.len(), 2, "edit {k}: the other slide's hits stay");
        assert_eq!(v.hits().1, current, "edit {k}: the current hit stays");
        assert_eq!(v.slide(), 1, "edit {k}: the slide shown stays");
    }
    let notes = v.canvas().notes.cache().work() - notes_before;
    assert_eq!(
        notes, 6,
        "one edit draws again the notes of the slide it changed only"
    );

    // A hit on the slide an edit changes is found again there.
    at += DRAIN_INTERVAL * 2;
    v.search("Costs");
    assert_eq!(v.hits().0.len(), 1);
    edit(
        (&ctx, &mut v),
        &root,
        "words.tsx",
        ("Costs held.", "Costs held. Costs rose."),
        (at, 20.0),
    );
    assert_eq!(
        v.hits().0.len(),
        2,
        "the changed slide's hits are found again"
    );
}

/// What the window itself did (a slide it hid, the ink it saved) is no change from outside: the
/// slide it changed is not marked 「방금 바뀜」, even with marking on and following on, and the
/// window does not move to it (viewer.md 「잉크 저장」).
#[test]
fn a_slide_this_window_hid_is_no_change_from_outside() {
    let dir = scratch("panes-own-hide");
    let (mut v, _) = watching(&dir);
    let ctx = Context::default();
    v.change_settings(|s| s.follow_changes = true);
    let start = Instant::now();
    for k in 0..10 {
        sleep(Duration::from_millis(25));
        frame_at(&ctx, &mut v, start + DRAIN_INTERVAL * k, 0.0);
    }
    v.go_to(1);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::HideSlide)));
    let hidden = |v: &Viewer| {
        DeckModel::of(v.session().unwrap().built().unwrap())
            .deck
            .slides[1]
            .slide
            .show
            == Some(false)
    };
    let mut k = 11;
    while !hidden(&v) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the slide was not hidden"
        );
        sleep(Duration::from_millis(25));
        frame_at(&ctx, &mut v, start + DRAIN_INTERVAL * k, 0.0);
        k += 1;
    }
    assert!(
        v.just_changed().is_empty(),
        "a slide this window hid is marked as changed from outside"
    );
    assert_eq!(v.slide(), 1, "the window moved to the slide it hid");
}

#[test]
fn a_changed_slide_is_marked_for_a_few_seconds_and_followed_when_asked() {
    let dir = scratch("panes-changed");
    let (mut v, root) = watching(&dir);
    let ctx = Context::default();
    let start = Instant::now();
    for k in 0..10 {
        sleep(Duration::from_millis(25));
        frame_at(&ctx, &mut v, start + DRAIN_INTERVAL * k, 0.0);
    }
    let words_key = DeckModel::of(v.session().unwrap().built().unwrap())
        .deck
        .slides[0]
        .key
        .clone();
    let mut at = start + DRAIN_INTERVAL * 11;
    frame_at(&ctx, &mut v, at, 10.0);
    v.go_to(1);
    at += DRAIN_INTERVAL * 2;
    edit(
        (&ctx, &mut v),
        &root,
        "words.tsx",
        ("Costs held.", "Costs fell."),
        (at, 10.0),
    );
    assert_eq!(v.just_changed(), vec![words_key.clone()]);
    assert_eq!(v.slide(), 1, "the slide shown does not move by default");
    frame_at(&ctx, &mut v, at, 12.9);
    assert_eq!(v.just_changed().len(), 1, "still marked within the seconds");
    frame_at(&ctx, &mut v, at, 13.1);
    assert!(
        v.just_changed().is_empty(),
        "the mark goes after its seconds"
    );

    v.change_settings(|s| s.mark_changed = false);
    v.change_settings(|s| s.follow_changes = true);
    at += DRAIN_INTERVAL * 2;
    edit(
        (&ctx, &mut v),
        &root,
        "words.tsx",
        ("Costs fell.", "Costs rose."),
        (at, 20.0),
    );
    assert!(v.just_changed().is_empty(), "marking is off");
    assert_eq!(v.slide(), 0, "the changed slide is opened");

    v.set_view(View::Reading);
    let shown = v.slide();
    at += DRAIN_INTERVAL * 2;
    edit(
        (&ctx, &mut v),
        &root,
        "columns.tsx",
        ("Down the column", "Down the row"),
        (at, 30.0),
    );
    assert_eq!(v.slide(), shown, "a show never moves to a changed slide");
}

#[test]
fn the_comments_pane_reads_both_kinds_of_comments_and_shows_a_thread_s_slide() {
    let dir = scratch("panes-comments");
    let root = commented_deck(&dir);
    let mut v = viewer_in(&dir);
    v.open(Session::view(&root, Some(common::app_fonts())).unwrap());
    let ctx = Context::default();
    frame_at(&ctx, &mut v, Instant::now(), 0.0);
    let (threads, _) = v.comment_threads();
    assert_eq!(threads.len(), 2, "{threads:?}");
    assert_eq!(threads[0].page, 0);
    assert_eq!(threads[0].comment.author.as_deref(), Some("김지원"));
    assert_eq!(threads[0].comment.initials.as_deref(), Some("JW"));
    assert_eq!(threads[0].comment.text.trim(), "Is this final?");
    assert!(threads[0].comment.date.is_some());
    assert_eq!(threads[0].replies.len(), 1);
    assert_eq!(threads[0].replies[0].author.as_deref(), Some("이도윤"));
    assert_eq!(threads[0].replies[0].text, "확인 완료");
    assert_eq!(threads[1].page, 1);
    assert_eq!(threads[1].comment.author.as_deref(), Some("박서연"));
    assert_eq!(threads[1].comment.text.trim(), "Swap the columns.");
    assert!(!v.comments_open(), "the pane opens closed by default");
    assert!(v.enabled(Command::Product(ViewerCommand::Comments)));
    assert!(v.run(&ctx, Command::Product(ViewerCommand::Comments)));
    assert!(v.comments_open() && v.checked(Command::Product(ViewerCommand::Comments)));
    v.show_thread(1);
    assert_eq!(v.slide(), 1);
    assert_eq!(v.comment_threads().1, Some(1));
}

#[test]
fn a_presentation_without_comments_offers_no_comments_command() {
    let dir = scratch("panes-no-comments");
    let (mut v, _) = watching(&dir);
    let ctx = Context::default();
    frame_at(&ctx, &mut v, Instant::now(), 0.0);
    assert!(v.comment_threads().0.is_empty());
    assert!(!v.enabled(Command::Product(ViewerCommand::Comments)));
    assert!(!v.run(&ctx, Command::Product(ViewerCommand::Comments)));
}

#[test]
fn the_view_settings_reach_what_a_presentation_opens_with() {
    let dir = scratch("panes-view-settings");
    let root = commented_deck(&dir);
    let mut v = viewer_in(&dir);
    v.change_settings(|s| {
        s.open_view = OpenView::Sorter;
        s.show_notes = false;
        s.open_comments = true;
    });
    v.open(Session::view(&root, Some(common::app_fonts())).unwrap());
    assert_eq!(v.view(), View::Sorter);
    assert!(!v.notes_open());
    assert!(
        v.comments_open(),
        "a presentation with comments opens its pane"
    );

    // 「마지막으로 쓴 보기」 and 「마지막 배율」 open as the last presentation was left.
    let ctx = Context::default();
    v.change_settings(|s| {
        s.open_view = OpenView::Last;
        s.open_zoom = OpenZoom::Last;
    });
    v.set_view(View::Normal);
    v.run(&ctx, Command::Core(CoreCommand::ZoomIn));
    let zoom = v.settings().last_zoom;
    assert!(zoom.is_some());
    v.open(Session::view(&root, Some(common::app_fonts())).unwrap());
    assert_eq!(v.view(), View::Normal);
    assert_eq!(v.canvas().zoom, Zoom::Scale(zoom.unwrap()));
}

#[test]
fn an_edit_reads_again_only_the_comments_of_its_slide() {
    let dir = scratch("panes-comments-edit");
    let root = commented_deck(&dir);
    let mut v = viewer_in(&dir);
    v.open(Session::view(&root, Some(common::app_fonts())).unwrap());
    let ctx = Context::default();
    let start = Instant::now();
    for k in 0..10 {
        sleep(Duration::from_millis(25));
        frame_at(&ctx, &mut v, start + DRAIN_INTERVAL * k, 0.0);
    }
    let mut at = start + DRAIN_INTERVAL * 11;
    frame_at(&ctx, &mut v, at, 0.0);
    let before = v.comment_threads().0.to_vec();
    assert_eq!(before.len(), 2);
    // An edit on the second slide's shapes: its legacy comment is read again, the first slide's
    // thread is kept as it was.
    at += DRAIN_INTERVAL * 2;
    edit(
        (&ctx, &mut v),
        &root,
        "columns.tsx",
        ("Down the column", "Down the row"),
        (at, 1.0),
    );
    assert_eq!(v.comment_threads().0, &before[..]);
    // An edit of the first slide's comment shows its new text.
    at += DRAIN_INTERVAL * 2;
    edit(
        (&ctx, &mut v),
        &root,
        "words.tsx",
        ("Is this final?", "Is this the final figure?"),
        (at, 2.0),
    );
    let (threads, _) = v.comment_threads();
    assert_eq!(threads.len(), 2);
    assert_eq!(threads[0].comment.text.trim(), "Is this the final figure?");
    assert_eq!(threads[1], before[1]);
}
