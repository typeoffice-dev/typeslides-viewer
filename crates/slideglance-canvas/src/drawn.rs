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
//! picture kept is found without drawing its slide again, and so is what its text was drawn
//! in ([`DrawingFonts`], the families a face of another family drew, a few rows a slide): the
//! font report reads it for every slide drawn since the slide last changed
//! ([`SlideCache::fonts`]), whatever drawing was released since.
//!
//! Pictures are drawn ahead too, off the UI thread ([`crate::ahead`]): a screen asks for the
//! pictures it shows and the ones next to them ([`SlideCache::picture_ahead`]), shows what it
//! has meanwhile, and [`SlideCache::pump`] hands what it asked for to the drawing threads and
//! takes what they drew. Each slide counts how often its drawings were dropped, so a picture
//! drawn before the slide changed is not taken. A picture of a slide a build changed stays,
//! marked out of date, to stand in for the new one until it lands; it counts toward the
//! budget like any other and goes when the new one lands. A slide that could not be drawn
//! keeps why, one entry a slide, until it is dropped again.
//!
//! A drawing made with edit geometry serves view mode too, since the geometry is recorded
//! beside the display list and changes none of it; a drawing made without it is drawn again
//! the first time edit mode asks for the slide.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use slideglance_doc::LayoutFailure;
// The display list's picture item is renamed apart from this module's slide picture.
use slideglance_draw::Picture as ListPicture;
use slideglance_draw::{
    Affine, DisplayList, DrawError, ImageData, ImageId, Item, NodeKey, Point, Rect,
};
use slideglance_font::DrawingFonts;
use slideglance_model::deck::Deck;
use slideglance_playback::PlaybackError;
use slideglance_raster::{ImageCache, RasterError};
use slideglance_render::boxes::edit::ElementGeometry;
use slideglance_render::boxes::text::SlideText;
use slideglance_render::boxes::{ElementBox, element_at, element_boxes};
use slideglance_render::merge::{MergeError, put_element};
use slideglance_render::{RenderOptions, Rendered, render_slide, slide_size};
use typecore_render::RenderError;
use typecore_text::editing::Placed;

#[cfg(not(target_arch = "wasm32"))]
use crate::ahead::DRAWERS;
use crate::ahead::{DrawSource, Drawers, Job, Landed, Need, Request, draw_job};
use crate::host_pixels::{Answer, HostPixels, MAX_PIXELS_SIDE, Pixels, Wanted, pixel_size};
use crate::layouts::LayoutPictures;
use slideglance_registry::kinds::SLIDE;
use slideglance_registry::part::PartChanges;

/// The most slides whose drawing the canvas keeps: the slide a show shows, the ones a press on
/// and a press back move to, which it draws ahead, and the presenter view's next, with room for
/// one drawn again with its paragraphs apart.
pub const DRAWN_LIMIT: usize = 6;

/// The most bytes of pixels the canvas keeps uploaded to the screen: about four slides at
/// 3840 by 2160 pixels and a slide list of small pictures.
pub const PICTURE_BUDGET: usize = 160 << 20;

/// The bytes of slide pictures uploaded to the screen's memory in one frame at most, one picture
/// of a 4K show's size past it: a burst of large pictures landing together would otherwise
/// sit in the graphics memory at once with the staging copies of each.
#[cfg(not(target_arch = "wasm32"))]
const UPLOAD_PER_FRAME: usize = 40 << 20;

/// The drop marks the canvas keeps for slides it holds nothing of before it lets them go.
const DROP_MARKS_KEPT: usize = 256;

/// Why the canvas could not draw a slide.
#[derive(Clone, Debug)]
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
    /// A drawing thread could not read the faces of the deck it was given.
    Faces(LayoutFailure),
    /// The playback refused a position of the slide.
    Playback(PlaybackError),
    /// The drawing stopped part way: the thread drawing it panicked.
    Stopped,
    /// A host asked for pixels of a slide at a width of 0 or past [`MAX_PIXELS_SIDE`].
    BadWidth(usize),
    /// The slide has no size a raster can be made at (none, or one that is not finite).
    NoSize,
    /// The host's requests for pixels fill what a queue holds ([`crate::MAX_PIXEL_REQUESTS`],
    /// [`crate::MAX_PENDING_PIXEL_BYTES`]).
    Busy,
    /// An element drawn with edits not built yet could not be put into its slide's drawing.
    Merge(MergeError),
    /// The deck has no slide layout at this index of the master at this index.
    NoLayout(usize, usize),
    /// A picture's pixels could not be drawn in place of an element's own
    /// ([`crate::EditState::retouch`]).
    Retouch(DrawError),
    /// The drawing holds as many images as its table can name.
    ImageTable,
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
            CanvasError::Faces(e) => write!(f, "{e}"),
            CanvasError::Playback(e) => write!(f, "{e}"),
            CanvasError::Stopped => write!(f, "the drawing stopped part way"),
            CanvasError::BadWidth(w) => {
                write!(f, "a width is 1 to {MAX_PIXELS_SIDE} pixels, not {w}")
            }
            CanvasError::NoSize => write!(f, "the slide has no size to draw at"),
            CanvasError::Busy => write!(f, "too many slides wait to be drawn"),
            CanvasError::Merge(e) => write!(f, "{e}"),
            CanvasError::Retouch(e) => write!(f, "{e}"),
            CanvasError::ImageTable => write!(f, "the drawing holds as many images as it can name"),
            CanvasError::NoLayout(m, l) => {
                write!(
                    f,
                    "the deck has no slide layout {} of master {}",
                    l + 1,
                    m + 1
                )
            }
        }
    }
}

impl std::error::Error for CanvasError {}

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
    /// `base` with each element of `redrawn` as its own drawing draws it
    /// (`slideglance_render::render_composing`), keyed as the element: its items put where its
    /// group stands, and what is answered of it (its box, its edit geometry, where its words
    /// stand) read off its own drawing.
    pub(crate) fn with_elements(
        base: &DrawnSlide,
        redrawn: &[(String, Rendered)],
    ) -> Result<DrawnSlide, CanvasError> {
        let mut rendered = base.rendered.clone();
        let mut boxes = base.boxes.clone();
        for (key, drawn) in redrawn {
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
    pub(crate) fn with_image(
        base: &DrawnSlide,
        key: &str,
        image: &ImageData,
    ) -> Result<DrawnSlide, CanvasError> {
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
        Ok(DrawnSlide {
            key: base.key.clone(),
            index: base.index,
            rendered,
            fonts: base.fonts.clone(),
            boxes: base.boxes.clone(),
            edit: base.edit,
            ranges: base.ranges,
            units: base.units,
            parts: base.parts,
            bodies: base.bodies.clone(),
        })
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
    /// Whether the slide changed since it was drawn: it only stands in for the new picture.
    stale: bool,
}

/// What a screen has of a slide's picture it asked to be drawn ahead
/// ([`SlideCache::picture_ahead`]).
#[derive(Clone, Debug)]
pub enum Ahead {
    /// The picture at the size asked for.
    Drawn(TextureId),
    /// A picture of the slide at another size, or from before it changed, shown until the
    /// one asked for lands.
    Standing(TextureId),
    /// Nothing of the slide yet.
    Waiting,
    /// Why the slide could not be drawn.
    Failed(CanvasError),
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
    /// What each slide drawn since it last changed had its text drawn in, with the index it
    /// was drawn at.
    fonts: BTreeMap<String, (usize, DrawingFonts)>,
    /// Counts the changes to `fonts`, so a reader folds them again only when it moved.
    fonts_changes: u64,
    pictures: BTreeMap<(String, usize, [usize; 2]), Picture>,
    clock: u64,
    work: CacheWork,
    /// The drawing threads and what they draw.
    ahead: Drawers,
    /// How many drops there have been, the last drop of every slide and the last drop of
    /// each slide dropped alone since: a picture asked for before its slide's last drop is
    /// not taken.
    drops: u64,
    dropped_all: u64,
    dropped: BTreeMap<String, u64>,
    /// Why a slide asked for ahead could not be drawn, by key and index, with its drop.
    failed: BTreeMap<(String, usize), (u64, CanvasError)>,
    /// What a host asked to be rastered for its own screen ([`SlideCache::want_pixels`]).
    host: HostPixels,
    /// The pictures of the deck's slide layouts ([`SlideCache::layout_picture`]).
    layouts: LayoutPictures,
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
    /// Decodes every picture from now on into `images`, shared with the caches of the app's
    /// other windows, in place of the cache's own ([`IMAGE_BUDGET`] each).
    ///
    /// [`IMAGE_BUDGET`]: crate::IMAGE_BUDGET
    pub fn share_images(&mut self, images: Arc<ImageCache>) {
        self.ahead.share_images(images);
    }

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
            && (kept.drawn.units || !options.text_units)
            && (kept.drawn.parts || !options.graphic_parts)
        {
            kept.used = self.clock;
            return Ok(Arc::clone(&kept.drawn));
        }
        let drawn = Arc::new(draw_slide(deck, index, options)?);
        self.work.drawn += 1;
        self.sizes.insert(slide.key.clone(), (index, drawn.size()));
        self.note_fonts(&slide.key, index, &drawn.fonts);
        self.drawn.insert(
            slide.key.clone(),
            Kept {
                drawn: Arc::clone(&drawn),
                used: self.clock,
            },
        );
        self.release_drawings();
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
        let scale = picture_scale((w, h), scale, side);
        let size = [pixels(w * scale), pixels(h * scale)];
        self.clock += 1;
        let key = (slide.key.clone(), index, size);
        if let Some(p) = self.pictures.get_mut(&key)
            && !p.stale
        {
            p.used = self.clock;
            return Ok((p.texture.id(), p.size));
        }
        let drawn = self.drawn(deck, index, options)?;
        self.work.rastered += 1;
        let raster = slideglance_raster::render_cached(
            &drawn.rendered.list,
            drawn.rendered.faces.as_slice(),
            scale,
            Some(&self.ahead.images),
        )
        .map_err(CanvasError::Raster)?;
        let drawn_size = [raster.width() as usize, raster.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(drawn_size, raster.premultiplied());
        let name = format!("slide {} {}x{}", slide.key, drawn_size[0], drawn_size[1]);
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        let id = texture.id();
        self.pictures
            .retain(|(k, i, _), p| !(p.stale && *k == slide.key && *i == index));
        self.pictures.insert(
            key,
            Picture {
                texture,
                size: drawn_size,
                bytes: drawn_size[0] * drawn_size[1] * 4,
                used: self.clock,
                stale: false,
            },
        );
        self.release_pictures();
        Ok((id, drawn_size))
    }

    /// The picture of the slide layout at `layout` of the master at `master` of `deck`, `width`
    /// pixels wide, as the galleries of 「새 슬라이드」 and 「레이아웃」 show it ([`LayoutPictures`]),
    /// drawn with the cache's decoded pictures.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the layout is not in the deck or cannot be drawn.
    pub fn layout_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        master: usize,
        layout: usize,
        width: usize,
        options: &RenderOptions<'_>,
    ) -> Result<(TextureId, [usize; 2]), CanvasError> {
        self.layouts.picture(
            ctx,
            deck,
            (master, layout),
            width,
            options,
            &self.ahead.images,
        )
    }

    /// The kept picture of the slide layout at `layout` of the master at `master` of `deck`,
    /// `width` pixels wide, or none when it is not drawn at that size; never draws
    /// ([`LayoutPictures::kept_picture`]).
    ///
    /// # Errors
    ///
    /// [`CanvasError::NoLayout`] when the layout is not in the deck.
    pub fn kept_layout_picture(
        &mut self,
        ctx: &Context,
        deck: &Arc<Deck>,
        master: usize,
        layout: usize,
        width: usize,
    ) -> Result<Option<(TextureId, [usize; 2])>, CanvasError> {
        self.layouts
            .kept_picture(ctx, deck, (master, layout), width)
    }

    /// The pictures of the slide layouts the cache keeps.
    #[must_use]
    pub fn layouts(&self) -> &LayoutPictures {
        &self.layouts
    }

    /// Drops the pictures of the slide layouts: the galleries showing them closed.
    pub fn release_layouts(&mut self) {
        self.layouts.release();
    }

    /// The decoded pictures the cache draws with, which a drawing of its own reuses and an
    /// editor that made a picture's pixels seeds before the deck draws it
    /// ([`ImageCache::seed`]), so the frame that shows it decodes nothing.
    pub fn images(&self) -> &ImageCache {
        &self.ahead.images
    }

    /// Drops what the canvas keeps of the slides `changes` names, or of every slide.
    /// The pictures of those slides stay, out of date, to stand in for their new ones
    /// ([`SlideCache::picture_ahead`]); none of them is shown as drawn again.
    pub fn invalidate(&mut self, changes: &PartChanges) {
        self.drops += 1;
        self.host.forget(changes);
        if changes.all {
            self.drawn.clear();
            self.sizes.clear();
            if !self.fonts.is_empty() {
                self.fonts.clear();
                self.fonts_changes += 1;
            }
            self.failed.clear();
            self.dropped.clear();
            self.dropped_all = self.drops;
            for p in self.pictures.values_mut() {
                p.stale = true;
            }
        } else {
            self.drawn.retain(|key, _| !changes.contains(SLIDE, key));
            self.sizes.retain(|key, _| !changes.contains(SLIDE, key));
            let before = self.fonts.len();
            self.fonts.retain(|key, _| !changes.contains(SLIDE, key));
            if self.fonts.len() != before {
                self.fonts_changes += 1;
            }
            self.failed
                .retain(|(key, _), _| !changes.contains(SLIDE, key));
            for key in changes.keys(SLIDE) {
                self.dropped.insert(key.to_owned(), self.drops);
            }
            self.prune_dropped();
            for ((key, _, _), p) in &mut self.pictures {
                if changes.contains(SLIDE, key) {
                    p.stale = true;
                }
            }
        }
    }

    /// Lets go of the pictures larger than `bytes` but those of the slide `keep`, which the next
    /// frame that needs one draws again.
    pub fn release_larger_than(&mut self, bytes: usize, keep: &str) {
        self.pictures
            .retain(|(key, _, _), p| p.bytes <= bytes || key == keep);
    }

    /// Lets go of the drop marks of slides the canvas holds nothing of, once there are more
    /// than [`DROP_MARKS_KEPT`]: a mark only stands against a drawing asked for before the drop,
    /// and such a drawing is held, in flight or waiting. A slide edited under a key no later
    /// build uses leaves its mark behind otherwise.
    fn prune_dropped(&mut self) {
        if self.dropped.len() <= DROP_MARKS_KEPT {
            return;
        }
        let held: BTreeSet<&str> = self
            .drawn
            .keys()
            .map(String::as_str)
            .chain(self.pictures.keys().map(|(key, _, _)| key.as_str()))
            .chain(self.failed.keys().map(|(key, _)| key.as_str()))
            .chain(self.ahead.in_flight.iter().map(|job| job.key.as_str()))
            .chain(self.ahead.wanted.iter().map(|request| request.key.as_str()))
            .collect();
        self.dropped.retain(|key, _| held.contains(key.as_str()));
    }

    /// The slides the canvas keeps a drop mark of ([`SlideCache::invalidate`]).
    #[must_use]
    pub fn drop_marks(&self) -> usize {
        self.dropped.len()
    }

    /// Makes the drawing threads draw from `source` from now on, the deck of the build the
    /// screens show; `None` draws what is asked for in a still frame instead
    /// ([`SlideCache::pump`]). Set once a build, after the build's drops
    /// ([`SlideCache::invalidate`]). Where no thread runs (wasm32) no source is kept, so every
    /// reader of [`SlideCache::source`] takes the still frames' path.
    pub fn set_source(&mut self, source: Option<DrawSource>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.ahead.source = source.map(Arc::new);
        }
        #[cfg(target_arch = "wasm32")]
        drop(source);
    }

    /// The drawing threads, which also draw a show's layers ahead (`crate::played`).
    pub(crate) fn drawers(&mut self) -> &mut Drawers {
        &mut self.ahead
    }

    /// The source the drawing threads draw from.
    #[must_use]
    pub fn source(&self) -> Option<&DrawSource> {
        self.ahead.source.as_deref()
    }

    /// The size in slide px of the slide at `index` as kept, else the deck's slide size;
    /// draws nothing.
    #[must_use]
    pub fn size_ahead(&self, deck: &Deck, index: usize) -> (f64, f64) {
        deck.slides
            .get(index)
            .and_then(|slide| self.sizes.get(&slide.key))
            .filter(|(at, _)| *at == index)
            .map_or_else(|| slide_size(deck), |(_, size)| *size)
    }

    /// The picture of the slide at `index` of `deck` at `scale` device pixels a slide px, if
    /// it is drawn; else asks for it as `need` this frame and answers what stands in for it.
    /// `keep` keeps the slide's drawing beside its picture when it lands, for a canvas that
    /// answers the pointer from it. Draws nothing: [`SlideCache::pump`] does.
    pub fn picture_ahead(
        &mut self,
        ctx: &Context,
        deck: &Deck,
        index: usize,
        scale: f64,
        need: Need,
        keep: bool,
    ) -> Ahead {
        let Some(slide) = deck.slides.get(index) else {
            return Ahead::Failed(CanvasError::NoSlide(index));
        };
        let (w, h) = self.size_ahead(deck, index);
        let side = ctx.input(|i| i.max_texture_side) as f64;
        let scale = scale.min(side / w.max(h).max(1.0));
        let size = [pixels(w * scale), pixels(h * scale)];
        self.clock += 1;
        let key = (slide.key.clone(), index, size);
        if let Some(p) = self.pictures.get_mut(&key)
            && !p.stale
        {
            p.used = self.clock;
            return Ahead::Drawn(p.texture.id());
        }
        let drop = self.drop_of(&slide.key);
        if let Some((at, e)) = self.failed.get(&(slide.key.clone(), index))
            && *at == drop
        {
            return Ahead::Failed(e.clone());
        }
        self.ahead.want(Request {
            key: slide.key.clone(),
            index,
            size,
            scale,
            epoch: drop,
            keep,
            need,
        });
        // The largest picture of the slide kept stands in, an up-to-date one before any.
        let standing = self
            .pictures
            .iter_mut()
            .filter(|((k, i, _), _)| *k == slide.key && *i == index)
            .max_by_key(|(_, p)| (!p.stale, p.bytes))
            .map(|(_, p)| {
                p.used = self.clock;
                p.texture.id()
            });
        standing.map_or(Ahead::Waiting, Ahead::Standing)
    }

    /// Hands what this frame asked for ([`SlideCache::picture_ahead`]) to the drawing threads,
    /// as many as are free, most needed first, and uploads what they drew. Without a source
    /// ([`SlideCache::set_source`]), or where no thread can run, draws the most needed one
    /// here from `deck` with `options` when `still` (nothing on the screen moves), so a frame
    /// that scrolls never draws. Asks `ctx` for another frame while requests wait.
    pub fn pump(&mut self, ctx: &Context, deck: &Deck, options: &RenderOptions<'_>, still: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        for landed in self.ahead.landed(UPLOAD_PER_FRAME) {
            self.land(ctx, landed);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.ahead.waiting_to_land() {
            // The pictures that did not fit this frame's upload go up in the next.
            ctx.request_repaint();
        }
        let drawn = &self.drawn;
        let kept = |key: &str, index: usize| {
            drawn
                .get(key)
                .filter(|k| k.drawn.index == index)
                .map(|k| Arc::clone(&k.drawn))
        };
        let mut jobs = self.ahead.take_jobs(kept).into_iter();
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut refused = None;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(source) = self.ahead.source.clone() {
            while self.ahead.in_flight.len() < DRAWERS {
                let Some(job) = jobs.next() else {
                    break;
                };
                if let Err(job) = self.ahead.send(ctx, Arc::clone(&source), job) {
                    // No thread runs here: what is asked for is drawn in still frames.
                    self.ahead.source = None;
                    refused = Some(job);
                    break;
                }
            }
            if refused.is_none() {
                self.ahead.asked = jobs.len();
                if self.ahead.asked == 0 && self.ahead.in_flight.is_empty() {
                    self.draw_pixels(ctx, deck, options, still);
                }
                return;
            }
        }
        let Some(job) = refused.or_else(|| jobs.next()) else {
            self.ahead.asked = 0;
            self.draw_pixels(ctx, deck, options, still);
            return;
        };
        self.ahead.asked = jobs.len() + 1;
        if still {
            let landed = draw_job(deck, options, &self.ahead.images, job);
            self.land(ctx, landed);
            self.ahead.asked -= 1;
        }
        // What waits is asked for again by the next frame's screen.
        ctx.request_repaint();
    }

    /// Takes a slide drawn ahead and its pictures, unless the slide was dropped since they
    /// were asked for.
    fn land(&mut self, ctx: &Context, landed: Landed) {
        let Landed { job, drawn } = landed;
        if self.drop_of(&job.key) != job.epoch {
            return;
        }
        let (drawing, pictures) = match drawn {
            Ok(d) => d,
            Err(e) => {
                self.failed.insert((job.key, job.index), (job.epoch, e));
                return;
            }
        };
        // A job handed the kept drawing drew nothing.
        if !self
            .kept(&job.key, job.index)
            .is_some_and(|k| std::ptr::eq(k, &*drawing))
        {
            self.work.drawn += 1;
        }
        self.sizes
            .insert(job.key.clone(), (job.index, drawing.size()));
        self.note_fonts(&job.key, job.index, &drawing.fonts);
        self.clock += 1;
        if job.keep {
            self.drawn.insert(
                job.key.clone(),
                Kept {
                    drawn: Arc::clone(&drawing),
                    used: self.clock,
                },
            );
            self.release_drawings();
        }
        // What stood in for this slide goes once its new pictures are here.
        self.pictures
            .retain(|(k, i, _), p| !(p.stale && *k == job.key && *i == job.index));
        for (asked, image) in pictures {
            self.work.rastered += 1;
            let size = [image.size[0], image.size[1]];
            let name = format!("slide {} {}x{}", job.key, size[0], size[1]);
            let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
            self.pictures.insert(
                (job.key.clone(), job.index, asked),
                Picture {
                    texture,
                    size,
                    bytes: size[0] * size[1] * 4,
                    used: self.clock,
                    stale: false,
                },
            );
        }
        self.release_pictures();
    }

    /// Keeps what the slide `key` at `index` had its text drawn in, counting a change only
    /// when it differs from what was kept.
    fn note_fonts(&mut self, key: &str, index: usize, fonts: &DrawingFonts) {
        let same = self
            .fonts
            .get(key)
            .is_some_and(|(at, kept)| *at == index && kept == fonts);
        if !same {
            self.fonts.insert(key.to_owned(), (index, fonts.clone()));
            self.fonts_changes += 1;
        }
    }

    /// What the text of each slide of `deck` drawn since it last changed was drawn in, by the
    /// slide's index, in key order. A slide not drawn yet, or drawn at another index, is not
    /// among them.
    pub fn fonts<'a>(&'a self, deck: &'a Deck) -> impl Iterator<Item = (usize, &'a DrawingFonts)> {
        self.fonts.iter().filter_map(|(key, (index, fonts))| {
            deck.slides
                .get(*index)
                .filter(|slide| slide.key == *key)
                .map(|_| (*index, fonts))
        })
    }

    /// Drops what the canvas keeps of every slide whose text asked the faces installed on the
    /// machine, or named the deck's own faces, for one of `families` (spelled as
    /// `slideglance_font::InstalledRecord::asked` and `named` spell them), as
    /// [`SlideCache::invalidate`] drops a slide: an installed font added or removed, or a
    /// font file that arrived in the deck's folder or left it, draws again only the slides that
    /// asked for its family. A slide not drawn since it last changed has nothing kept to drop.
    pub fn invalidate_installed(&mut self, families: &BTreeSet<String>) {
        if families.is_empty() {
            return;
        }
        let touched = PartChanges::of(
            SLIDE,
            self.fonts
                .iter()
                .filter(|(_, (_, fonts))| {
                    fonts.installed.touches(families) || fonts.installed.names_any(families)
                })
                .map(|(key, _)| key.as_str()),
        );
        if !touched.is_empty() {
            self.invalidate(&touched);
        }
    }

    /// The slides of `deck` that were not drawn because their text waits for groups of the app
    /// font set that have not arrived, by index, each with those groups (`RenderError::Waiting`).
    /// A slide not asked for since it last changed, or retried since ([`SlideCache::retry_failed`]),
    /// is not among them.
    pub fn waiting<'a>(&'a self, deck: &'a Deck) -> impl Iterator<Item = (usize, &'a [String])> {
        self.failed
            .iter()
            .filter_map(move |((key, index), (_, error))| match error {
                CanvasError::Render(RenderError::Waiting(groups))
                    if deck.slides.get(*index).is_some_and(|s| s.key == *key) =>
                {
                    Some((*index, groups.as_slice()))
                }
                _ => None,
            })
    }

    /// How often [`SlideCache::fonts`] changed: equal counts answer equal lists.
    #[must_use]
    pub fn fonts_changes(&self) -> u64 {
        self.fonts_changes
    }

    /// Forgets why slides asked for ahead could not be drawn, so they are drawn again when next
    /// asked for: after the faces a slide waited for arrive. The slides being drawn now are
    /// drawn again too, since a thread may draw one without the faces that arrived: what it
    /// answers is thrown away when it lands, and the next frame asks for the slide again.
    pub fn retry_failed(&mut self) {
        let mut again: BTreeSet<String> = self.failed.keys().map(|(key, _)| key.clone()).collect();
        again.extend(self.ahead.in_flight.iter().map(|job| job.key.clone()));
        self.failed.clear();
        if again.is_empty() {
            return;
        }
        self.drops += 1;
        for key in again {
            self.dropped.insert(key, self.drops);
        }
    }

    /// Whether the drawing of slide `index` of `deck` that `options` ask for is kept, so
    /// [`SlideCache::drawn`] answers it without laying the slide out.
    #[must_use]
    pub fn holds(&self, deck: &Deck, index: usize, options: &RenderOptions<'_>) -> bool {
        let Some(slide) = deck.slides.get(index) else {
            return false;
        };
        self.drawn.get(&slide.key).is_some_and(|kept| {
            kept.drawn.index == index
                && (kept.drawn.edit || !options.edit_geometry)
                && (kept.drawn.ranges || !options.text_ranges)
                && (kept.drawn.units || !options.text_units)
                && (kept.drawn.parts || !options.graphic_parts)
        })
    }

    /// The drawing kept of the slide `key` at `index`, without drawing it.
    #[must_use]
    pub fn kept(&self, key: &str, index: usize) -> Option<&DrawnSlide> {
        self.drawn
            .get(key)
            .map(|k| k.drawn.as_ref())
            .filter(|d| d.index == index)
    }

    /// The drop a picture of the slide `key` asked for now is drawn after.
    fn drop_of(&self, key: &str) -> u64 {
        self.dropped
            .get(key)
            .copied()
            .unwrap_or(0)
            .max(self.dropped_all)
    }

    /// The pictures asked for ahead and not yet handed over, and the slides and played
    /// layers being drawn: before a frame's pump the pictures it asked for, after it the slides
    /// the last frame asked for that were neither drawn nor in flight.
    #[must_use]
    pub fn ahead_count(&self) -> (usize, usize) {
        let waiting = match self.ahead.wanted.is_empty() {
            true => self.ahead.asked,
            false => self.ahead.wanted.len(),
        };
        (
            waiting,
            self.ahead.in_flight.len() + self.ahead.layers_in_flight.len(),
        )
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

    /// Asks for the pixels of the slide at `index` of `deck`, `width` pixels wide (its height
    /// follows the slide's), for a host that draws them itself; `token` names the request in its
    /// answer ([`SlideCache::take_pixels`]). The lower `priority` is drawn first, the older of
    /// two alike first; [`SlideCache::pump`] draws one in a frame nothing else asks to draw.
    ///
    /// # Errors
    ///
    /// [`CanvasError::NoSlide`] when the deck has no such slide, [`CanvasError::BadWidth`] for a
    /// width of 0 or past [`MAX_PIXELS_SIDE`], [`CanvasError::NoSize`] for a slide with no
    /// finite size, [`CanvasError::Busy`] when the queue is full. A slide whose shape would make
    /// the raster longer than [`MAX_PIXELS_SIDE`] or larger than [`crate::MAX_PIXELS_AREA`] is drawn at
    /// the largest scale that fits, its ratio kept: the answer's size says what was drawn.
    pub fn want_pixels(
        &mut self,
        deck: &Deck,
        index: usize,
        width: usize,
        priority: i32,
        token: u64,
    ) -> Result<(), CanvasError> {
        let slide = deck.slides.get(index).ok_or(CanvasError::NoSlide(index))?;
        let (w, h) = self.size_ahead(deck, index);
        let (size, scale) = pixel_size(w, h, width)?;
        self.clock += 1;
        self.host.want(
            Wanted {
                token,
                key: slide.key.clone(),
                index,
                size,
                scale,
                priority,
                order: 0,
            },
            self.clock,
        )
    }

    /// Drops the request `token` that has not been answered; whether there was one.
    pub fn cancel_pixels(&mut self, token: u64) -> bool {
        self.host.cancel(token)
    }

    /// The pixels asked for and drawn since the last call, each with its request's token, and
    /// why a slide could not be drawn.
    pub fn take_pixels(&mut self) -> Vec<(u64, Answer)> {
        self.host.take()
    }

    /// How many requests for pixels wait to be drawn.
    #[must_use]
    pub fn pixels_waiting(&self) -> usize {
        self.host.waiting()
    }

    /// The sets of pixels kept for a host and their bytes.
    #[must_use]
    pub fn pixels_kept(&self) -> (usize, usize) {
        (self.host.kept(), self.host.bytes())
    }

    /// Draws the request for pixels next in line, in a frame that is still, and asks for another
    /// frame while requests wait.
    fn draw_pixels(
        &mut self,
        ctx: &Context,
        deck: &Deck,
        options: &RenderOptions<'_>,
        still: bool,
    ) {
        // A slide that waits for faces that have not arrived is left until they do
        // ([`SlideCache::retry_failed`]), as the screens' pictures of it are.
        let failed = &self.failed;
        let blocked = |w: &Wanted| failed.contains_key(&(w.key.clone(), w.index));
        let Some(next) = self.host.next(blocked).cloned() else {
            return;
        };
        ctx.request_repaint();
        if !still {
            return;
        }
        let kept = self
            .drawn
            .get(&next.key)
            .filter(|k| k.drawn.index == next.index)
            .map(|k| Arc::clone(&k.drawn));
        let drew = kept.is_none();
        let job = Job {
            key: next.key.clone(),
            index: next.index,
            epoch: self.drop_of(&next.key),
            keep: false,
            sizes: vec![(next.size, next.scale)],
            drawn: kept,
        };
        let Landed { job, drawn } = draw_job(deck, options, &self.ahead.images, job);
        self.clock += 1;
        let answer: Answer = drawn.and_then(|(drawing, mut pictures)| {
            if drew {
                self.work.drawn += 1;
            }
            self.sizes
                .insert(job.key.clone(), (job.index, drawing.size()));
            self.note_fonts(&job.key, job.index, &drawing.fonts);
            let (_, image) = pictures.pop().ok_or(CanvasError::Stopped)?;
            self.work.rastered += 1;
            Ok(Arc::new(Pixels::from_premultiplied(&image)))
        });
        if let Err(CanvasError::Render(RenderError::Waiting(_))) = &answer {
            // Kept in the queue: drawn again once the faces arrive.
            self.failed.insert(
                (next.key.clone(), next.index),
                (
                    self.drop_of(&next.key),
                    answer.clone().err().unwrap_or(CanvasError::Stopped),
                ),
            );
            return;
        }
        self.host
            .deliver(&next.key, next.index, next.size, answer, self.clock);
        self.release_pictures();
    }

    /// Releases the drawings used longest ago past [`DRAWN_LIMIT`].
    fn release_drawings(&mut self) {
        while self.drawn.len() > DRAWN_LIMIT {
            let Some(oldest) = oldest(self.drawn.iter().map(|(k, v)| (k, v.used))) else {
                break;
            };
            self.drawn.remove(&oldest);
        }
    }

    /// Releases the pictures and the pixels kept for a host used longest ago until the rest fit
    /// the budget. The one used last is kept whatever its size, since a screen is drawing it.
    fn release_pictures(&mut self) {
        let mut held: usize =
            self.pictures.values().map(|p| p.bytes).sum::<usize>() + self.host.bytes();
        while held > PICTURE_BUDGET && self.pictures.len() + self.host.kept() > 1 {
            let picture = oldest(self.pictures.iter().map(|(k, v)| (k, v.used)));
            let pixels = self.host.oldest();
            let older_pixels = match (&picture, &pixels) {
                (Some(key), Some((_, used))) => {
                    self.pictures.get(key).is_none_or(|p| *used < p.used)
                }
                (None, Some(_)) => true,
                _ => false,
            };
            if older_pixels {
                if let Some((key, _)) = pixels {
                    held -= self.host.release(&key);
                }
            } else if let Some(p) = picture.and_then(|key| self.pictures.remove(&key)) {
                held -= p.bytes;
            } else {
                break;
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

/// The scale a slide of `size` slide px is drawn at for a picture asked at `scale` device
/// pixels a slide px: that scale, or the largest whose picture fits a texture of `side`
/// pixels a side.
pub(crate) fn picture_scale(size: (f64, f64), scale: f64, side: f64) -> f64 {
    scale.min(side / size.0.max(size.1).max(1.0))
}

/// A length in device pixels as the raster backend rounds it: to the nearest, at least one.
pub(crate) fn pixels(v: f64) -> usize {
    v.round().max(1.0) as usize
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
    let slide = deck.slides.get(index).ok_or(CanvasError::NoSlide(index))?;
    let options = RenderOptions {
        text_geometry: true,
        ..*options
    };
    let (rendered, fonts) = DrawingFonts::recording(|| render_slide(deck, index, &options));
    let rendered = rendered.map_err(CanvasError::Render)?;
    let boxes = element_boxes(&rendered.list, rendered.faces.as_slice())
        .map_err(|e| CanvasError::MissingFace(e.0))?;
    let bodies = bodies_of(&rendered, options.edit_geometry);
    Ok(DrawnSlide {
        key: slide.key.clone(),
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
