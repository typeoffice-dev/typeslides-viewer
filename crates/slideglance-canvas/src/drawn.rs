//! What the canvas keeps of the slides it draws: each slide's drawing with the answers read
//! off it (element boxes, character boxes and, for edit mode, each element's edit geometry and
//! where each body's words are placed), and the pictures of it uploaded to the screen.
//!
//! Bound: the drawings of at most [`DRAWN_LIMIT`] slides, the ones used last, and pictures up
//! to [`PICTURE_BUDGET`] bytes of pixels, the ones used last; a picture is released at once
//! past the budget, a drawing past the limit. A drawing made for edit mode also holds each
//! element's geometry and flattened outline ([`Rendered::elements`]), released with the
//! drawing. A slide a build changed loses both at once ([`SlideCache::invalidate`]). The size
//! of every slide drawn is kept beside them (one pair of numbers a slide of the deck), so a
//! picture kept is found without drawing its slide again.
//!
//! A drawing made with edit geometry serves view mode too, since the geometry is recorded
//! beside the display list and changes none of it; a drawing made without it is drawn again
//! the first time edit mode asks for the slide.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use slideglance_draw::{Affine, DisplayList, NodeKey, Point};
use slideglance_model::deck::Deck;
use slideglance_playback::PlaybackError;
use slideglance_raster::RasterError;
use slideglance_render::boxes::edit::ElementGeometry;
use slideglance_render::boxes::text::SlideText;
use slideglance_render::boxes::{ElementBox, element_at, element_boxes};
use slideglance_render::{RenderError, RenderOptions, Rendered, render_slide};
use slideglance_text::editing::Placed;

/// The most slides whose drawing the canvas keeps.
pub const DRAWN_LIMIT: usize = 4;

/// The most bytes of pixels the canvas keeps uploaded to the screen: about four slides at
/// 3840 by 2160 pixels and a slide list of small pictures.
pub const PICTURE_BUDGET: usize = 160 << 20;

/// Why the canvas could not draw a slide.
#[derive(Debug)]
pub enum CanvasError {
    /// The deck has no slide at this index.
    NoSlide(usize),
    /// The renderer refused the slide.
    Render(RenderError),
    /// A glyph run names this face of the drawing's face table, which the drawing does not
    /// hold.
    MissingFace(usize),
    /// The raster backend refused the drawing.
    Raster(RasterError),
    /// The playback refused a position of the slide.
    Playback(PlaybackError),
}

impl fmt::Display for CanvasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CanvasError::NoSlide(i) => write!(f, "the deck has no slide {}", i + 1),
            CanvasError::Render(e) => write!(f, "{e}"),
            CanvasError::MissingFace(i) => {
                write!(
                    f,
                    "a glyph run names face {i}, which the drawing does not hold"
                )
            }
            CanvasError::Raster(e) => write!(f, "{e}"),
            CanvasError::Playback(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CanvasError {}

/// One slide drawn, with the answers the canvas reads off the drawing.
#[derive(Debug)]
pub struct DrawnSlide {
    /// The slide's key and its index in the deck it was drawn from.
    pub key: String,
    pub index: usize,
    /// The drawing, with where every character of its words is drawn.
    pub rendered: Rendered,
    /// Every keyed group's box, in drawing order.
    pub boxes: Vec<ElementBox>,
    /// Whether the drawing recorded edit mode's geometry ([`RenderOptions::edit_geometry`]):
    /// each element's turned frame, outline, handles and sites, and where each shape's words
    /// are placed on the slide.
    pub edit: bool,
    /// Whether the drawing holds each paragraph of a shape's text in a group of its own
    /// ([`RenderOptions::text_ranges`]), which a slide show's paragraph builds move.
    pub ranges: bool,
    /// Each shape body's map from its frame to the slide, index for index with
    /// `rendered.text`; empty unless `edit`.
    bodies: Vec<Option<Affine>>,
}

impl DrawnSlide {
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

    /// The key of the element at the slide point `(x, y)`
    /// (`slideglance_render::boxes::element_at`).
    #[must_use]
    pub fn element_at(&self, x: f64, y: f64) -> Option<&NodeKey> {
        element_at(&self.boxes, x, y)
    }

    /// The box of the element `key`.
    #[must_use]
    pub fn element_box(&self, key: &NodeKey) -> Option<&ElementBox> {
        self.boxes.iter().find(|b| &b.key == key)
    }

    /// Whether the element `key` draws words of its own (a shape's body or a table's cells).
    #[must_use]
    pub fn holds_text(&self, key: &NodeKey) -> bool {
        self.rendered.text.iter().any(|t| t.key == key.as_str())
    }

    /// The slide's words, to search them and cut them into ranges.
    #[must_use]
    pub fn text(&self) -> SlideText<'_> {
        SlideText::new(&self.rendered.list, &self.rendered.text)
    }

    /// What edit mode knows of each element of the slide, in drawing order; empty unless the
    /// slide was drawn for edit mode.
    #[must_use]
    pub fn elements(&self) -> &[ElementGeometry] {
        &self.rendered.elements
    }

    /// What edit mode knows of the element `key`.
    #[must_use]
    pub fn element(&self, key: &NodeKey) -> Option<&ElementGeometry> {
        self.rendered
            .elements
            .iter()
            .find(|e| e.key == key.as_str())
    }

    /// The words of the shape `key`, or of its table cell `cell` (row, grid column), placed
    /// on the slide, answering the editing operations in slide px (`SlideText::body`); `None`
    /// for a shape or a cell that draws no body or a slide not drawn for edit mode.
    #[must_use]
    pub fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>> {
        self.rendered
            .text
            .iter()
            .zip(&self.bodies)
            .find(|(t, _)| t.key == key.as_str() && t.cell == cell)
            .and_then(|(t, at)| Some(t.body.placed((*at)?)))
    }

    /// Whether the slide point `(x, y)` lies on a drawn character of the shape `key`, or of its
    /// table cell `cell`: inside one of its character boxes, taken back into the body's frame.
    #[must_use]
    pub fn on_glyph(&self, key: &NodeKey, cell: Option<(usize, usize)>, x: f64, y: f64) -> bool {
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
}

/// A picture of a slide uploaded to the screen.
struct Picture {
    texture: TextureHandle,
    size: [usize; 2],
    bytes: usize,
    used: u64,
}

/// A slide's drawing and when it was used last.
struct Kept {
    drawn: Arc<DrawnSlide>,
    used: u64,
}

/// The drawings and pictures of the slides the canvas shows.
#[derive(Default)]
pub struct SlideCache {
    drawn: BTreeMap<String, Kept>,
    /// Each slide's size in slide px, with the index it was drawn at.
    sizes: BTreeMap<String, (usize, (f64, f64))>,
    pictures: BTreeMap<(String, usize, [usize; 2]), Picture>,
    clock: u64,
    work: CacheWork,
}

/// What a [`SlideCache`] has done since it was made, counted rather than timed: the slides it
/// drew (`slideglance_render::render_slide`, with their element boxes) and the pictures it
/// rasterised and uploaded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheWork {
    pub drawn: u64,
    pub rastered: u64,
}

impl SlideCache {
    /// The drawing of the slide at `index` of `deck`: the kept one, or drawn now with
    /// `options` and the character boxes of its words. A kept drawing serves when it holds
    /// edit geometry or `options` asks for none, and its paragraphs apart or `options` asks
    /// for them together.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
    ) -> Result<Arc<DrawnSlide>, CanvasError> {
        let slide = deck.slides.get(index).ok_or(CanvasError::NoSlide(index))?;
        self.clock += 1;
        if let Some(kept) = self.drawn.get_mut(&slide.key)
            && kept.drawn.index == index
            && (kept.drawn.edit || !options.edit_geometry)
            && (kept.drawn.ranges || !options.text_ranges)
        {
            kept.used = self.clock;
            return Ok(Arc::clone(&kept.drawn));
        }
        let options = RenderOptions {
            text_geometry: true,
            ..*options
        };
        let rendered = render_slide(deck, index, &options).map_err(CanvasError::Render)?;
        self.work.drawn += 1;
        let boxes = element_boxes(&rendered.list, rendered.faces.as_slice())
            .map_err(|e| CanvasError::MissingFace(e.0))?;
        let bodies = match options.edit_geometry {
            true => {
                let text = SlideText::new(&rendered.list, &rendered.text);
                rendered
                    .text
                    .iter()
                    .map(|t| text.body(&t.key, t.cell).map(|b| b.at()))
                    .collect()
            }
            false => Vec::new(),
        };
        let drawn = Arc::new(DrawnSlide {
            key: slide.key.clone(),
            index,
            edit: options.edit_geometry,
            ranges: options.text_ranges,
            rendered,
            boxes,
            bodies,
        });
        self.sizes.insert(slide.key.clone(), (index, drawn.size()));
        self.drawn.insert(
            slide.key.clone(),
            Kept {
                drawn: Arc::clone(&drawn),
                used: self.clock,
            },
        );
        while self.drawn.len() > DRAWN_LIMIT {
            let Some(oldest) = oldest(self.drawn.iter().map(|(k, v)| (k, v.used))) else {
                break;
            };
            self.drawn.remove(&oldest);
        }
        Ok(drawn)
    }

    /// The size in slide px of the slide at `index`: the one kept, or its drawing's.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide is not kept and cannot be drawn.
    pub fn size(
        &mut self,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
    ) -> Result<(f64, f64), CanvasError> {
        let slide = deck.slides.get(index).ok_or(CanvasError::NoSlide(index))?;
        let known = self
            .sizes
            .get(&slide.key)
            .filter(|(at, _)| *at == index)
            .map(|(_, size)| *size);
        match known {
            Some(size) => Ok(size),
            None => Ok(self.drawn(deck, index, options)?.size()),
        }
    }

    /// The picture of the slide at `index` drawn at `scale` device pixels a slide px
    /// (`slideglance_raster::render`), or at the largest scale whose picture fits the
    /// screen's largest texture, uploaded to `ctx`, and its size in pixels.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide cannot be drawn or rasterised.
    pub fn picture(
        &mut self,
        ctx: &Context,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
        scale: f64,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        let slide = deck.slides.get(index).ok_or(CanvasError::NoSlide(index))?;
        let (w, h) = self.size(deck, index, options)?;
        // The screen takes no texture with a side past its limit: past it the picture is
        // drawn at the largest scale it takes and shown stretched.
        let side = ctx.input(|i| i.max_texture_side) as f64;
        let scale = scale.min(side / w.max(h).max(1.0));
        let size = [pixels(w * scale), pixels(h * scale)];
        self.clock += 1;
        let key = (slide.key.clone(), index, size);
        if let Some(p) = self.pictures.get_mut(&key) {
            p.used = self.clock;
            return Ok((p.texture.id(), p.size));
        }
        let drawn = self.drawn(deck, index, options)?;
        self.work.rastered += 1;
        let raster = slideglance_raster::render(
            &drawn.rendered.list,
            drawn.rendered.faces.as_slice(),
            scale,
        )
        .map_err(CanvasError::Raster)?;
        let drawn_size = [raster.width() as usize, raster.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(drawn_size, raster.premultiplied());
        let name = format!("slide {} {}x{}", slide.key, drawn_size[0], drawn_size[1]);
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        let id = texture.id();
        self.pictures.insert(
            key,
            Picture {
                texture,
                size: drawn_size,
                bytes: drawn_size[0] * drawn_size[1] * 4,
                used: self.clock,
            },
        );
        self.release_pictures();
        Ok((id, drawn_size))
    }

    /// Drops what the canvas keeps of the slides `slides` names, or of every slide.
    pub fn invalidate(&mut self, all: bool, slides: &BTreeSet<String>) {
        if all {
            self.drawn.clear();
            self.sizes.clear();
            self.pictures.clear();
        } else {
            self.drawn.retain(|key, _| !slides.contains(key));
            self.sizes.retain(|key, _| !slides.contains(key));
            self.pictures.retain(|(key, _, _), _| !slides.contains(key));
        }
    }

    /// What the cache has drawn and rasterised so far.
    #[must_use]
    pub fn work(&self) -> CacheWork {
        self.work
    }

    /// The slides whose drawing is kept.
    #[must_use]
    pub fn drawn_count(&self) -> usize {
        self.drawn.len()
    }

    /// Whether the drawing of the slide `key` is kept.
    #[must_use]
    pub fn holds_drawing(&self, key: &str) -> bool {
        self.drawn.contains_key(key)
    }

    /// The pictures kept and the bytes of pixels they hold.
    #[must_use]
    pub fn pictures(&self) -> (usize, usize) {
        (
            self.pictures.len(),
            self.pictures.values().map(|p| p.bytes).sum(),
        )
    }

    /// Releases the pictures used longest ago until the rest fit the budget. The picture
    /// used last is kept whatever its size, since the canvas is drawing it.
    fn release_pictures(&mut self) {
        let mut held: usize = self.pictures.values().map(|p| p.bytes).sum();
        while held > PICTURE_BUDGET && self.pictures.len() > 1 {
            let Some(oldest) = oldest(self.pictures.iter().map(|(k, v)| (k, v.used))) else {
                break;
            };
            if let Some(p) = self.pictures.remove(&oldest) {
                held -= p.bytes;
            }
        }
    }
}

/// The key used longest ago.
fn oldest<'k, K: Clone + 'k>(entries: impl Iterator<Item = (&'k K, u64)>) -> Option<K> {
    entries
        .min_by_key(|(_, used)| *used)
        .map(|(k, _)| k.clone())
}

/// A length in device pixels as the raster backend rounds it: to the nearest, at least one.
fn pixels(v: f64) -> usize {
    v.round().max(1.0) as usize
}
