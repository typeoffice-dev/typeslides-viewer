//! What a command would do to the slide, drawn over it from plain values: the frame and the name
//! tag of a layout it makes, a box where each element it moves would stand, and its words; in
//! place of the frame and the handles of what is selected, without another drawing of the slide.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use typecore_canvas::{LayoutStanding, PreviewedLayout};
use typecore_draw::Rect as PageRect;
use typecore_render::boxes::edit::ElementFrame;

use super::layout_select::{layout_key, named, standing};
use super::*;

/// A frame of the slide given in cm.
fn frame([x, y, width, height]: [f64; 4]) -> ElementFrame {
    ElementFrame {
        x: x * CM,
        y: y * CM,
        width: width * CM,
        height: height * CM,
        rotation: 0.0,
        flip_h: false,
        flip_v: false,
    }
}

fn show(h: &mut Harness<'static, State>, preview: Option<LayoutPreview>) {
    h.state_mut().preview = preview;
    h.run();
}

/// Whether assistive technology is told `words` on the canvas.
fn told(h: &Harness<'static, State>, words: &str) -> bool {
    h.query_all_by_role(Role::Label)
        .any(|n| n.accesskit_node().value().as_deref() == Some(words))
}

#[test]
fn a_layout_to_be_made_stands_in_place_of_the_selection() {
    let mut h = named(0);
    click(&mut h, (22.0, 13.5));
    assert_eq!(h.state().overlay.outlines.len(), 1);
    assert!(!h.state().overlay.handles.is_empty());
    let free = element(h.state(), "free");
    let drawn = h.state().canvas.cache().work();
    let made = PageRect::new(20.0 * CM, 11.0 * CM, 9.0 * CM, 3.0 * CM);
    let preview = LayoutPreview {
        layout: PreviewedLayout::Made {
            frame: made,
            tag: "Row · gap 1 cm".into(),
        },
        moved: vec![(free, frame([20.0, 11.0, 4.0, 3.0]))],
        words: vec!["What changes".into(), "How far".into()],
    };
    show(&mut h, Some(preview));
    let s = h.state();
    let t = s.transform.unwrap();
    assert!(s.overlay.outlines.is_empty() && s.overlay.handles.is_empty());
    let marks = s.overlay.preview.clone().expect("the preview is drawn");
    let (at, tag) = marks.made.expect("the layout's frame");
    assert_eq!(
        (at, tag.text.as_str()),
        (t.rect_to_screen(made), "Row · gap 1 cm")
    );
    let corner = |y: f64| t.to_screen(20.0 * CM, y * CM);
    assert_eq!(marks.from.len(), 1);
    assert!(
        (marks.from[0][0] - corner(12.0)).length() < 0.01,
        "where it stands"
    );
    assert_eq!(marks.to.len(), 1);
    assert!(
        (marks.to[0][0] - corner(11.0)).length() < 0.01,
        "where it would"
    );
    let (words, lines) = marks.words.expect("the words");
    assert_eq!(lines, ["What changes", "How far"]);
    assert!(words.top() > at.bottom(), "under the layout");
    assert!(told(&h, "What changes\nHow far"));
    assert_eq!(
        s.canvas.cache().work(),
        drawn,
        "the slide is not drawn again"
    );
    show(&mut h, None);
    assert!(h.state().overlay.preview.is_none());
    assert_eq!(
        h.state().overlay.outlines.len(),
        1,
        "the selection is framed again"
    );
    assert!(!told(&h, "What changes\nHow far"));
}

/// A layout whose items stay where they are goes itself: its frame loses its name. One whose
/// items move keeps it until they do.
#[test]
fn a_layout_to_be_taken_apart_fades_where_its_items_stay() {
    let mut h = named(0);
    click(&mut h, (5.5, 2.5));
    let row = layout_key(h.state(), "row");
    let own = Some("Row · gap 1 cm".to_string());
    assert_eq!(
        standing(&h, "row"),
        Some((LayoutStanding::Selected, own.clone()))
    );
    let preview = |moved| {
        Some(LayoutPreview {
            layout: PreviewedLayout::TakenApart(row.clone()),
            moved,
            words: vec!["Nothing moves".into()],
        })
    };
    show(&mut h, preview(Vec::new()));
    assert_eq!(standing(&h, "row"), Some((LayoutStanding::Outer, None)));
    assert!(told(&h, "Nothing moves"));
    let a = element(h.state(), "a");
    show(&mut h, preview(vec![(a, frame([1.0, 8.0, 4.0, 3.0]))]));
    assert_eq!(standing(&h, "row"), Some((LayoutStanding::Selected, own)));
}

#[test]
fn nothing_is_shown_ahead_while_an_element_is_dragged() {
    let mut h = named(0);
    let preview = LayoutPreview {
        layout: PreviewedLayout::TakenApart(layout_key(h.state(), "row")),
        moved: Vec::new(),
        words: vec!["What changes".into()],
    };
    show(&mut h, Some(preview));
    assert!(h.state().overlay.preview.is_some());
    let overlay = drag(&mut h, (22.0, 13.5), (24.0, 13.5), Modifiers::NONE);
    assert!(overlay.preview.is_none());
    assert_eq!(overlay.outlines.len(), 1, "the element dragged is framed");
}

/// A layout the command keeps is framed as it would be, in place of its frame and of the marks
/// of what it has no room for.
#[test]
fn a_layout_to_be_changed_is_framed_as_it_would_be() {
    let mut h = named(5);
    click(&mut h, (2.0, 2.0));
    let long = layout_key(h.state(), "long");
    let marked = h.state().overlay.layouts.clone();
    assert!(marked.iter().any(|m| m.key == long && !m.room.is_empty()));
    let wider = PageRect::new(CM, CM, 16.0 * CM, 3.0 * CM);
    show(
        &mut h,
        Some(LayoutPreview {
            layout: PreviewedLayout::Kept {
                key: long.clone(),
                frame: wider,
                tag: "Row".into(),
            },
            moved: Vec::new(),
            words: Vec::new(),
        }),
    );
    let overlay = h.state().overlay.clone();
    let marks = overlay.preview.expect("the preview is drawn");
    let (at, tag) = marks.made.expect("the layout's frame");
    let t = h.state().transform.unwrap();
    assert_eq!((at, tag.text.as_str()), (t.rect_to_screen(wider), "Row"));
    assert_eq!(marks.words, None);
    assert!(overlay.layouts.iter().all(|m| m.key != long));
    show(&mut h, None);
    assert_eq!(h.state().overlay.layouts, marked);
}
