//! The normal view's frames of the mockup's 「뷰어」 group, each drawn by the viewer in the state
//! the frame shows and kept as a snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes
//! them again), and what their parts publish and do when pressed:
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 노트 창 접음」 | `normal_notes_folded` |
//! | 「뷰어 · 확대」 | `normal_zoomed` |
//! | 「뷰어 · 슬라이드에서 찾기」 | `normal_find` |
//! | 「뷰어 · 찾기 결과 없음」 | `normal_find_none` |
//! | 「뷰어 · 메모 창」 | `normal_comments` |

#[path = "support/pseudo.rs"]
mod pseudo;
mod support;

use jiff::tz::{self, TimeZone};
use std::path::Path;
use typecore_panels::keys::PANELS_COMMENTS_PANE_NAME;
use typecore_panels::keys::PANELS_FIND_RESULTS_NAME;
use typeslides_panels::keys::{VIEWER_NOTES_PANE_NAME, VIEWER_NOTES_RESIZE_NAME};

use egui::{Context, Rect, Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{Framed, commented_deck, deck_in, framed, scratch, settle, status_bar, viewer_in};
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_canvas::Zoom;
use typecore_commands::CoreCommand;
use typecore_l10n::{Key, Language, Localizer};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::{Viewer, resources};

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The windows the fit run draws each frame in.
const WINDOWS: [(f32, f32); 2] = [(1280.0, 800.0), (800.0, 600.0)];

/// The viewer of `dir`'s app data over the presentation folder `deck`, opened, drawing the title
/// bar under the macOS window buttons.
fn opened(dir: &Path, deck: &Path) -> Viewer {
    let mut v = viewer_in(dir);
    v.open_path(deck);
    support::opened(&mut v);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v
}

/// Makes the frame a state draws in a folder of its own, in a language and a window.
type MakeFrame = fn(&Path, Language, (f32, f32)) -> Harness<'static, Framed>;

fn drawn(v: Viewer, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut h = framed(v, language, size);
    settle(&mut h, |s| &s.viewer);
    h
}

fn notes_folded(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut v = opened(dir, &deck_in(dir, "분기 보고"));
    let ctx = Context::default();
    v.run(&ctx, Command::Product(ViewerCommand::Notes));
    drawn(v, language, size)
}

fn zoomed(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut v = opened(dir, &deck_in(dir, "분기 보고"));
    let ctx = Context::default();
    // ⌘+ from 100 % up to the frame's 200 %.
    while v.canvas().zoom != Zoom::Scale(2.0) {
        assert!(
            v.run(&ctx, Command::Core(CoreCommand::ZoomIn)),
            "200 % is a step of the zoom"
        );
    }
    drawn(v, language, size)
}

fn find(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut v = opened(dir, &deck_in(dir, "분기 보고"));
    v.search("column");
    drawn(v, language, size)
}

fn find_none(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut v = opened(dir, &deck_in(dir, "분기 보고"));
    v.search("nowhere in the deck");
    drawn(v, language, size)
}

fn comments(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut v = opened(dir, &commented_deck(dir));
    let ctx = Context::default();
    v.run(&ctx, Command::Product(ViewerCommand::Comments));
    v.show_thread(0);
    drawn(v, language, size)
}

/// Every frame: its snapshot name and the state it draws.
const FRAMES: &[(&str, MakeFrame)] = &[
    ("normal_notes_folded", notes_folded),
    ("normal_zoomed", zoomed),
    ("normal_find", find),
    ("normal_find_none", find_none),
    ("normal_comments", comments),
];

fn frame(name: &str) -> Harness<'static, Framed> {
    let (_, make) = FRAMES.iter().find(|(n, _)| *n == name).unwrap();
    make(&scratch(&format!("frame-{name}")), Language::Korean, WINDOW)
}

fn text(key: Key) -> String {
    Localizer::new(Language::Korean, &resources())
        .text(key)
        .as_str()
        .to_owned()
}

#[test]
fn notes_pane_open_and_folded() {
    let dir = scratch("frame-notes-open");
    let h = drawn(
        opened(&dir, &deck_in(&dir, "분기 보고")),
        Language::Korean,
        WINDOW,
    );
    h.get_by_role_and_label(Role::Document, &text(VIEWER_NOTES_PANE_NAME));
    h.get_by_role_and_label(Role::Splitter, &text(VIEWER_NOTES_RESIZE_NAME));
    let mut h = frame("normal_notes_folded");
    assert!(!h.state().viewer.notes_open());
    assert!(
        h.query_by_label(&text(VIEWER_NOTES_PANE_NAME)).is_none(),
        "the folded pane is gone"
    );
    h.snapshot("normal_notes_folded");
}

#[test]
fn zoomed_slide_has_scroll_bars() {
    let mut h = frame("normal_zoomed");
    assert_eq!(h.get_all_by_role(Role::ScrollBar).count(), 2);
    h.snapshot("normal_zoomed");
}

#[test]
fn find_lists_its_results_and_a_row_shows_its_hit() {
    let mut h = frame("normal_find");
    h.get_by_role_and_label(Role::List, &text(PANELS_FIND_RESULTS_NAME));
    h.snapshot("normal_find");
    let rows: Vec<String> = h
        .get_all_by_role(Role::ListItem)
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| l.starts_with("슬라이드 2 "))
        .collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    h.get_by_label(&rows[1]).click();
    h.run();
    assert_eq!(h.state().viewer.hits().1, Some(1));
}

#[test]
fn find_without_a_result() {
    let mut h = frame("normal_find_none");
    assert!(h.state().viewer.hits().0.is_empty());
    assert!(h.query_by_label(&text(PANELS_FIND_RESULTS_NAME)).is_none());
    h.snapshot("normal_find_none");
}

#[test]
fn comments_pane_shows_the_threads() {
    let mut h = frame("normal_comments");
    assert!(
        h.query_all_by_label(&text(PANELS_COMMENTS_PANE_NAME))
            .count()
            >= 2,
        "the pane's title beside the status bar's 「메모」"
    );
    let threads = h
        .get_all_by_role(Role::Button)
        .filter(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("김지원") || l.starts_with("박서연"))
        })
        .count();
    assert_eq!(threads, 2);
    h.snapshot("normal_comments");
    // The modern thread records 09:00 in UTC: in a zone nine hours ahead it shows 18:00, the
    // legacy one its local time as written.
    let hours = |h: &Harness<'static, Framed>| {
        h.state()
            .viewer
            .comment_threads()
            .0
            .iter()
            .map(|t| t.comment.date.map(|d| d.time.hour.number()))
            .collect::<Vec<_>>()
    };
    assert_eq!(hours(&h), [Some(9), Some(15)]);
    h.state_mut()
        .viewer
        .set_time_zone(TimeZone::fixed(tz::offset(9)));
    assert_eq!(hours(&h), [Some(18), Some(15)]);
}

/// Every frame fits in the pseudo language, Korean and English, in every window.
#[test]
fn every_normal_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            for (name, make) in FRAMES {
                let harness = make(&scratch(&format!("fits-{name}")), language, size);
                let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
                let label = format!("{name}, {language:?}, {size:?}");
                if !matches!(*name, "normal_find" | "normal_comments") {
                    pseudo::assert_fits_scrolled(harness.output(), screen, &label);
                    continue;
                }
                let bar = status_bar(screen);
                // The results list lies over the slide by design, and with the comments pane
                // open a status bar segment wider than its room ends in an ellipsis with its
                // whole text as its tooltip (viewer.md 「창 구성」 좁은 창).
                let found: Vec<_> = pseudo::findings(harness.output(), screen)
                    .into_iter()
                    .filter(|f| !f.cut_at_scroll_edge())
                    .filter(|f| {
                        *name != "normal_find" || !matches!(f.cut, pseudo::Cut::Overlaps(_))
                    })
                    .filter(|f| !(f.cut == pseudo::Cut::Elided && bar.contains_rect(f.at)))
                    .collect();
                assert!(found.is_empty(), "{label}: {found:#?}");
            }
        }
    });
}
