//! The busy progress bar's numbers are those viewer.md states for a bar whose progress is not
//! known: a segment of 30% of the bar that crosses it every 1.5 seconds, redrawn every 33 ms
//! while it is drawn.

#[path = "common/viewer_md.rs"]
mod viewer_md;

use std::time::Duration;

use slideglance_look::tokens::progress;

#[test]
fn the_busy_segment_and_its_timing_are_the_ones_viewer_md_states() {
    let doc = viewer_md::viewer_md();
    let row = doc
        .lines()
        .find(|l| l.starts_with("| 빌드하는 중 |"))
        .expect("viewer.md's 빌드하는 중 row");
    let after = |marker: &str| -> &str {
        row.split(marker)
            .nth(1)
            .unwrap_or_else(|| panic!("the row has no {marker}"))
    };
    let number = |text: &str| -> f64 {
        text.chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<String>()
            .parse()
            .expect("a number")
    };
    // 「막대의 30%인 조각이 1.5초마다 지나간다」
    let share = number(after("막대의 "));
    let period = number(after("조각이 "));
    // 「그리는 동안만 33 ms마다」
    let frame = number(after("그리는 동안만 "));
    assert!((f64::from(progress::BUSY_SEGMENT) - share / 100.0).abs() < 1e-6);
    assert_eq!(progress::BUSY_PERIOD, Duration::from_secs_f64(period));
    assert_eq!(progress::BUSY_FRAME, Duration::from_millis(frame as u64));
}
