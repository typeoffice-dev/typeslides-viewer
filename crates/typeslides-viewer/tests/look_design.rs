//! The look's values and lists against viewer.md, the design document that is their source: the
//! times and distances of the touch table that tell the gestures apart, the busy progress bar's
//! segment and timing, the icons the look draws, and the mark the web page assembles, which is
//! the design asset byte for byte.
#![cfg(not(target_arch = "wasm32"))]

mod typecore;
#[path = "support/viewer_md.rs"]
mod viewer_md;

use std::time::Duration;

use typecore_look::Icon;
use typecore_look::tokens::progress;
use typecore_look::tokens::touch::{
    DOUBLE_PRESS, DOUBLE_PRESS_REACH, EDGE, LONG_PRESS, LONG_PRESS_REACH, SWIPE, SWIPE_RATIO,
};

/// The numbers of the table row that starts with the input `name`, in the order written.
fn numbers_of(name: &str) -> Vec<f64> {
    let doc = viewer_md::viewer_md();
    let prefix = format!("| {name} | ");
    let row = doc
        .lines()
        .find(|l| l.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no row of {name}"));
    let cell = row[prefix.len()..].split(" | ").next().unwrap();
    let mut out = Vec::new();
    let mut digits = String::new();
    for c in cell.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || (c == '.' && !digits.is_empty()) {
            digits.push(c);
        } else if !digits.is_empty() {
            out.push(digits.parse().unwrap());
            digits.clear();
        }
    }
    out
}

#[test]
fn the_values_that_tell_the_gestures_apart_are_the_touch_table_s() {
    assert_eq!(
        numbers_of("길게 누르기"),
        [LONG_PRESS, f64::from(LONG_PRESS_REACH)]
    );
    assert_eq!(
        numbers_of("두 번 누르기"),
        [DOUBLE_PRESS, f64::from(DOUBLE_PRESS_REACH)]
    );
    assert_eq!(numbers_of("밀기"), [f64::from(SWIPE)]);
    assert_eq!(f64::from(SWIPE_RATIO), 2.0);
    assert_eq!(numbers_of("화면 가장자리"), [f64::from(EDGE)]);
}

#[test]
fn the_icons_are_the_ones_viewer_md_lists() {
    let doc = viewer_md::viewer_md();
    // The viewer's icons and the ones the editor uses besides them, each listed in a sentence.
    let listed_after = |opening: &str| -> Vec<String> {
        let start = doc.find(opening).expect("viewer.md lists the icons");
        let sentence = &doc[start..start + doc[start..].find("이다.").expect("the list ends")];
        sentence
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    };
    let mut listed = listed_after("뷰어가 쓰는 아이콘은");
    listed.extend(listed_after("편집기가 더 쓰는 아이콘은"));
    let mut names: Vec<&str> = Icon::ALL.iter().map(|i| i.name()).collect();
    let mut listed: Vec<&str> = listed.iter().map(String::as_str).collect();
    names.sort_unstable();
    listed.sort_unstable();
    assert_eq!(names, listed, "the icons of the document and of the look");
}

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

#[test]
fn the_mark_is_the_design_asset() {
    let own = typecore::read("typecore-look", "assets/slideglance-mark.svg");
    assert_eq!(own, viewer_md::design_file("assets/slideglance-mark.svg"));
    assert!(
        viewer_md::viewer_md().contains("`docs/design/assets/slideglance-mark.svg`"),
        "viewer.md's asset table names no slideglance-mark.svg"
    );
    for slab in ["sg-slab-bottom", "sg-slab-middle", "sg-slab-top"] {
        assert!(
            own.contains(&format!("id=\"{slab}\"")),
            "the mark has no {slab}"
        );
    }
}
