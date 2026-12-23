//! The watch is bounded between drains: it holds each changed path once and at most
//! `WATCH_CAPACITY` of them, and a burst past that is still taken whole by the next drain.

use crate::common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::deck_copy;
use typecore_session::Session;
use typecore_session::WATCH_CAPACITY;
use typeslides_session::SlidesSession;

const K: usize = 4;

/// Samples what the watch holds for `span` without draining it, returning the largest count
/// seen.
fn largest_pending(s: &Session, span: Duration) -> usize {
    let deadline = Instant::now() + span;
    let mut largest = 0;
    while Instant::now() < deadline {
        largest = largest.max(s.watch_pending().unwrap());
        std::thread::sleep(Duration::from_millis(10));
    }
    largest
}

/// Drains until the session takes a change, for up to ten seconds.
fn take(s: &mut Session) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if s.wait_for_changes(Duration::from_millis(500)).unwrap() {
            return true;
        }
    }
    false
}

fn write_burst(root: &Path, count: usize, round: usize) {
    for i in 0..count {
        let file = root.join(format!("burst/f{i:04}.txt"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!("round {round} file {i}")).unwrap();
    }
}

#[test]
fn a_burst_past_the_capacity_is_held_bounded_and_taken_whole_k_times() {
    let root = deck_copy("watch-burst");
    let mut s = Session::open(&root, None).unwrap();
    let count = WATCH_CAPACITY + WATCH_CAPACITY / 4;
    let mut held = Vec::new();
    for round in 0..K {
        write_burst(&root, count, round);
        let largest = largest_pending(&s, Duration::from_secs(2));
        assert!(
            largest <= WATCH_CAPACITY,
            "round {round}: the watch held {largest} paths"
        );
        assert!(take(&mut s), "round {round}: the burst was not taken");
        // Events still arriving after the first drain are taken by the next ones.
        while s.wait_for_changes(Duration::from_millis(300)).unwrap() {}
        for i in 0..count {
            let path = format!("burst/f{i:04}.txt");
            let bytes = s.files().read(&path).unwrap().to_vec();
            assert_eq!(
                bytes,
                format!("round {round} file {i}").into_bytes(),
                "round {round}: {path} was missed"
            );
        }
        assert_eq!(s.watch_pending(), Some(0));
        held.push(s.files().len());
    }
    assert!(
        held.windows(2).all(|w| w[0] == w[1]),
        "files held per round: {held:?}"
    );
}

#[test]
fn a_file_written_many_times_is_held_once() {
    let root = deck_copy("watch-once");
    let mut s = Session::open(&root, None).unwrap();
    let file = root.join("burst/one.txt");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    // What the opening wrote (the lock file) and the new folder are reported apart from the
    // file's writes, and can arrive late: take them before counting.
    while s.wait_for_changes(Duration::from_millis(300)).unwrap() {}
    for round in 0..K {
        for i in 0..200 {
            std::fs::write(&file, format!("{round} {i}")).unwrap();
        }
        let largest = largest_pending(&s, Duration::from_millis(500));
        assert!(
            largest <= 2,
            "round {round}: held {largest} paths for one file"
        );
        assert!(take(&mut s));
        assert_eq!(
            &*s.files().read("burst/one.txt").unwrap(),
            format!("{round} 199").as_bytes()
        );
    }
}
