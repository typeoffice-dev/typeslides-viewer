//! The times and distances that tell a press, a long press, a double press and a swipe apart are
//! the values of viewer.md's 「터치 치수」 table (viewer.md 「터치 제스처」), and the readers
//! change their answer exactly at them.

#[path = "common/viewer_md.rs"]
mod viewer_md;

use egui::{Event, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};
use slideglance_look::gesture::{DoublePressReader, Swipe};
use slideglance_look::tokens::touch::{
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
        [f64::from(LONG_PRESS), f64::from(LONG_PRESS_REACH)]
    );
    assert_eq!(
        numbers_of("두 번 누르기"),
        [DOUBLE_PRESS, f64::from(DOUBLE_PRESS_REACH)]
    );
    assert_eq!(numbers_of("밀기"), [f64::from(SWIPE)]);
    assert_eq!(f64::from(SWIPE_RATIO), 2.0);
    assert_eq!(numbers_of("화면 가장자리"), [f64::from(EDGE)]);
}

fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(id),
        phase,
        pos,
        force: None,
    }
}

fn screen() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 768.0))
}

/// A press held `first` seconds, then after `rest` seconds a second held `second` seconds and
/// lifted `apart` points from where the first was: whether the second's lift ends a double press.
fn double(first: f64, rest: f64, second: f64, apart: f32) -> bool {
    let mut r = DoublePressReader::default();
    let at = pos2(500.0, 400.0);
    let again = at + vec2(apart, 0.0);
    r.read(&[touch(1, TouchPhase::Start, at)], 0.0, screen());
    r.read(&[touch(1, TouchPhase::End, at)], first, screen());
    r.read(
        &[touch(2, TouchPhase::Start, again)],
        first + rest,
        screen(),
    );
    r.read(
        &[touch(2, TouchPhase::End, again)],
        first + rest + second,
        screen(),
    )
}

#[test]
fn the_readers_change_their_answer_at_the_table_s_values() {
    let at = pos2(500.0, 400.0);
    let far = SWIPE;
    assert!(Swipe::of(at, at + vec2(-far, 0.0), screen()).is_some());
    assert!(Swipe::of(at, at + vec2(-far + 0.5, 0.0), screen()).is_none());
    assert!(Swipe::of(at, at + vec2(far, far / SWIPE_RATIO), screen()).is_some());
    assert!(Swipe::of(at, at + vec2(far, far / SWIPE_RATIO + 0.5), screen()).is_none());
    assert!(Swipe::of(pos2(EDGE + 1.0, 400.0), pos2(200.0, 400.0), screen()).is_some());
    assert!(Swipe::of(pos2(EDGE - 1.0, 400.0), pos2(200.0, 400.0), screen()).is_none());

    let reach = DOUBLE_PRESS_REACH;
    assert!(double(0.05, 0.05, 0.05, reach - 0.5));
    assert!(!double(0.05, 0.05, 0.05, reach + 0.5));
    assert!(double(0.05, DOUBLE_PRESS - 0.1, 0.05, 0.0));
    assert!(!double(0.05, DOUBLE_PRESS, 0.05, 0.0));
    assert!(double(LONG_PRESS - 0.01, 0.05, 0.05, 0.0));
    assert!(
        !double(LONG_PRESS, 0.05, 0.05, 0.0),
        "a press held a long press's time starts no double press"
    );
}
