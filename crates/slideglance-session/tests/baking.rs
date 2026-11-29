//! A writing session puts off computing its corrected pictures and computes them apart; a
//! viewing session computes them in its builds (`slideglance-session`'s `session/baking.rs`).

mod common;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use common::{BOUND, compare, corrected_deck as deck, landed};
use slideglance_doc::{DeckModel, ENTRY};
use slideglance_image::corrections::Corrections;
use slideglance_session::SlidesSession;
use slideglance_session::SlidesSnapshotOf;
use slideglance_session::SlidesThread;

use slideglance_model::deck::Deck;
use slideglance_registry::kinds::SLIDE;
use slideglance_session::Opening;
use typecore_doc::DocError;
use typecore_model::assets::AssetId;
use typecore_session::SourcePatch;
use typecore_session::{Event, Session, SessionThread};

fn brightness(percent: i32) -> Corrections {
    Corrections {
        brightness: percent * 1000,
        ..Corrections::NEUTRAL
    }
}

/// The patch replacing the first `from` of `file` with `to`.
fn replace(s: &Session, file: &str, from: &str, to: &str) -> SourcePatch {
    let text = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let at = text
        .find(from)
        .unwrap_or_else(|| panic!("{file} has no {from:?}"));
    SourcePatch {
        file: file.into(),
        range: at..at + from.len(),
        text: to.into(),
    }
}

/// A writing session's first build shows a provisional picture and computes nothing; the
/// computation ends off the session's thread, wakes the owner, and the build `poll_bakes`
/// makes takes the computed picture, draws the slide again and equals the full path.
#[test]
fn a_writing_session_computes_its_corrected_pictures_apart_and_takes_them() {
    let mut s = Session::from_files(deck("20%", None), ENTRY, None);
    let woken = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&woken);
    s.set_bake_waker(Arc::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
    }));
    assert_eq!(s.work().pictures_corrected, 0, "nothing computed to build");
    assert_eq!(s.work().pictures_previewed, 1);
    assert!(s.baking("img/big.png", &brightness(20)));
    assert!(
        compare(&s).is_err(),
        "a provisional picture is not the full path's"
    );
    s.take_drawn_changes();
    assert!(landed(&mut s), "the computation lands");
    assert_eq!(woken.load(Ordering::Relaxed), 1, "the owner was woken once");
    assert_eq!(s.work().pictures_corrected, 1);
    assert!(s.bakes_idle());
    assert!(!s.baking("img/big.png", &brightness(20)));
    let drawn = s.take_drawn_changes();
    assert!(drawn.all || drawn.contains(SLIDE, "one"), "{drawn:?}");
    compare(&s).unwrap();
    assert!(!s.poll_bakes(), "nothing more to take");
}

/// A viewing session computes the picture in its build and puts nothing off.
#[test]
fn a_viewing_session_computes_its_corrected_pictures_in_its_builds() {
    let mut s = Session::view_files(deck("20%", None), ENTRY, None);
    assert_eq!(s.work().pictures_corrected, 1);
    assert_eq!(s.work().pictures_previewed, 0);
    assert!(s.bakes_idle());
    assert!(!s.poll_bakes());
    compare(&s).unwrap();
}

/// One computation runs at a time; a build that succeeded replaces what waits by what it put
/// off, so a correction no longer written is never computed, and an edit of another slide adds
/// no computation and makes no provisional picture.
#[test]
fn the_queue_is_what_the_last_build_put_off() {
    let mut s = Session::from_files(deck("20%", Some("10%")), ENTRY, None);
    assert_eq!(s.work().pictures_previewed, 2);
    assert!(s.baking("img/big.png", &brightness(20)));
    assert!(s.baking("img/big2.png", &brightness(10)));
    let edit = replace(
        &s,
        "slides/two.tsx",
        r#"brightness: "10%""#,
        r#"brightness: "30%""#,
    );
    s.edit(&[edit]).unwrap();
    assert!(
        !s.baking("img/big2.png", &brightness(10)),
        "no longer written"
    );
    assert!(s.baking("img/big2.png", &brightness(30)));
    assert_eq!(s.work().pictures_previewed, 3, "one for the edit");
    let title = replace(&s, "slides/one.tsx", "분기 보고", "분기 보고서");
    s.edit(&[title]).unwrap();
    assert_eq!(s.work().pictures_previewed, 3, "none for an edit elsewhere");
    let until = Instant::now() + BOUND;
    while !s.bakes_idle() && Instant::now() < until {
        s.poll_bakes();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(s.bakes_idle());
    assert_eq!(
        s.work().pictures_corrected,
        2,
        "the 10 % picture was never computed"
    );
    compare(&s).unwrap();
}

/// Undo and redo of a correction: each step shows the corrections it goes back to, computed
/// apart, and equals the full path once it lands.
#[test]
fn undo_and_redo_of_a_correction_take_their_computed_pictures() {
    let mut s = Session::from_files(deck("20%", None), ENTRY, None);
    assert!(landed(&mut s));
    let edit = replace(
        &s,
        "slides/one.tsx",
        r#"brightness: "20%""#,
        r#"brightness: "40%""#,
    );
    s.edit(&[edit]).unwrap();
    assert!(s.baking("img/big.png", &brightness(40)));
    assert!(landed(&mut s));
    compare(&s).unwrap();
    s.undo().unwrap();
    // The 20 % picture is computed again (a full build dropped it) or taken where it is held.
    if s.baking("img/big.png", &brightness(20)) {
        assert!(landed(&mut s));
    }
    compare(&s).unwrap();
    s.redo().unwrap();
    if s.baking("img/big.png", &brightness(40)) {
        assert!(landed(&mut s));
    }
    compare(&s).unwrap();
}

/// Closing a session while a picture is computed: the one waiting never starts, the one
/// running ends with its thread, and nothing the session made is held afterwards.
#[test]
fn closing_a_session_stops_its_computations_and_leaks_no_thread() {
    let mut s = Session::from_files(deck("20%", Some("10%")), ENTRY, None);
    let waker: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    s.set_bake_waker(Arc::clone(&waker));
    let bakes = s.bakes().expect("a presentation corrects pictures").clone();
    assert!(!s.bakes_idle());
    drop(s);
    let until = Instant::now() + BOUND;
    while Arc::strong_count(&waker) > 1 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        Arc::strong_count(&waker),
        1,
        "the computation's thread ended"
    );
    assert!(
        bakes.computed() <= 1,
        "the waiting computation never started: {}",
        bakes.computed()
    );
}

/// The identity of the corrected picture `deck` holds.
fn corrected_id(deck: &Deck) -> Option<AssetId> {
    let path = deck
        .assets
        .paths()
        .find(|p| p.starts_with(".corrected/"))
        .expect("a corrected picture")
        .to_string();
    deck.assets.id(&path)
}

fn describe(error: &DocError) -> String {
    error.to_string()
}

/// A deck folder opened to write it on a session thread: the opened snapshot shows the
/// provisional picture, and the thread sends the snapshot of the build that takes the computed
/// one when it lands, unasked.
#[test]
fn a_session_thread_sends_the_build_that_takes_a_landed_picture() {
    let files = deck("20%", None);
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("baking-thread");
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    for (path, bytes) in &files {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    let full = slideglance_doc::build(&files, ENTRY, None).unwrap();
    let thread = SessionThread::start(Opening::Write(root.clone()), None, describe).unwrap();
    let opened = match thread.wait_event(BOUND) {
        Some(Event::Opened(Ok(snapshot))) => snapshot,
        _ => panic!("the deck did not open"),
    };
    let shown = opened.deck().map(|deck| corrected_id(deck)).unwrap();
    let full_model = DeckModel::of(&full);
    assert_ne!(shown, corrected_id(&full_model.deck), "provisional first");
    let landed = match thread.wait_event(BOUND) {
        Some(Event::Built(snapshot)) => snapshot,
        _ => panic!("no build came"),
    };
    let taken = landed.deck().map(|deck| corrected_id(deck)).unwrap();
    assert_eq!(
        taken,
        corrected_id(&full_model.deck),
        "the computed picture"
    );
    drop(thread);
    std::fs::remove_dir_all(&root).unwrap();
}
