//! The composing pieces a product's drawing does not decide: the edits gathered from edit mode's
//! state, the device box a reach covers, a box rastered apart and its rows rastered again, and
//! the composed page kept while its edits stand. Drawn over a test page of plain boxes, whose
//! drawer composes an element as a box of its own.

use std::cell::Cell;
use std::sync::Arc;

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Alpha, DisplayList, Fill, FillRule, Group, ImageData, Item, NodeKey, Paint, Path, PathItem,
    Rect as SlideRect,
};
use slideglance_font::{DrawingFonts, FontFace};
use slideglance_raster::{ImageCache, render_cached};
use typecore_registry::part::PartKind;
use typecore_render::boxes::ElementBox;
use typecore_render::boxes::edit::ElementGeometry;
use typecore_render::boxes::text::SlideText;
use typecore_render::element_style::Composing;
use typecore_render::renderer::Rendered;
use typecore_render::text::Faces;
use typecore_text::editing::{Placed, TextPos};

use super::band::{Change, changed};
use super::{ComposedSlide, device_box, device_rows, intersect, raster_box, raster_rows, wanted};
use crate::edit::{Composition, EditState, Retouched, Words};
use crate::error::CanvasError;
use crate::hit::Answers;
use crate::page::{DrawnFor, PageDrawer, PageDrawing};

/// A box filled with `rgb`.
fn filled(r: SlideRect, rgb: Rgb) -> Item {
    Item::Path(PathItem::filled(
        Path::rect(r).unwrap(),
        Fill {
            paint: Paint::Solid(ResolvedColor::opaque(rgb)),
            rule: FillRule::NonZero,
        },
    ))
}

/// The group keyed `key` holding `items`.
fn keyed(key: &str, items: Vec<Item>) -> Item {
    let mut g = Group::new(items);
    g.key = Some(NodeKey::new(key).unwrap());
    Item::Group(g)
}

/// A page of 200 by 100 px: a grey ground and the element `box` drawn blue at `at`.
fn list(at: SlideRect) -> DisplayList {
    let mut list = DisplayList::new(200.0, 100.0).unwrap();
    list.items.push(filled(
        SlideRect::new(0.0, 0.0, 200.0, 100.0),
        Rgb::new(200, 200, 200),
    ));
    list.items
        .push(keyed("box", vec![filled(at, Rgb::new(0, 0, 255))]));
    list
}

/// A drawing of the test page, with the elements composed into it.
#[derive(Clone)]
struct TestPage {
    list: DisplayList,
    fonts: DrawingFonts,
    put: Vec<String>,
}

impl Answers for TestPage {
    fn boxes(&self) -> &[ElementBox] {
        &[]
    }
    fn elements(&self) -> &[ElementGeometry] {
        &[]
    }
    fn body(&self, _: &NodeKey, _: Option<(usize, usize)>) -> Option<Placed<'_>> {
        None
    }
    fn on_glyph(&self, _: &NodeKey, _: Option<(usize, usize)>, _: f64, _: f64) -> bool {
        false
    }
    fn holds_text(&self, _: &NodeKey) -> bool {
        false
    }
    fn text(&self) -> SlideText<'_> {
        SlideText::new(&self.list, &[])
    }
}

impl PageDrawing for TestPage {
    const KIND: PartKind = PartKind("test");
    fn key(&self) -> &str {
        "page"
    }
    fn index(&self) -> usize {
        0
    }
    fn drawn_for(&self) -> DrawnFor {
        DrawnFor::default()
    }
    fn size(&self) -> (f64, f64) {
        (200.0, 100.0)
    }
    fn list(&self) -> &DisplayList {
        &self.list
    }
    fn faces(&self) -> &[Arc<FontFace>] {
        &[]
    }
    fn fonts(&self) -> &DrawingFonts {
        &self.fonts
    }
    fn with_elements(&self, redrawn: &[(String, Rendered)]) -> Result<Self, CanvasError> {
        let mut page = self.clone();
        for (key, drawn) in redrawn {
            // The element's group is replaced by its own drawing's items.
            page.list.items.retain(|i| !matches!(i, Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == key)));
            page.list.items.extend(drawn.list.items.iter().cloned());
            page.put.push(key.clone());
        }
        Ok(page)
    }
    fn with_image(&self, _: &str, image: &ImageData) -> Result<Self, CanvasError> {
        // Other pixels are another image of the drawing's table, as a product's drawing holds
        // them.
        let mut page = self.clone();
        page.list
            .add_image(image.clone())
            .ok_or(CanvasError::ImageTable)?;
        Ok(page)
    }
}

/// Draws the test page; composing moves its element 40 px right and counts the drawings.
struct TestDrawer {
    composed: Cell<usize>,
}

impl PageDrawer for TestDrawer {
    type Drawing = TestPage;
    fn page_key(&self, page: usize) -> Option<&str> {
        (page == 0).then_some("page")
    }
    fn draw(&self, _: usize, _: DrawnFor) -> Result<TestPage, CanvasError> {
        Ok(TestPage {
            list: list(SlideRect::new(20.0, 20.0, 40.0, 30.0)),
            fonts: DrawingFonts::default(),
            put: Vec::new(),
        })
    }
    fn compose(
        &self,
        _: usize,
        composing: &Composing<'_>,
        _: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError> {
        self.composed.set(self.composed.get() + 1);
        let mut drawn = DisplayList::new(200.0, 100.0).unwrap();
        drawn.items.push(keyed(
            composing.key,
            vec![filled(
                SlideRect::new(60.0, 20.0, 40.0, 30.0),
                Rgb::new(0, 0, 255),
            )],
        ));
        Ok(Some(Rendered {
            list: drawn,
            faces: Faces::default(),
            not_drawn: Vec::new(),
            approximated: Vec::new(),
            undrawn: Vec::new(),
            text: Vec::new(),
            item_breaks: Vec::new(),
            elements: Vec::new(),
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        }))
    }
}

/// Edit mode composing `text` over the characters `from` to `to` of the first paragraph of
/// `key`'s words.
fn composing(key: &str, from: usize, to: usize, text: &str) -> EditState {
    let mut edit = EditState::default();
    let mut words = Words::at(NodeKey::new(key).unwrap(), None, TextPos::new(0, to));
    words.anchor = TextPos::new(0, from);
    words.composition = Some(Composition {
        text: text.to_owned(),
        active: None,
    });
    edit.editing = Some(words);
    edit
}

#[test]
fn the_edits_wanted_are_the_composition_over_the_selection_of_the_words_edited() {
    let edit = composing("box", 2, 5, "한글");
    let gathered = wanted(&edit);
    assert_eq!(gathered.len(), 1);
    let w = &gathered[0];
    assert_eq!((w.key.as_str(), w.cell), ("box", None));
    let words = edit.editing.as_ref().unwrap();
    assert_eq!(w.edits, vec![(words.selection(), "한글".to_owned())]);
    assert!(wanted(&EditState::default()).is_empty(), "nothing composed");
}

#[test]
fn a_device_box_takes_two_pixels_for_the_edges_and_stays_inside_the_picture() {
    let r = SlideRect::new(10.0, 10.0, 20.0, 5.0);
    assert_eq!(device_box(r, 2.0, [400, 200]), Some([18, 18, 62, 32]));
    assert_eq!(
        device_box(SlideRect::new(-5.0, 90.0, 300.0, 50.0), 1.0, [200, 100]),
        Some([0, 88, 200, 100]),
        "clamped to the picture"
    );
    assert_eq!(
        device_box(SlideRect::new(300.0, 0.0, 5.0, 5.0), 1.0, [200, 100]),
        None
    );
}

#[test]
fn boxes_intersect_in_the_area_they_share_or_not_at_all() {
    let a = SlideRect::new(0.0, 0.0, 10.0, 10.0);
    let b = SlideRect::new(5.0, 5.0, 10.0, 10.0);
    assert_eq!(intersect(a, b), Some(SlideRect::new(5.0, 5.0, 5.0, 5.0)));
    assert_eq!(
        intersect(a, SlideRect::new(10.0, 0.0, 5.0, 5.0)),
        None,
        "edges only"
    );
}

/// The pixels of `list` at `scale` as the page's picture holds them.
fn picture(list: &DisplayList, scale: f64) -> (Vec<u8>, [usize; 2]) {
    let raster = render_cached(list, &[], scale, None).unwrap();
    let size = [raster.width() as usize, raster.height() as usize];
    (raster.premultiplied().to_vec(), size)
}

#[test]
fn a_box_rastered_apart_is_the_pictures_pixels_in_that_box() {
    let page = TestDrawer {
        composed: Cell::new(0),
    }
    .draw(0, DrawnFor::default())
    .unwrap();
    for scale in [1.0, 2.0] {
        let (whole, size) = picture(&page.list, scale);
        let target = device_box(SlideRect::new(15.0, 15.0, 50.0, 40.0), scale, size).unwrap();
        let apart =
            raster_box(&page.list, &page, scale, target, &ImageCache::new(1 << 20)).unwrap();
        let w = target[2] - target[0];
        for y in target[1]..target[3] {
            for x in target[0]..target[2] {
                let at = (y * size[0] + x) * 4;
                let p = apart.pixels[(y - target[1]) * w + x - target[0]].to_array();
                assert_eq!(&whole[at..at + 4], &p, "pixel {x}, {y} at {scale}");
            }
        }
    }
}

#[test]
fn rows_drawn_again_are_the_boxs_rows_byte_for_byte() {
    let drawer = TestDrawer {
        composed: Cell::new(0),
    };
    let before = drawer.draw(0, DrawnFor::default()).unwrap();
    let mut now = before.clone();
    now.list.items[1] = keyed(
        "box",
        vec![filled(
            SlideRect::new(20.0, 30.0, 40.0, 30.0),
            Rgb::new(0, 0, 255),
        )],
    );
    let scale = 2.0;
    let size = [400, 200];
    let target = device_box(SlideRect::new(10.0, 10.0, 60.0, 60.0), scale, size).unwrap();
    let images = ImageCache::new(1 << 20);
    let whole = raster_box(&now.list, &now, scale, target, &images).unwrap();
    let Change::Within(r) = changed(&before.list, &now.list) else {
        panic!("the element moved");
    };
    let rows = device_rows(r, scale, target).unwrap();
    let band = raster_rows(&now.list, &now, scale, target, rows.clone(), &images).unwrap();
    let w = target[2] - target[0];
    assert_eq!(
        band.pixels,
        whole.pixels[rows.start * w..rows.end * w],
        "the rows drawn again"
    );
}

#[test]
fn a_composed_page_is_drawn_once_for_its_edits_and_the_page_itself_without_any() {
    let drawer = TestDrawer {
        composed: Cell::new(0),
    };
    let base = Arc::new(drawer.draw(0, DrawnFor::default()).unwrap());
    let mut composed = ComposedSlide::default();
    let asked = DrawnFor::default();
    let none = composed
        .drawn(&drawer, 0, &base, asked, (Vec::new(), None, None))
        .unwrap();
    assert!(Arc::ptr_eq(&none, &base), "no edit draws the page itself");
    let edit = composing("box", 0, 0, "가");
    let first = composed
        .drawn(&drawer, 0, &base, asked, (wanted(&edit), None, None))
        .unwrap();
    assert_eq!(
        first.put,
        vec!["box".to_owned()],
        "the element drawn alone is put in"
    );
    let again = composed
        .drawn(&drawer, 0, &base, asked, (wanted(&edit), None, None))
        .unwrap();
    assert!(
        Arc::ptr_eq(&first, &again),
        "the same edits draw nothing again"
    );
    assert_eq!((drawer.composed.get(), composed.work().composed), (1, 1));
    // The reach of the element before and after its edit, and the box laid over the picture.
    let reach = composed.made.as_ref().and_then(|m| m.reach).unwrap();
    assert_eq!(reach, SlideRect::new(20.0, 20.0, 80.0, 30.0));
}

#[test]
fn the_composed_box_is_the_commits_box_byte_for_byte() {
    let drawer = TestDrawer {
        composed: Cell::new(0),
    };
    let base = Arc::new(drawer.draw(0, DrawnFor::default()).unwrap());
    // The commit's build draws the element where composing drew it alone.
    let committed = TestPage {
        list: list(SlideRect::new(60.0, 20.0, 40.0, 30.0)),
        fonts: DrawingFonts::default(),
        put: Vec::new(),
    };
    let mut composed = ComposedSlide::default();
    let edit = composing("box", 0, 0, "가");
    let drawn = composed
        .drawn(
            &drawer,
            0,
            &base,
            DrawnFor::default(),
            (wanted(&edit), None, None),
        )
        .unwrap();
    let reach = composed.made.as_ref().and_then(|m| m.reach).unwrap();
    let images = ImageCache::new(1 << 20);
    for (scale, shown) in [
        (1.0, None),
        (4.0, None),
        (4.0, Some(SlideRect::new(30.0, 25.0, 40.0, 20.0))),
    ] {
        let (_, size) = picture(&base.list, scale);
        let shown = shown.unwrap_or(SlideRect::new(0.0, 0.0, 200.0, 100.0));
        let target = device_box(intersect(reach, shown).unwrap(), scale, size).unwrap();
        let composed_box = raster_box(&drawn.list, &*drawn, scale, target, &images).unwrap();
        let committed_box =
            raster_box(&committed.list, &committed, scale, target, &images).unwrap();
        assert_eq!(
            composed_box.pixels, committed_box.pixels,
            "at {scale}: the composed box is the commit's box, exactly"
        );
    }
}

/// A retouch of the element's picture.
fn retouch(level: u8) -> Retouched {
    Retouched {
        key: NodeKey::new("box").unwrap(),
        image: ImageData::rgba8(4, 4, Alpha::Straight, Arc::from(vec![level; 64])).unwrap(),
    }
}

#[test]
fn a_retouch_is_drawn_once_and_ending_it_draws_the_page_itself() {
    let drawer = TestDrawer {
        composed: Cell::new(0),
    };
    let base = Arc::new(drawer.draw(0, DrawnFor::default()).unwrap());
    let mut composed = ComposedSlide::default();
    let asked = DrawnFor::default();
    let r = retouch(40);
    let made = composed
        .drawn(&drawer, 0, &base, asked, (Vec::new(), None, Some(&r)))
        .unwrap();
    assert!(!Arc::ptr_eq(&made, &base), "the retouch is drawn");
    let again = composed
        .drawn(&drawer, 0, &base, asked, (Vec::new(), None, Some(&r)))
        .unwrap();
    assert!(
        Arc::ptr_eq(&again, &made),
        "the same retouch is the drawing made before"
    );
    let ended = composed
        .drawn(&drawer, 0, &base, asked, (Vec::new(), None, None))
        .unwrap();
    assert!(
        Arc::ptr_eq(&ended, &base),
        "ending it gives the page's own drawing"
    );
}

#[test]
fn each_retouch_step_rasters_the_box_again() {
    let drawer = TestDrawer {
        composed: Cell::new(0),
    };
    let base = Arc::new(drawer.draw(0, DrawnFor::default()).unwrap());
    let mut composed = ComposedSlide::default();
    let ctx = egui::Context::default();
    let cache = ImageCache::new(1 << 20);
    let shown = SlideRect::new(0.0, 0.0, 200.0, 100.0);
    let mut step = |level: u8| {
        let r = retouch(level);
        composed
            .drawn(
                &drawer,
                0,
                &base,
                DrawnFor::default(),
                (Vec::new(), None, Some(&r)),
            )
            .unwrap();
        let laid = composed
            .picture(&ctx, (1.0, [200, 100]), shown, &cache)
            .unwrap();
        assert!(laid.is_some(), "the retouched box is laid over the picture");
        composed.work().rastered
    };
    assert_eq!(step(40), 1);
    assert_eq!(step(200), 2, "other pixels raster the box again");
    assert_eq!(step(90), 3);
}
