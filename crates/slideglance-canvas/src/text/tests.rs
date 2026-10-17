use slideglance_draw::Rect;
use slideglance_render::boxes::text::SlideCharBox;
use slideglance_text::drawn::char_boxes::CharBox;

use super::*;

/// A character of the shape `s` at `(x, y)`, 10 px wide and 20 tall.
fn ch(paragraph: usize, offset: usize, line: usize, x: f64, y: f64) -> SlideCharBox {
    let rect = Rect::new(x, y, 10.0, 20.0);
    SlideCharBox {
        key: "s".into(),
        cell: None,
        char: CharBox {
            paragraph,
            run: 0,
            line,
            offset,
            text: 'a',
            rect,
            size: 16.0,
        },
        rect,
    }
}

fn shape() -> Body {
    Body {
        key: "s".into(),
        cell: None,
    }
}

/// "abc d" wrapped after the space (which draws no box) and a second paragraph "ef".
fn two_lines() -> Vec<SlideCharBox> {
    vec![
        ch(0, 0, 0, 0.0, 0.0),
        ch(0, 1, 0, 10.0, 0.0),
        ch(0, 2, 0, 20.0, 0.0),
        ch(0, 4, 1, 0.0, 20.0),
        ch(1, 0, 2, 0.0, 40.0),
        ch(1, 1, 2, 10.0, 40.0),
    ]
}

#[test]
fn the_caret_stands_at_the_leading_edge_and_after_the_last_box_at_its_trailing_edge() {
    let chars = two_lines();
    let t = BodyText::of(&chars, &shape()).unwrap();
    assert!(!t.is_vertical());
    assert_eq!(
        t.caret(TextPos::new(0, 1)),
        Some(Rect::new(10.0, 0.0, 0.0, 20.0))
    );
    // After "c": the space has no box, so the trailing edge of "c".
    assert_eq!(
        t.caret(TextPos::new(0, 3)),
        Some(Rect::new(30.0, 0.0, 0.0, 20.0))
    );
    assert_eq!(
        t.caret(TextPos::new(0, 4)),
        Some(Rect::new(0.0, 20.0, 0.0, 20.0))
    );
    assert_eq!(
        t.caret(TextPos::new(1, 2)),
        Some(Rect::new(20.0, 40.0, 0.0, 20.0))
    );
    assert_eq!(t.caret(TextPos::new(0, 9)), None);
}

#[test]
fn stepping_walks_every_place_once_in_reading_order() {
    let chars = two_lines();
    let t = BodyText::of(&chars, &shape()).unwrap();
    let mut seen = vec![t.start()];
    let mut at = t.start();
    loop {
        let next = t.step(at, true);
        if next == at {
            break;
        }
        seen.push(next);
        at = next;
    }
    let want = [
        (0, 0),
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (0, 5),
        (1, 0),
        (1, 1),
        (1, 2),
    ];
    assert_eq!(
        seen,
        want.iter()
            .map(|&(p, o)| TextPos::new(p, o))
            .collect::<Vec<_>>()
    );
    let mut back = vec![at];
    loop {
        let prev = t.step(at, false);
        if prev == at {
            break;
        }
        back.push(prev);
        at = prev;
    }
    back.reverse();
    assert_eq!(back, seen);
}

#[test]
fn a_point_picks_the_nearest_edge_on_the_line_it_falls_on() {
    let chars = two_lines();
    let t = BodyText::of(&chars, &shape()).unwrap();
    assert_eq!(t.at(4.0, 5.0), TextPos::new(0, 0));
    assert_eq!(t.at(6.0, 5.0), TextPos::new(0, 1));
    assert_eq!(t.at(29.0, 19.0), TextPos::new(0, 3));
    assert_eq!(t.at(100.0, 25.0), TextPos::new(0, 5));
    // Below every line: the last line.
    assert_eq!(t.at(11.0, 500.0), TextPos::new(1, 1));
    // Above every line: the first.
    assert_eq!(t.at(-50.0, -50.0), TextPos::new(0, 0));
}

#[test]
fn up_and_down_keep_the_caret_near_its_place_along_the_line() {
    let chars = two_lines();
    let t = BodyText::of(&chars, &shape()).unwrap();
    assert_eq!(t.line_step(TextPos::new(0, 1), true), TextPos::new(0, 5));
    assert_eq!(t.line_step(TextPos::new(0, 5), true), TextPos::new(1, 1));
    assert_eq!(t.line_step(TextPos::new(1, 1), true), TextPos::new(1, 1));
    assert_eq!(t.line_step(TextPos::new(1, 2), false), TextPos::new(0, 5));
    assert_eq!(t.line_step(TextPos::new(0, 2), false), TextPos::new(0, 2));
    assert_eq!(t.line_start(TextPos::new(0, 2)), TextPos::new(0, 0));
    assert_eq!(t.line_end(TextPos::new(0, 2)), TextPos::new(0, 3));
}

#[test]
fn a_range_is_covered_a_line_at_a_time() {
    let chars = two_lines();
    let t = BodyText::of(&chars, &shape()).unwrap();
    let range = TextRange::between(TextPos::new(1, 1), TextPos::new(0, 1));
    assert_eq!(
        t.range_rects(range),
        vec![
            Rect::new(10.0, 0.0, 20.0, 20.0),
            Rect::new(0.0, 20.0, 10.0, 20.0),
            Rect::new(0.0, 40.0, 10.0, 20.0),
        ]
    );
    assert_eq!(t.drawn_indices(range), (1, 5));
    assert!(t.range_rects(TextRange::at(TextPos::new(0, 1))).is_empty());
}

#[test]
fn a_vertical_body_steps_down_its_columns() {
    // Two columns, right to left, each character below the one before it.
    let mut chars = Vec::new();
    for i in 0..3 {
        chars.push(ch(0, i, 0, 100.0, 20.0 * i as f64));
    }
    for i in 3..5 {
        chars.push(ch(0, i, 1, 80.0, 20.0 * (i - 3) as f64));
    }
    let t = BodyText::of(&chars, &shape()).unwrap();
    assert!(t.is_vertical());
    assert_eq!(
        t.caret(TextPos::new(0, 1)),
        Some(Rect::new(100.0, 20.0, 10.0, 0.0))
    );
    assert_eq!(t.at(105.0, 21.0), TextPos::new(0, 1));
    assert_eq!(t.at(85.0, 39.0), TextPos::new(0, 5));
    assert_eq!(t.line_step(TextPos::new(0, 1), true), TextPos::new(0, 4));
}

#[test]
fn a_body_that_draws_nothing_has_no_places() {
    let chars = two_lines();
    let other = Body {
        key: "other".into(),
        cell: None,
    };
    assert!(BodyText::of(&chars, &other).is_none());
}

#[test]
fn a_body_turned_to_run_up_stands_its_caret_at_the_bottom_of_each_box() {
    // vert270: one column, each character above the one before it.
    let chars: Vec<SlideCharBox> = (0..3)
        .map(|i| ch(0, i, 0, 50.0, 100.0 - 20.0 * i as f64))
        .collect();
    let t = BodyText::of(&chars, &shape()).unwrap();
    assert!(t.is_vertical() && t.is_backward());
    // Before the first character: the bottom of its box.
    assert_eq!(
        t.caret(TextPos::new(0, 0)),
        Some(Rect::new(50.0, 120.0, 10.0, 0.0))
    );
    // After the last: the top of its box.
    assert_eq!(
        t.caret(TextPos::new(0, 3)),
        Some(Rect::new(50.0, 60.0, 10.0, 0.0))
    );
    assert_eq!(t.at(55.0, 118.0), TextPos::new(0, 0));
    assert_eq!(t.at(55.0, 62.0), TextPos::new(0, 3));
}

#[test]
fn a_line_read_right_to_left_stands_its_caret_at_the_right_of_each_box() {
    let chars: Vec<SlideCharBox> = (0..3)
        .map(|i| ch(0, i, 0, 100.0 - 10.0 * i as f64, 0.0))
        .collect();
    let t = BodyText::of(&chars, &shape()).unwrap();
    assert!(!t.is_vertical() && t.is_backward());
    assert_eq!(
        t.caret(TextPos::new(0, 0)),
        Some(Rect::new(110.0, 0.0, 0.0, 20.0))
    );
    assert_eq!(
        t.caret(TextPos::new(0, 3)),
        Some(Rect::new(80.0, 0.0, 0.0, 20.0))
    );
}
