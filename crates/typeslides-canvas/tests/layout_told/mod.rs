//! What a slide's layouts answer about a layout that was written or filled: the one whose `Box`
//! starts at a place of the source, and the items one with no room left makes smaller than they
//! are written.

use typecore_layout::{Axis, Shrunk};

use super::*;

const FULL: usize = 4;
const FULL_FILE: &str = "slides/full.tsx";

/// The line and the column each `Box` of the slide starts at, from 1.
fn boxes(text: &str) -> Vec<(u32, u32)> {
    let lines = text.lines().zip(1..);
    lines
        .filter_map(|(line, number)| {
            let column = line.find("<Box ")?;
            Some((number, u32::try_from(column).unwrap() + 1))
        })
        .collect()
}

#[test]
fn a_layout_is_found_by_where_its_box_starts() {
    let s = session();
    let text = String::from_utf8(s.files().read(FULL_FILE).unwrap().to_vec()).unwrap();
    let layout = slide_layout(s.built().unwrap(), FULL).unwrap();
    let starts = boxes(&text);
    assert_eq!(starts.len(), 3);
    for (i, start) in starts.iter().enumerate() {
        let found = layout.layout_written_at(FULL_FILE, *start);
        assert_eq!(found, layout.at_path(&[i]), "the layout {i}");
        assert!(found.is_some());
    }
    let (line, column) = starts[0];
    for (file, at) in [
        (FULL_FILE, (line, column + 1)),
        (FULL_FILE, (line + 1, column + 2)),
        (SLIDE, (line, column)),
    ] {
        assert_eq!(layout.layout_written_at(file, at), None, "{file} {at:?}");
    }
    // The slide's own layout places nothing here, so it is not one of them.
    assert_eq!(layout.layouts().len(), 3);
}

#[test]
fn a_layout_with_no_room_lists_the_items_smaller_than_they_are_written() {
    let s = session();
    let built = s.built().unwrap();
    let layout = slide_layout(built, FULL).unwrap();
    let shrunk = |path: &[usize]| {
        let key = layout.at_path(path).unwrap();
        let container = layout.plan(key).unwrap();
        let of = |s: Shrunk<PlanKey>| (s.key.key.unwrap(), s.axis, s.laid);
        let listed = layout.shrunk_in(container).into_iter().map(of);
        listed.collect::<Vec<_>>()
    };
    let cm = |v: i64| v * 360_000;
    // 5 cm that stay, two gaps and the third shape's 1 cm leave 4 cm; what is placed free in
    // the row is no item of it.
    assert_eq!(shrunk(&[0]), [("r1".to_string(), Axis::Row, cm(4))]);
    // Down the column alone: across it, a shape wider than the column stays so.
    assert_eq!(
        shrunk(&[1]),
        ["c1", "c2"].map(|key| (key.to_string(), Axis::Column, cm(3)))
    );
    assert!(shrunk(&[2]).is_empty(), "each has its share");
    let boxes = slide_layout(built, 0).unwrap();
    for row in ["row", "grid", "column"] {
        let keyed = boxes
            .layouts()
            .find(|(_, l)| l.plan.key.as_deref() == Some(row));
        let (_, keyed) = keyed.unwrap();
        assert!(boxes.shrunk_in(&keyed.plan).is_empty(), "{row}");
    }
}
