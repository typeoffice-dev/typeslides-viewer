//! The desktop app's log: a refused window-place save reaches its file, and the files stay
//! within their bound however much is written.
//!
//! The logger is installed once a process, so this file holds one test and installs it once.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::fs;
use std::path::Path;

use slideglance_viewer::app_data::AppData;
use slideglance_viewer::app_data::VIEWER;
use typecore_app::app_log::{AppLog, LOG_FILES_KEPT, log_file};
use typecore_app::window_place::{WindowPlaces, WindowTracker};

/// The file bound the test installs the log with, small enough to roll it over many times.
const BOUND: u64 = 4096;

/// One line written past the bound, with what the format puts before it.
const LINE: &str = "a line written to roll the log over, longer than most of the app's lines";

fn files(dir: &Path) -> Vec<(String, u64)> {
    let mut found: Vec<(String, u64)> = fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                e.metadata().unwrap().len(),
            )
        })
        .collect();
    found.sort();
    found
}

#[test]
fn a_refused_save_reaches_the_log_and_the_log_stays_bounded() {
    let dir = support::scratch("app-log");
    let log = AppLog::install_bounded(&VIEWER, &dir.join("app-data"), BOUND).unwrap();

    // App data whose folder is a file: the places cannot be saved.
    let blocked = dir.join("blocked");
    fs::write(&blocked, b"not a folder").unwrap();
    let mut tracker = WindowTracker::new(WindowPlaces::default());
    assert!(tracker.save(&AppData::new(VIEWER, blocked)).is_err());
    log.flush();
    let text = fs::read_to_string(log.dir().join(log_file(&VIEWER))).unwrap();
    assert!(
        text.contains("the window places were not saved"),
        "the log holds {text:?}"
    );

    // Written past the bound K times over, the files kept stay at the same count and size.
    let line = format!("{LINE} {}", "-".repeat(64));
    let room = (LOG_FILES_KEPT as u64 + 1) * (BOUND + 512);
    let mut counts = Vec::new();
    for _ in 0..8 {
        for _ in 0..200 {
            log::warn!("{line}");
        }
        log.flush();
        let found = files(log.dir());
        let total: u64 = found.iter().map(|(_, len)| len).sum();
        assert!(found.len() <= LOG_FILES_KEPT + 1, "the log keeps {found:?}");
        assert!(total <= room, "the log holds {total} bytes: {found:?}");
        assert!(
            found.iter().any(|(name, _)| *name == log_file(&VIEWER)),
            "no file is being written: {found:?}"
        );
        counts.push(found.len());
    }
    assert!(
        counts.iter().all(|&c| c == LOG_FILES_KEPT + 1),
        "the files kept: {counts:?}"
    );
}
