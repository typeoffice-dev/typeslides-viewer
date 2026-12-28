//! The links under the pointer: where each link area and each highlighted shape answers is what a
//! search through every element of the drawing answers, and one place of the pointer costs time in
//! proportion to the slide's links.

use std::sync::Arc;

use typecore_draw::{NodeKey, Point, Rect};
use typecore_ooxml::read_fragment;
use typeslides_canvas::{DrawnSlide, SlideCache};
use typeslides_model::schema::p;
use typeslides_playback::{At, SlideTimeline};
use typeslides_render::RenderOptions;

use super::{Ground, Links};
use crate::test_decks::{deck, least};

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const NEXT: &str = r#"<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#;
const LAST: &str = r#"<a:hlinkHover r:id="" action="ppaction://hlinkshowjump?jump=lastslide"/>"#;
const RED: &str = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;

/// The place of a box in slide px: its left, top, width and height.
type Place = (i64, i64, i64, i64);

fn xfrm((x, y, w, h): Place) -> String {
    let [x, y, w, h] = [x, y, w, h].map(|px| px * 9525);
    format!(r#"<a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/>"#)
}

/// The shape `id` of the preset `preset` at `place`, with `links` and the paint `fill`.
fn shape(id: usize, preset: &str, place: Place, links: &str, fill: &str) -> String {
    let xfrm = xfrm(place);
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="s{id}">{links}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>{xfrm}</a:xfrm><a:prstGeom prst="{preset}"><a:avLst/></a:prstGeom>{fill}</p:spPr></p:sp>"#
    )
}

/// The group `id` over `place` with `links`, holding `shapes` where they stand on the slide.
fn group(id: usize, place: Place, links: &str, shapes: &str) -> String {
    let (at, inside) = (xfrm(place), xfrm(place).replace("a:off", "a:chOff"));
    let inside = inside.replace("a:ext", "a:chExt");
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{id}" name="g{id}">{links}</p:cNvPr><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm>{at}{inside}</a:xfrm></p:grpSpPr>{shapes}</p:grpSp>"#
    )
}

/// A slide holding `shapes`, drawn as a show draws it, with its timeline.
fn drawn(shapes: &str) -> (DrawnSlide, SlideTimeline) {
    let mut deck = deck(r#"    <Slide layout="l" key="a" />"#);
    let xml = format!(
        r#"<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    );
    Arc::make_mut(&mut deck.slides[0]).slide =
        read_fragment::<p::Slide>(xml.as_bytes()).expect("the slide reads");
    let drawn = SlideCache::default()
        .drawn(&deck, 0, &RenderOptions::default())
        .expect("the slide is drawn");
    let drawn = Arc::try_unwrap(drawn).expect("the cache is gone");
    (drawn, SlideTimeline::read(&deck, 0).expect("a timeline"))
}

/// Shapes with links beside, over and inside each other: the first eleven in a row, whose keys
/// begin alike, then an ellipse over a rectangle, one that paints nothing, a linked group with a
/// gap between its shapes, a group without a link that holds a linked shape, a linked group in a
/// linked group, and a shape without a link.
fn mixed() -> String {
    let row: String = (0..11)
        .map(|i| shape(10 + i, "rect", (i as i64 * 80, 0, 60, 40), NEXT, RED))
        .collect();
    let both = format!("{NEXT}{LAST}");
    let pair = |id, x, links| {
        let left = shape(id, "ellipse", (x, 300, 60, 60), links, RED);
        left + &shape(id + 1, "rect", (x + 120, 300, 60, 60), "", RED)
    };
    let nested = group(60, (500, 300, 180, 60), LAST, &pair(61, 500, NEXT));
    [
        row,
        shape(30, "rect", (0, 100, 200, 120), NEXT, RED),
        shape(31, "ellipse", (100, 120, 200, 120), &both, RED),
        shape(32, "rect", (400, 100, 100, 100), LAST, "<a:noFill/>"),
        group(40, (0, 300, 180, 60), NEXT, &pair(41, 0, "")),
        group(50, (250, 300, 180, 60), "", &pair(51, 250, NEXT)),
        group(59, (500, 300, 400, 60), NEXT, &nested),
        shape(70, "rect", (600, 100, 100, 100), "", RED),
    ]
    .concat()
}

/// The slide's places 7 px apart.
fn places() -> impl Iterator<Item = (f64, f64)> {
    (0..80).flat_map(|y| (0..140).map(move |x| (f64::from(x) * 7.0, f64::from(y) * 7.0)))
}

/// Whether the slide point `at` is on the element `key` or on one drawn in it, looked for among
/// all the elements of `ground`; `None` where there is none of them.
fn searched_on(ground: &Ground<'_>, key: &str, at: (f64, f64)) -> Option<bool> {
    let mut parts = ground
        .elements
        .iter()
        .filter(|e| {
            let rest = e.key.strip_prefix(key);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
        .peekable();
    parts.peek()?;
    Some(parts.any(|e| e.hit(Point::new(at.0, at.1), &ground.rule).is_some()))
}

/// Whether the box `area` holds the slide point `(x, y)`.
fn boxed(area: Option<Rect>, (x, y): (f64, f64)) -> bool {
    area.is_some_and(|r| x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height)
}

/// Checks on `slide` that every place answers as a search through all its elements does.
fn answers_as_searched(slide: DrawnSlide, timeline: &SlideTimeline) {
    let slide = Arc::new(slide);
    let at = At::step(0, 0);
    let ground = Ground::of(&slide, timeline, &at, 1.0);
    let mut links = Links::default();
    assert!(links.on(&slide));
    let (_, areas) = links.areas.as_ref().expect("the slide's links");
    let mut keys: Vec<&str> = slide.boxes.iter().map(|b| b.key.as_str()).collect();
    keys.push("a/none");
    let mut linked = 0;
    for p in places() {
        let searched: Vec<usize> = areas
            .areas
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                // Nothing on the slide has moved, so the place is the drawing's own.
                let key = a.on.map(|on| areas.holders[on].key.as_str());
                key.filter(|_| !a.words)
                    .and_then(|key| searched_on(&ground, key, p))
                    .unwrap_or_else(|| boxed(a.area, p))
            })
            .map(|(i, _)| i)
            .collect();
        let points = areas.points(p, |key, at| ground.places.back(key, at));
        let answering = areas.answering(ground.elements, &ground.rule, p, &points);
        let mut found: Vec<usize> = answering.map(|(i, _)| i).collect();
        found.reverse();
        assert_eq!(found, searched, "{p:?}");
        linked += found.len();

        let first = |key: &str| ground.elements.iter().position(|e| e.key == key);
        let topmost = keys
            .iter()
            .copied()
            .filter(|key| searched_on(&ground, key, p) == Some(true))
            .max_by_key(|key| first(key));
        assert_eq!(
            links.topmost(&ground, keys.iter().copied(), p),
            topmost,
            "{p:?}"
        );
    }
    assert!(linked > 1000, "{linked} answers");
}

#[test]
fn a_place_answers_with_the_links_a_search_through_all_elements_finds() {
    let (slide, timeline) = drawn(&mixed());
    assert!(slide.rendered.elements.len() > 15);
    answers_as_searched(slide, &timeline);
}

#[test]
fn an_element_recorded_twice_or_not_at_all_answers_as_a_search_finds_it() {
    let (mut slide, timeline) = drawn(&mixed());
    let elements = &mut slide.rendered.elements;
    let again: Vec<_> = elements.iter().step_by(3).cloned().collect();
    elements.extend(again);
    // The first of the row has no geometry left and answers over its box.
    let gone = elements[0].key.clone();
    elements.retain(|e| e.key != gone);
    assert!(NodeKey::new(gone).is_ok());
    answers_as_searched(slide, &timeline);
}

/// The times of one place of the pointer, off every shape, on slides of 1, 4 and 16 times as many
/// linked shapes: the last takes 16 times the first where each link costs the same, and 256 times
/// where each looks at every shape.
#[test]
fn a_place_of_the_pointer_costs_in_proportion_to_the_links() {
    let times = [150_usize, 600, 2400].map(|count| {
        let shapes: String = (0..count)
            .map(|i| shape(i + 2, "rect", (10, 10, 20, 20), NEXT, RED))
            .collect();
        let (slide, timeline) = drawn(&shapes);
        let slide = Arc::new(slide);
        let at = At::step(0, 0);
        let mut links = Links::default();
        assert!(links.on(&slide));
        let ground = Ground::of(&slide, &timeline, &at, 1.0);
        let keys: Vec<&str> = slide.boxes.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(keys.len(), count);
        let place = (800.0, 400.0);
        [
            least(7, || {
                assert!(links.at(&ground, place, false).press.is_none())
            }),
            least(7, || {
                assert_eq!(links.topmost(&ground, keys.iter().copied(), place), None);
            }),
        ]
    });
    for (i, what) in ["the links", "the highlighted links"].iter().enumerate() {
        let grown = times[2][i].as_secs_f64() / times[0][i].as_secs_f64();
        assert!(grown < 64.0, "{what}: {grown:.0} times, {times:?}");
    }
}
