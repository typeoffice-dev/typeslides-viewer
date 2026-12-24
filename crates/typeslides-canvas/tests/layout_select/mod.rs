//! A layout selected on the canvas: by a press in it where no element is, by its name tag and
//! by Escape from what it holds; the frames, tags and gaps drawn around it; and that it stays
//! selected alone and still.

use egui_kittest::kittest::Queryable as _;
use typecore_canvas::{LayoutLabels, LayoutMark, LayoutStanding};
use typecore_layout::Axis;
use typecore_registry::box_edit::box_key;

use super::*;

/// The key the layout written with the JSX key `key` is selected by.
pub(super) fn layout_key(s: &State, key: &str) -> NodeKey {
    let plan = plan(s, key);
    let layout = s.layout.element(&plan).cloned().unwrap();
    assert_eq!(layout.as_str(), box_key(&s.layout.page, &plan.path));
    layout
}

fn labels() -> LayoutLabels {
    LayoutLabels {
        row: "Row".into(),
        column: "Column".into(),
        grid: "Grid".into(),
        source: "Source".into(),
        group: "group".into(),
        gap: "gap".into(),
        by_cell: "by cell".into(),
        in_order: "in order".into(),
        shrunk: "smaller".into(),
        overflow: "past".into(),
        symbol: "cm".into(),
        per_px: 1.0 / CM,
    }
}

/// The canvas of the slide at `index`, its layouts named.
pub(super) fn named(index: usize) -> Harness<'static, State> {
    let mut h = harness_on(index, index);
    h.state_mut().canvas.layout_labels = Some(labels());
    h.run();
    h
}

fn hover(h: &mut Harness<'static, State>, (x, y): (f64, f64)) {
    let p = at(h, x, y);
    h.hover_at(p);
    h.run();
}

fn click_with(h: &mut Harness<'static, State>, (x, y): (f64, f64), modifiers: Modifiers) {
    let p = at(h, x, y);
    h.hover_at(p);
    h.run();
    for pressed in [true, false] {
        h.event_modifiers(
            Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            },
            modifiers,
        );
        h.run();
    }
}

fn selected(h: &Harness<'static, State>) -> Vec<NodeKey> {
    h.state().canvas.edit.selected.clone()
}

/// The mark drawn around the layout written with the JSX key `key`.
fn mark(h: &Harness<'static, State>, key: &str) -> Option<LayoutMark> {
    let layout = layout_key(h.state(), key);
    let marks = &h.state().overlay.layouts;
    marks.iter().find(|m| m.key == layout).cloned()
}

/// The marks drawn, each as the JSX keys tell them apart: how it stands and its tag's words.
pub(super) fn standing(
    h: &Harness<'static, State>,
    key: &str,
) -> Option<(LayoutStanding, Option<String>)> {
    mark(h, key).map(|m| (m.standing, m.tag.map(|t| t.text)))
}

fn tag(text: &str) -> Option<String> {
    Some(text.to_string())
}

#[test]
fn a_press_where_no_element_is_selects_the_innermost_layout_there() {
    let mut h = harness();
    // Between a and b, under a, and over no layout.
    for at in [(5.5, 2.5), (3.0, 4.5)] {
        click(&mut h, at);
        let row = layout_key(h.state(), "row");
        assert_eq!(selected(&h), [row], "{at:?}");
        click(&mut h, (10.0, 16.0));
        assert!(selected(&h).is_empty(), "outside every layout");
    }
    // Between left and right of the row inside the column, then between that row and top.
    click(&mut h, (25.25, 5.0));
    assert_eq!(
        last(&h),
        Intent::Select(vec![layout_key(h.state(), "inner")])
    );
    click(&mut h, (28.0, 3.25));
    assert_eq!(
        last(&h),
        Intent::Select(vec![layout_key(h.state(), "column")])
    );
    // A press on an element inside is the element's.
    click(&mut h, (22.5, 5.0));
    assert_eq!(selected(&h), [element(h.state(), "left")]);
}

#[test]
fn escape_goes_out_one_layout_at_a_time_and_then_selects_nothing() {
    let mut h = harness();
    click(&mut h, (22.5, 5.0));
    let [inner, column] = ["inner", "column"].map(|k| layout_key(h.state(), k));
    for want in [vec![inner], vec![column], Vec::new()] {
        key(&mut h, Key::Escape);
        assert_eq!(last(&h), Intent::Select(want.clone()));
        assert_eq!(selected(&h), want);
    }
    let asked = h.state().intents.len();
    key(&mut h, Key::Escape);
    assert_eq!(h.state().intents.len(), asked, "nothing is selected");
    // Two items of different layouts are both held by the column alone, and a shape placed
    // free by none.
    let keys = ["top", "left"].map(|k| element(h.state(), k));
    h.state_mut().canvas.edit.selected = keys.to_vec();
    key(&mut h, Key::Escape);
    assert_eq!(selected(&h), [layout_key(h.state(), "column")]);
    let keys = ["left", "free"].map(|k| element(h.state(), k));
    h.state_mut().canvas.edit.selected = keys.to_vec();
    key(&mut h, Key::Escape);
    assert!(selected(&h).is_empty());
}

#[test]
fn a_layout_is_selected_alone_and_gives_way_to_an_element_added() {
    let mut h = harness();
    click(&mut h, (5.5, 2.5));
    assert_eq!(selected(&h), [layout_key(h.state(), "row")]);
    click_with(&mut h, (3.0, 2.5), Modifiers::SHIFT);
    assert_eq!(selected(&h), [element(h.state(), "a")]);
    // An added press in a gap adds no layout to the elements.
    click_with(&mut h, (5.5, 2.5), Modifiers::SHIFT);
    assert_eq!(selected(&h), [element(h.state(), "a")]);
}

/// Neither an arrow nor a drag moves a layout placed free, and it takes no handles of an
/// element.
#[test]
fn a_selected_layout_placed_free_stays_where_it_is() {
    let mut h = harness();
    click(&mut h, (5.5, 2.5));
    let row = layout_key(h.state(), "row");
    let asked = h.state().intents.len();
    key(&mut h, Key::ArrowRight);
    key(&mut h, Key::ArrowDown);
    assert_eq!(h.state().intents.len(), asked);
    assert_eq!(selected(&h), [row]);
    assert!(h.state().overlay.handles.is_empty());
    // The press in the gap starts the rectangle a press on the slide starts.
    drag(&mut h, (5.5, 2.5), (7.0, 12.0), Modifiers::NONE);
    assert!(
        !matches!(last(&h), Intent::Move { .. } | Intent::Place { .. }),
        "{:?}",
        last(&h)
    );
}

#[test]
fn the_layout_selected_is_drawn_with_its_name_and_the_size_of_each_gap() {
    let mut h = named(0);
    click(&mut h, (5.5, 2.5));
    assert_eq!(
        standing(&h, "row"),
        Some((LayoutStanding::Selected, tag("Row · gap 1 cm")))
    );
    let row = mark(&h, "row").unwrap();
    let t = h.state().transform.unwrap();
    let cm = |x: f64, y: f64, w: f64, h: f64| {
        t.rect_to_screen(typecore_draw::Rect::new(x * CM, y * CM, w * CM, h * CM))
    };
    let close = |a: egui::Rect, b: egui::Rect| {
        assert!(
            (a.min - b.min).length() < 0.5 && (a.max - b.max).length() < 0.5,
            "{a:?} {b:?}"
        );
    };
    close(row.frame, cm(1.0, 1.0, 16.0, 4.0));
    let [first, second] = row.gaps.as_slice() else {
        panic!("{:?}", row.gaps);
    };
    close(first.band, cm(5.0, 1.0, 1.0, 4.0));
    close(second.band, cm(10.0, 1.0, 1.0, 4.0));
    for gap in [first, second] {
        assert_eq!(
            (gap.axis, gap.overlaps, gap.text.as_str()),
            (Axis::Row, false, "1")
        );
    }
    // A grid says how it fills its cells; with no gap it draws none.
    click(&mut h, (13.5, 11.5));
    assert_eq!(
        standing(&h, "grid"),
        Some((LayoutStanding::Selected, tag("Grid · by cell")))
    );
    assert_eq!(mark(&h, "grid").unwrap().gaps, []);
    assert_eq!(standing(&h, "row"), None);
}

/// The layout around the element selected is named, and those outside it are framed alone; the
/// pointer over an element names every layout around it.
#[test]
fn the_layouts_around_what_is_selected_and_under_the_pointer_are_framed() {
    let mut h = named(0);
    hover(&mut h, (22.5, 5.0));
    assert_eq!(
        standing(&h, "inner"),
        Some((LayoutStanding::Inner, tag("Row")))
    );
    assert_eq!(
        standing(&h, "column"),
        Some((LayoutStanding::Outer, tag("Column")))
    );
    click(&mut h, (22.5, 5.0));
    hover(&mut h, (10.0, 16.0));
    assert_eq!(
        standing(&h, "inner"),
        Some((LayoutStanding::Inner, tag("Row")))
    );
    assert_eq!(standing(&h, "column"), Some((LayoutStanding::Outer, None)));
    // Nothing is framed for a shape no layout holds.
    click(&mut h, (22.0, 13.5));
    assert!(h.state().overlay.layouts.is_empty());
    // The frames without the words an owner names.
    let mut bare = harness();
    hover(&mut bare, (3.0, 2.5));
    assert_eq!(standing(&bare, "row"), Some((LayoutStanding::Inner, None)));
}

/// With every layout shown each has its frame and its tag with the gap, no tag on another; the one selected and
/// the one that holds the pointer are marked as they are without it.
#[test]
fn every_layout_of_the_slide_is_framed_and_named_where_all_are_shown() {
    let mut h = named(0);
    hover(&mut h, (10.0, 16.0));
    assert!(h.state().overlay.layouts.is_empty());
    h.state_mut().canvas.every_layout = true;
    h.run();
    let all = h.state().layout.layouts().len();
    let marks = h.state().overlay.layouts.clone();
    assert_eq!(marks.len(), all);
    let outer = |m: &LayoutMark| m.standing == LayoutStanding::Outer && m.gaps.is_empty();
    assert!(marks.iter().all(outer), "{marks:?}");
    let tags = Vec::from_iter(marks.iter().map(|m| m.tag.clone().unwrap().rect));
    for (i, tag) in tags.iter().enumerate() {
        assert!(!tags[..i].iter().any(|other| other.intersects(*tag)));
    }
    let row = mark(&h, "row").unwrap().tag.unwrap();
    let press = row.rect.center();
    h.hover_at(press);
    h.run();
    h.drag_at(press);
    h.run();
    h.drop_at(press);
    h.run();
    assert_eq!(last(&h), Intent::Select(vec![layout_key(h.state(), "row")]));
    click(&mut h, (22.5, 5.0));
    hover(&mut h, (10.0, 16.0));
    for (key, how, form) in [
        ("inner", LayoutStanding::Inner, "Row · gap "),
        ("column", LayoutStanding::Outer, "Column · gap "),
    ] {
        let (standing, words) = standing(&h, key).unwrap();
        assert_eq!(standing, how, "{key}");
        assert!(words.unwrap().starts_with(form), "{key}");
    }
    assert_eq!(h.state().overlay.layouts.len(), all);
}

/// The tag stands outside the layout's frame: the pointer on its way there keeps the layout
/// framed, and a press on it selects the layout.
#[test]
fn a_press_on_the_name_tag_selects_the_layout() {
    let mut h = named(0);
    hover(&mut h, (22.5, 5.0));
    let tag = mark(&h, "inner").and_then(|m| m.tag).unwrap();
    let p = tag.rect.center();
    h.hover_at(p);
    h.run();
    assert_eq!(mark(&h, "inner").and_then(|m| m.tag), Some(tag));
    h.drag_at(p);
    h.run();
    h.drop_at(p);
    h.run();
    assert_eq!(
        last(&h),
        Intent::Select(vec![layout_key(h.state(), "inner")])
    );
    // The tag is a button to assistive technology, whose press selects the layout too.
    hover(&mut h, (3.0, 2.5));
    h.get_by_label("Row").click_accesskit();
    h.run();
    assert_eq!(last(&h), Intent::Select(vec![layout_key(h.state(), "row")]));
}

/// The menu press selects the layout it lands in as the main press does.
#[test]
fn a_menu_press_where_no_element_is_selects_the_layout() {
    let mut h = harness();
    let p = at(&h, 5.5, 2.5);
    h.hover_at(p);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: p,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    assert_eq!(last(&h), Intent::Select(vec![layout_key(h.state(), "row")]));
}

/// A row stretched over the slide is framed where a person sees it, around its items, and a
/// press outside them is on the slide.
#[test]
fn a_layout_spanning_the_slide_is_framed_around_its_items() {
    let mut h = named(2);
    click(&mut h, (4.5, 1.5));
    let wide = layout_key(h.state(), "wide");
    assert_eq!(selected(&h), [wide]);
    let t = h.state().transform.unwrap();
    let frame = mark(&h, "wide").unwrap().frame;
    let items = t.rect_to_screen(typecore_draw::Rect::new(0.0, 0.0, 9.0 * CM, 3.0 * CM));
    assert!(
        (frame.max.y - items.max.y).abs() < 0.5,
        "{frame:?} {items:?}"
    );
    click(&mut h, (4.5, 10.0));
    assert_ne!(selected(&h), [layout_key(h.state(), "wide")]);
}

/// What stands at a place of the slide's layout tree is found by its path, a layout and an
/// element alike.
#[test]
fn a_place_in_the_layout_tree_names_what_stands_there() {
    let h = harness();
    let s = h.state();
    for key in ["row", "inner", "a", "left"] {
        let plan = plan(s, key);
        assert_eq!(
            s.layout.at_path(&plan.path),
            s.layout.element(&plan),
            "{key}"
        );
        assert!(s.layout.at_path(&plan.path).is_some(), "{key}");
    }
    assert_eq!(s.layout.at_path(&[99]), None);
}
