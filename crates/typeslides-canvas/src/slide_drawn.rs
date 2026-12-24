//! A presentation's slides as the canvas's picture cache draws them: one slide's drawing with
//! the answers read off it ([`DrawnSlide`]), the slides of a deck drawn with the build's options
//! ([`SlideDrawer`]), and the deck the drawing threads draw from ([`DrawSource`]).

use std::sync::Arc;

use typecore_canvas::StandIn;
use typecore_canvas::error::CanvasError;
use typecore_canvas::hit::Answers;
use typecore_canvas::page::{DrawnFor, PageDrawer, PageDrawing, PageSource};
use typecore_canvas::reading::Reading;
use typecore_canvas::surface::Surface;
use typecore_canvas::transform::{Arrangement, PageBox};
// The display list's picture item is renamed apart from the cache's slide picture.
use typecore_draw::Picture as ListPicture;
use typecore_draw::{
    Affine, DisplayList, DrawError, ImageData, ImageId, Item, NodeKey, Point, Rect,
};
use typecore_font::{DrawingFonts, FontFace};
use typecore_registry::part::PartKind;
use typecore_render::boxes::edit::ElementGeometry;
use typecore_render::boxes::text::SlideText;
use typecore_render::boxes::{ElementBox, element_boxes};
use typecore_render::element_style::Composing;
use typecore_render::error::RenderError;
use typecore_render::merge::{put_element, put_instead};
use typecore_text::editing::Placed;
use typeslides_model::deck::Deck;
use typeslides_registry::kinds::SLIDE;
use typeslides_render::{RenderOptions, Rendered, render_composing, render_slide};

use crate::fonts::DeckFonts;
use crate::slide_surface::SlideSurface;

/// Points every picture of `items` inside the group keyed `key` (all of them when `inside`) at
/// the image `to` (its id and size), each source rectangle scaled from its image's size in
/// `sizes` to `to`'s.
fn retarget(
    items: &mut [Item],
    key: &str,
    inside: bool,
    sizes: &[(f64, f64)],
    to: (ImageId, (f64, f64)),
) -> Result<(), CanvasError> {
    for item in items {
        match item {
            Item::Group(g) => {
                let here = inside || g.key.as_ref().is_some_and(|k| k.as_str() == key);
                retarget(&mut g.items, key, here, sizes, to)?;
            }
            Item::Picture(p) if inside => {
                let (id, (w, h)) = to;
                let (ow, oh) = sizes
                    .get(p.image().index())
                    .copied()
                    .ok_or(CanvasError::Retouch(DrawError::UnknownImage(p.image())))?;
                let (sx, sy) = (w / ow, h / oh);
                let source = p
                    .source()
                    .map(|r| Rect::new(r.x * sx, r.y * sy, r.width * sx, r.height * sy));
                let opacity = p.opacity;
                let mut moved =
                    ListPicture::new(id, p.dest(), source).map_err(CanvasError::Retouch)?;
                moved.opacity = opacity;
                *p = moved;
            }
            _ => {}
        }
    }
    Ok(())
}

/// One slide drawn, with the answers the canvas reads off the drawing.
#[derive(Debug)]
pub struct DrawnSlide {
    /// The slide's key and its index in the deck it was drawn from.
    pub key: String,
    pub index: usize,
    /// The drawing, with where every character of its words is drawn.
    pub rendered: Rendered,
    /// What the slide's text was drawn in: the families a face of another family drew.
    pub fonts: DrawingFonts,
    /// Every keyed group's box, in drawing order.
    pub boxes: Vec<ElementBox>,
    /// Whether the drawing recorded edit mode's geometry ([`RenderOptions::edit_geometry`]):
    /// each element's turned frame, outline, handles and sites, and where each shape's words
    /// are placed on the slide.
    pub edit: bool,
    /// Whether the drawing holds each paragraph of a shape's text in a group of its own
    /// ([`RenderOptions::text_ranges`]), which a slide show's paragraph builds move.
    pub ranges: bool,
    /// Whether it also holds each word and letter in a group of its own
    /// ([`RenderOptions::text_units`]), which effects played word by word or letter by letter move.
    pub units: bool,
    /// Whether it holds each chart part in a group of its own ([`RenderOptions::graphic_parts`]),
    /// which a slide show's chart builds show part by part.
    pub parts: bool,
    /// Each shape body's map from its frame to the slide, index for index with
    /// `rendered.text`; empty unless `edit`.
    bodies: Vec<Option<Affine>>,
}

impl DrawnSlide {
    /// The words of the page's own elements: what the find searches on a slide. The words a
    /// slide master or a slide layout draws under the slide's are the template's, found on the
    /// template's own page or not at all.
    #[must_use]
    pub fn own_text(&self) -> SlideText<'_> {
        self.text().own()
    }

    /// The slide's size in slide px.
    #[must_use]
    pub fn size(&self) -> (f64, f64) {
        let b = self.rendered.list.bounds();
        (b.width, b.height)
    }

    /// The display list.
    #[must_use]
    pub fn list(&self) -> &DisplayList {
        &self.rendered.list
    }

    /// This slide with its items drawn as `rendered` holds them, and every answer read off the
    /// slide its own: `rendered` records what this slide's drawing records.
    fn painted(&self, rendered: Rendered) -> DrawnSlide {
        DrawnSlide {
            key: self.key.clone(),
            index: self.index,
            rendered,
            fonts: self.fonts.clone(),
            boxes: self.boxes.clone(),
            edit: self.edit,
            ranges: self.ranges,
            units: self.units,
            parts: self.parts,
            bodies: self.bodies.clone(),
        }
    }
}

impl Answers for DrawnSlide {
    fn boxes(&self) -> &[ElementBox] {
        &self.boxes
    }

    fn elements(&self) -> &[ElementGeometry] {
        &self.rendered.elements
    }

    fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>> {
        self.rendered
            .text
            .iter()
            .zip(&self.bodies)
            .find(|(t, _)| t.key == key.as_str() && t.cell == cell)
            .and_then(|(t, at)| Some(t.body.placed((*at)?)))
    }

    fn on_glyph(&self, key: &NodeKey, cell: Option<(usize, usize)>, x: f64, y: f64) -> bool {
        let Some(body) = self.body(key, cell) else {
            return false;
        };
        let Some(back) = body.at().inverse() else {
            return false;
        };
        let p = back.apply(Point::new(x, y));
        self.rendered
            .text
            .iter()
            .filter(|t| t.key == key.as_str() && t.cell == cell)
            .flat_map(|t| &t.boxes)
            .any(|b| {
                p.x >= b.rect.x
                    && p.x <= b.rect.right()
                    && p.y >= b.rect.y
                    && p.y <= b.rect.bottom()
            })
    }

    fn holds_text(&self, key: &NodeKey) -> bool {
        self.rendered.text.iter().any(|t| t.key == key.as_str())
    }

    fn text(&self) -> SlideText<'_> {
        SlideText::new(&self.rendered.list, &self.rendered.text)
    }
}

impl PageDrawing for DrawnSlide {
    const KIND: PartKind = SLIDE;

    fn key(&self) -> &str {
        &self.key
    }

    fn index(&self) -> usize {
        self.index
    }

    fn drawn_for(&self) -> DrawnFor {
        DrawnFor {
            edit: self.edit,
            ranges: self.ranges,
            units: self.units,
            parts: self.parts,
        }
    }

    fn size(&self) -> (f64, f64) {
        DrawnSlide::size(self)
    }

    fn list(&self) -> &DisplayList {
        DrawnSlide::list(self)
    }

    fn faces(&self) -> &[Arc<FontFace>] {
        self.rendered.faces.as_slice()
    }

    fn fonts(&self) -> &DrawingFonts {
        &self.fonts
    }

    /// `base` with each element of `redrawn` as its own drawing draws it
    /// (`typeslides_render::render_composing`), keyed as the element: its items put where its
    /// group stands, and what is answered of it (its box, its edit geometry, where its words
    /// stand) read off its own drawing.
    fn with_elements(&self, redrawn: &[(String, Rendered)]) -> Result<DrawnSlide, CanvasError> {
        let base = self;
        let mut rendered = base.rendered.clone();
        let mut boxes = base.boxes.clone();
        for (key, drawn) in redrawn {
            // A notes page runs on past its foot with the lines of its note.
            rendered.list.cover(drawn.list.bounds());
            put_element(&mut rendered, drawn, key).map_err(CanvasError::Merge)?;
            let alone = element_boxes(&drawn.list, drawn.faces.as_slice())
                .map_err(|e| CanvasError::MissingFace(e.0))?;
            put_boxes(&mut boxes, alone, key);
        }
        let bodies = bodies_of(&rendered, base.edit);
        Ok(DrawnSlide {
            key: base.key.clone(),
            index: base.index,
            rendered,
            fonts: base.fonts.clone(),
            boxes,
            edit: base.edit,
            ranges: base.ranges,
            units: base.units,
            parts: base.parts,
            bodies,
        })
    }

    /// `base` with every picture the element `key` draws (its body, and the copies its shadow,
    /// reflection or other effects draw of it) drawn from `image` instead: each picture's
    /// source rectangle scaled from its own image's pixels to `image`'s, its place, clip, opacity
    /// and effects kept. Nothing else of the drawing changes, so every answer read off it is
    /// `base`'s.
    fn with_image(&self, key: &str, image: &ImageData) -> Result<DrawnSlide, CanvasError> {
        let base = self;
        let mut rendered = base.rendered.clone();
        let sizes: Vec<(f64, f64)> = rendered
            .list
            .images()
            .iter()
            .map(|i| (f64::from(i.width), f64::from(i.height)))
            .collect();
        let id = rendered
            .list
            .add_image(image.clone())
            .ok_or(CanvasError::ImageTable)?;
        let to = (f64::from(image.width), f64::from(image.height));
        retarget(&mut rendered.list.items, key, false, &sizes, (id, to))?;
        Ok(base.painted(rendered))
    }

    /// This slide with the elements a stand-in names drawn as its drawing draws its own: only
    /// the items change, so the boxes, the edit geometry and where the words stand answer for
    /// the elements the deck holds.
    fn with_stand_in(&self, stand_in: &StandIn) -> Result<DrawnSlide, CanvasError> {
        let mut rendered = self.rendered.clone();
        let keys: Vec<&str> = stand_in.keys.iter().map(NodeKey::as_str).collect();
        put_instead(&mut rendered, &stand_in.drawn, &keys).map_err(CanvasError::Merge)?;
        Ok(self.painted(rendered))
    }
}

/// What `options` ask a slide's drawing to record.
pub(crate) fn drawn_for(options: &RenderOptions<'_>) -> DrawnFor {
    DrawnFor {
        edit: options.edit_geometry,
        ranges: options.text_ranges,
        units: options.text_units,
        parts: options.graphic_parts,
    }
}

/// The slides of a deck as the canvas's cache draws them, with `options` and what each
/// drawing is asked to record.
#[derive(Clone, Copy)]
pub struct SlideDrawer<'a> {
    deck: &'a Deck,
    options: &'a RenderOptions<'a>,
}

impl<'a> SlideDrawer<'a> {
    #[must_use]
    pub fn new(deck: &'a Deck, options: &'a RenderOptions<'a>) -> Self {
        SlideDrawer { deck, options }
    }

    /// The deck the slides are drawn from.
    #[must_use]
    pub fn deck(&self) -> &'a Deck {
        self.deck
    }

    /// The options a slide is drawn with when it records what `asked` asks.
    #[must_use]
    pub fn options(&self, asked: DrawnFor) -> RenderOptions<'a> {
        RenderOptions {
            edit_geometry: asked.edit,
            text_ranges: asked.ranges,
            text_units: asked.units,
            graphic_parts: asked.parts,
            ..*self.options
        }
    }
}

impl Surface for SlideDrawer<'_> {
    fn page_count(&self) -> usize {
        SlideSurface::new(self.deck).page_count()
    }

    fn page_box(&self, page: usize) -> Option<PageBox> {
        SlideSurface::new(self.deck).page_box(page)
    }

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn arrangement(&self) -> Arrangement {
        SlideSurface::new(self.deck).arrangement()
    }

    fn reading(&self, page: usize) -> Vec<Reading> {
        SlideSurface::new(self.deck).reading(page)
    }
}

impl PageDrawer for SlideDrawer<'_> {
    type Drawing = DrawnSlide;

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn draw(&self, page: usize, asked: DrawnFor) -> Result<DrawnSlide, CanvasError> {
        draw_slide(self.deck, page, &self.options(asked))
    }

    fn compose(
        &self,
        page: usize,
        composing: &Composing<'_>,
        asked: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError> {
        let options = RenderOptions {
            text_geometry: true,
            ..self.options(asked)
        };
        render_composing(self.deck, page, composing, &options).map_err(CanvasError::Render)
    }
}

/// What the drawing threads draw from: one build's deck and the faces its words are drawn
/// in, both shared with the screen that shows the build, so making one copies nothing.
#[derive(Clone)]
pub struct DrawSource {
    deck: Arc<Deck>,
    fonts: DeckFonts,
}

impl DrawSource {
    /// The deck `deck` of a build drawn in `fonts`.
    #[must_use]
    pub fn new(deck: Arc<Deck>, fonts: DeckFonts) -> Self {
        DrawSource { deck, fonts }
    }

    /// The deck the threads draw.
    #[must_use]
    pub fn deck(&self) -> &Deck {
        &self.deck
    }
}

impl PageSource for DrawSource {
    type Drawing = DrawnSlide;

    fn draw(&self, page: usize) -> Result<DrawnSlide, CanvasError> {
        draw_slide(&self.deck, page, &self.fonts.options())
    }
}

/// `boxes`, a slide's element boxes, with those of the element `key` and the keyed groups
/// inside it taken from `alone`, the boxes of the element drawn alone: put where the element's
/// first box stood, each keeping the outermost group the slide draws it in. A group holding the
/// element (in `alone` and not the element's own) covers what it covered and the element's box
/// now. Only the element's own drawing is outlined, so the work is the element's.
fn put_boxes(boxes: &mut Vec<ElementBox>, alone: Vec<ElementBox>, key: &str) {
    let own = |k: &str| k == key || k.strip_prefix(key).is_some_and(|r| r.starts_with('.'));
    let top = boxes
        .iter()
        .find(|b| b.key.as_str() == key)
        .map(|b| b.top.clone());
    let (mine, holding): (Vec<ElementBox>, Vec<ElementBox>) =
        alone.into_iter().partition(|b| own(b.key.as_str()));
    for h in holding {
        if let Some(b) = boxes.iter_mut().find(|b| b.key == h.key) {
            b.rect = match (b.rect, h.rect) {
                (Some(a), Some(n)) => Some(a.union(n)),
                (a, n) => a.or(n),
            };
        }
    }
    let at = boxes
        .iter()
        .position(|b| own(b.key.as_str()))
        .unwrap_or(boxes.len());
    boxes.retain(|b| !own(b.key.as_str()));
    let at = at.min(boxes.len());
    let mine = mine.into_iter().map(|mut b| {
        if let Some(top) = &top {
            b.top = top.clone();
        }
        b
    });
    boxes.splice(at..at, mine);
}

/// Each body's map from its frame to the slide in `rendered`, index for index with its words;
/// empty unless `edit`.
fn bodies_of(rendered: &Rendered, edit: bool) -> Vec<Option<Affine>> {
    if !edit {
        return Vec::new();
    }
    let text = SlideText::new(&rendered.list, &rendered.text);
    rendered
        .text
        .iter()
        .map(|t| text.body(&t.key, t.cell).map(|b| b.at()))
        .collect()
}

/// The slide at `index` of `deck` drawn with `options` and the character boxes of its words,
/// with the answers read off the drawing.
///
/// # Errors
///
/// [`CanvasError`] when the slide cannot be drawn.
pub(crate) fn draw_slide(
    deck: &Deck,
    index: usize,
    options: &RenderOptions<'_>,
) -> Result<DrawnSlide, CanvasError> {
    drawn_page(deck, index, options, render_slide)
}

/// The page at `index` of `deck` that `render` draws with `options` and the character boxes of
/// its words, keyed by its slide's key, with the answers read off it: a slide, or a slide's
/// notes page.
pub(crate) fn drawn_page<'a>(
    deck: &'a Deck,
    index: usize,
    options: &RenderOptions<'a>,
    render: impl FnOnce(&'a Deck, usize, &RenderOptions<'a>) -> Result<Rendered, RenderError>,
) -> Result<DrawnSlide, CanvasError> {
    let slide = deck.slides.get(index).ok_or(CanvasError::NoPage(index))?;
    drawn_as(slide.key.clone(), index, options, |options| {
        render(deck, index, options)
    })
}

/// The page keyed `key`, the one at `index` of what its canvas shows, that `render` draws with
/// `options` and the character boxes of its words, with the answers read off it.
pub(crate) fn drawn_as<'a>(
    key: String,
    index: usize,
    options: &RenderOptions<'a>,
    render: impl FnOnce(&RenderOptions<'a>) -> Result<Rendered, RenderError>,
) -> Result<DrawnSlide, CanvasError> {
    let options = RenderOptions {
        text_geometry: true,
        ..*options
    };
    let (rendered, fonts) = DrawingFonts::recording(|| render(&options));
    answered(
        key,
        index,
        &options,
        rendered.map_err(CanvasError::Render)?,
        fonts,
    )
}

/// The page keyed `key`, the one at `index` of what its canvas shows, as `render` draws it whole
/// with edits not built yet, with the answers read off it; `None` where `render` draws none, as
/// for edits of a page that holds none of their elements.
pub(crate) fn composed_as<'a>(
    key: String,
    index: usize,
    options: &RenderOptions<'a>,
    render: impl FnOnce(&RenderOptions<'a>) -> Result<Option<Rendered>, RenderError>,
) -> Result<Option<DrawnSlide>, CanvasError> {
    let options = RenderOptions {
        text_geometry: true,
        ..*options
    };
    let (rendered, fonts) = DrawingFonts::recording(|| render(&options));
    rendered
        .map_err(CanvasError::Render)?
        .map(|rendered| answered(key, index, &options, rendered, fonts))
        .transpose()
}

/// `rendered`, the page keyed `key` drawn with `options` in `fonts`, with the answers the canvas
/// reads off it.
fn answered(
    key: String,
    index: usize,
    options: &RenderOptions<'_>,
    rendered: Rendered,
    fonts: DrawingFonts,
) -> Result<DrawnSlide, CanvasError> {
    let boxes = element_boxes(&rendered.list, rendered.faces.as_slice())
        .map_err(|e| CanvasError::MissingFace(e.0))?;
    let bodies = bodies_of(&rendered, options.edit_geometry);
    Ok(DrawnSlide {
        key,
        index,
        edit: options.edit_geometry,
        ranges: options.text_ranges,
        units: options.text_units,
        parts: options.graphic_parts,
        rendered,
        fonts,
        boxes,
        bodies,
    })
}
