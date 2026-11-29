//! The slide drawn with the edits of words not built yet: the composition an input method
//! holds, and the edits handed to the owner of the deck whose build has not come back
//! (`docs/design/viewer.md`, 「입력기 조합」).
//!
//! The drawing is the slide's own with each element whose words have such edits drawn again
//! alone (`slideglance_render::render_composing`) and put where its group stands
//! (`typecore_render::merge::put_element`); every answer edit mode reads (the caret, the
//! composition's underline, a press, a move) comes from it. Its picture is the slide's picture
//! with the pixels of the box those elements reach, before and after the edits, rastered
//! again from it on the same pixel grid, and laid over the picture: the box holds the
//! background and every element drawn there, so the words before the edits do not show
//! through.
//!
//! One composition event: one body laid out, one element drawn and outlined, the slide's
//! drawing list copied with the element put in it (a walk over the slide's items, none of them
//! drawn or outlined again), and the pixels the key changed rastered again. Drawn with the
//! options edit mode passes (`DeckFonts::edit_options`), the body is laid out through the font
//! chain's memo: only the lines the key changed are laid out and only their runs measured, the
//! rest read from the drawing before. The first event rasters the box the element reaches (no
//! larger than what is shown) from the items that reach it; an event after it, on the same box,
//! rasters only the rows from the box's top to the last row where its drawing differs from the
//! one the box's texture holds, with the items that can draw in the rows it changed, and lays
//! those rows over the texture ([`band`]). The deck, the session and every other slide are not
//! touched.
//!
//! A picture retouched by its owner ([`EditState::retouch`]: the pixels a drag of its
//! corrections shows) is drawn the same way: the slide's drawing with that element's pictures
//! drawn from the owner's pixels ([`DrawnSlide::with_image`]), and the box the element reaches
//! rastered again and laid over the picture. One drag value: one copy of the shown slide's
//! drawing, one raster of that box, one texture upload; the deck and the session are not
//! touched. The box is rastered with an image cache of its own ([`RETOUCH_IMAGE_BYTES`]), so
//! the pixels of the drag's steps, each new, take nothing from the cache of the deck's pictures.
//!
//! Bound: one drawing and one picture of a box (its texture, no pixels kept besides), for the
//! slide shown, and while a picture is retouched the images its box drew, at most
//! [`RETOUCH_IMAGE_BYTES`]; all are dropped when no edit is left. The texture is rastered whole again when
//! the slide is drawn again (a build landed, its faces changed), or the box, the picture's size
//! or its scale change.

use std::ops::Range;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::thread::Builder;

use egui::{Context, Rect, TextureHandle, TextureOptions, pos2};
use slideglance_draw::{Affine, DisplayList, NodeKey, Rect as SlideRect};
use slideglance_model::deck::Deck;
use slideglance_raster::ImageCache;
use slideglance_render::{Composed, Composing, RenderOptions, render_composing};
use typecore_text::editing::{TextPos, TextSpan};

use self::band::{Change, changed, items_within};
use crate::drawn::DrawnSlide;
use crate::edit::{EditState, Retouched};
use crate::layer_pixels::{PixelBox, box_bytes, items_reaching, reach_of_key};
use typecore_canvas::error::CanvasError;
use typecore_canvas::place::SlideLayout;

/// The edits of one element's words drawn before they are built: the element, its table
/// cell, and each edit's range and text in order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wanted {
    pub key: NodeKey,
    pub cell: Option<(usize, usize)>,
    pub edits: Vec<(TextSpan, String)>,
}

/// What [`ComposedSlide`] has done since it was made, counted: the elements it drew again
/// alone, the targets it rastered (a whole box, or the rows of one a key changed) and their
/// pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComposeWork {
    pub composed: u64,
    pub rastered: u64,
    pub pixels: u64,
}

/// The bytes of decoded pictures the box of a retouched picture is rastered with: the
/// retouched pixels of a step and the pictures under and over it.
pub const RETOUCH_IMAGE_BYTES: usize = 64 << 20;

/// The slide shown drawn with its edits not built yet, and its picture.
#[derive(Default)]
pub(crate) struct ComposedSlide {
    made: Option<Made>,
    work: ComposeWork,
    /// The images the box of a retouched picture was rastered with, while one is retouched.
    retouch_images: Option<ImageCache>,
}

/// Lets go of `images`, the decoded pictures of a retouch that ended: freed off the frame on the
/// desktop, since freeing their pixels costs the frame that ends the retouch several
/// milliseconds (6 ms for those of a 2000 by 1500 picture, measured); at once in the browser,
/// which runs no thread.
fn release(images: ImageCache) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // A thread the system does not give drops the pictures here, with its closure.
        let _freed_apart = Builder::new()
            .name("slideglance-retouch-release".to_owned())
            .spawn(move || drop(images))
            .is_ok();
    }
    #[cfg(target_arch = "wasm32")]
    drop(images);
}

/// Whether two retouches are the same element drawn from the same pixels.
fn same_retouch(a: Option<&Retouched>, b: Option<&Retouched>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.key == b.key && Arc::ptr_eq(&a.image.bytes, &b.image.bytes),
        _ => false,
    }
}

/// One drawing made, with what it was made from.
struct Made {
    base: Arc<DrawnSlide>,
    wanted: Vec<Wanted>,
    retouch: Option<Retouched>,
    drawn: Arc<DrawnSlide>,
    /// The box, in slide px, the redrawn elements reach before and after their edits.
    reach: Option<SlideRect>,
    picture: Option<Laid>,
}

/// The pixels of the box laid over the slide's picture.
struct Laid {
    scale: f64,
    size: [usize; 2],
    target: PixelBox,
    texture: TextureHandle,
    /// The drawing whose pixels the texture holds.
    of: Arc<DrawnSlide>,
}

/// The edits `edit` draws over the slide: those handed out and not settled, then the
/// composition, gathered by the words they edit, each element's in order.
pub(crate) fn wanted(edit: &EditState) -> Vec<Wanted> {
    let mut out: Vec<Wanted> = Vec::new();
    let mut add = |key: &NodeKey, cell: Option<(usize, usize)>, range: TextSpan, text: &str| {
        let edit = (range, text.to_owned());
        match out.iter_mut().find(|w| &w.key == key && w.cell == cell) {
            Some(w) => w.edits.push(edit),
            None => out.push(Wanted {
                key: key.clone(),
                cell,
                edits: vec![edit],
            }),
        }
    };
    for e in edit.unsettled() {
        add(&e.key, e.cell, e.range, &e.text);
    }
    if let Some(words) = &edit.editing
        && let Some(composition) = &words.composition
    {
        add(&words.key, words.cell, words.selection(), &composition.text);
    }
    // A bare shape's words are drawn composed, with no edits, until its build states them.
    if let Some(words) = &edit.editing
        && words.bare
        && !out
            .iter()
            .any(|w| w.key == words.key && w.cell == words.cell)
    {
        out.push(Wanted {
            key: words.key.clone(),
            cell: words.cell,
            edits: Vec::new(),
        });
    }
    out
}

/// The range a composition of `text` standing at `start` covers once it is written there,
/// and its clause being converted (`active`, character offsets into `text`).
pub(crate) fn composition_range(
    start: TextPos,
    text: &str,
    active: Option<&Range<usize>>,
) -> (TextSpan, Option<TextSpan>) {
    let at = |offset: usize| TextPos::new(start.paragraph, start.offset + offset);
    let range = TextSpan::between(at(0), at(text.chars().count()));
    let active = active.map(|a| TextSpan::between(at(a.start), at(a.end)));
    (range, active)
}

impl ComposedSlide {
    /// What has been done since the canvas was made.
    pub(crate) fn work(&self) -> ComposeWork {
        self.work
    }

    /// The slide `base` (the slide at `index` of `deck`, drawn with `options`) with the edits
    /// `wanted`: the one kept when it was made from the same drawing and edits, else drawn
    /// now; `base` itself for no edits. An element whose text the build fits (`layout`, the
    /// slide's layout from the same build, [`SlideLayout::refits`]) has its text fitted again
    /// as the build fits it.
    pub(crate) fn drawn(
        &mut self,
        deck: &Deck,
        index: usize,
        base: &Arc<DrawnSlide>,
        options: &RenderOptions<'_>,
        (wanted, layout, retouch): (Vec<Wanted>, Option<&SlideLayout>, Option<&Retouched>),
    ) -> Result<Arc<DrawnSlide>, CanvasError> {
        if retouch.is_none()
            && let Some(images) = self.retouch_images.take()
        {
            release(images);
        }
        if wanted.is_empty() && retouch.is_none() {
            self.made = None;
            return Ok(Arc::clone(base));
        }
        if let Some(made) = &self.made
            && Arc::ptr_eq(&made.base, base)
            && made.wanted == wanted
            && same_retouch(made.retouch.as_ref(), retouch)
        {
            return Ok(Arc::clone(&made.drawn));
        }
        let options = RenderOptions {
            text_geometry: true,
            ..*options
        };
        let mut redrawn = Vec::with_capacity(wanted.len());
        for w in &wanted {
            let edits: Vec<Composed<'_>> = w
                .edits
                .iter()
                .map(|(range, text)| Composed {
                    range: *range,
                    text: text.as_str(),
                })
                .collect();
            let composing = Composing {
                key: w.key.as_str(),
                cell: w.cell,
                edits: &edits,
                refit: layout.is_some_and(|l| l.refits(&w.key)),
            };
            self.work.composed += 1;
            if let Some(drawn) =
                render_composing(deck, index, &composing, &options).map_err(CanvasError::Render)?
            {
                redrawn.push((w.key.as_str().to_owned(), drawn));
            }
        }
        let mut drawn = DrawnSlide::with_elements(base, &redrawn)?;
        if let Some(r) = retouch {
            drawn = DrawnSlide::with_image(&drawn, r.key.as_str(), &r.image)?;
        }
        let drawn = Arc::new(drawn);
        let retouched = retouch.map(|r| r.key.as_str().to_owned());
        let reach = redrawn
            .iter()
            .map(|(key, _)| key.as_str())
            .chain(retouched.as_deref())
            .flat_map(|key| {
                [
                    reach_of_key(&base.list().items, key),
                    reach_of_key(&drawn.list().items, key),
                ]
            })
            .flatten()
            .reduce(SlideRect::union);
        // The box's texture stays over the same drawing of the slide, to be drawn again where
        // this drawing differs from it. Over another (a build landed) it is rastered whole: the
        // drawings name their faces by family, which a build can read from other files.
        let picture = self
            .made
            .take()
            .filter(|m| Arc::ptr_eq(&m.base, base))
            .and_then(|m| m.picture);
        self.made = Some(Made {
            base: Arc::clone(base),
            wanted,
            retouch: retouch.cloned(),
            drawn: Arc::clone(&drawn),
            reach,
            picture,
        });
        Ok(drawn)
    }

    /// The pixels of the slide's picture, `size` pixels drawn at `scale` device pixels a slide
    /// px, that the edits change, rastered again over the part of the slide `shown` (slide px)
    /// and uploaded to `ctx`: the texture and where it lies in the picture, from 0 to 1 across
    /// and down. `None` without edits, or where they change nothing shown.
    pub(crate) fn picture(
        &mut self,
        ctx: &Context,
        (scale, size): (f64, [usize; 2]),
        shown: SlideRect,
        images: &ImageCache,
    ) -> Result<Option<(TextureHandle, Rect)>, CanvasError> {
        let Some(made) = self.made.as_mut() else {
            return Ok(None);
        };
        let images = match made.retouch {
            Some(_) => &*self
                .retouch_images
                .get_or_insert_with(|| ImageCache::new(RETOUCH_IMAGE_BYTES)),
            None => images,
        };
        let Some(reach) = made.reach.and_then(|r| intersect(r, shown)) else {
            made.picture = None;
            return Ok(None);
        };
        let target = device_box(reach, scale, size);
        let Some(target) = target else {
            made.picture = None;
            return Ok(None);
        };
        // Another retouch's pixels are another image of the drawing's table, which the band
        // reads as a change of the whole box.
        let kept = made
            .picture
            .as_mut()
            .filter(|p| p.scale == scale && p.size == size && p.target == target);
        // A texture of the same box drawn from another drawing is drawn again where the two
        // drawings differ: the rows from the top of what changed to its bottom.
        let rows = kept
            .as_ref()
            .map(|p| match Arc::ptr_eq(&p.of, &made.drawn) {
                true => Change::Same,
                false => changed(p.of.list(), made.drawn.list()),
            });
        let texture = match (kept, rows) {
            (Some(p), Some(Change::Same)) => {
                p.of = Arc::clone(&made.drawn);
                p.texture.clone()
            }
            (Some(p), Some(Change::Within(r))) => {
                if let Some(rows) = device_rows(r, scale, target) {
                    // The target rastered runs from the box's top to the last row changed.
                    let (start, end) = (rows.start, rows.end);
                    let image =
                        raster_rows(made.drawn.list(), &made.drawn, scale, target, rows, images)?;
                    self.work.rastered += 1;
                    self.work.pixels += ((target[2] - target[0]) * end) as u64;
                    p.texture
                        .set_partial([0, start], image, TextureOptions::LINEAR);
                }
                p.of = Arc::clone(&made.drawn);
                p.texture.clone()
            }
            _ => {
                let image = raster_box(made.drawn.list(), &made.drawn, scale, target, images)?;
                self.work.rastered += 1;
                self.work.pixels += (box_bytes(target) / 4) as u64;
                let name = format!("composed {} {:?}", made.drawn.key, target);
                let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
                made.picture = Some(Laid {
                    scale,
                    size,
                    target,
                    texture: texture.clone(),
                    of: Arc::clone(&made.drawn),
                });
                texture
            }
        };
        let (fw, fh) = (size[0] as f32, size[1] as f32);
        let place = Rect::from_min_max(
            pos2(target[0] as f32 / fw, target[1] as f32 / fh),
            pos2(target[2] as f32 / fw, target[3] as f32 / fh),
        );
        Ok(Some((texture, place)))
    }
}

/// The device pixels of a picture of `size` pixels at `scale` that `r` (slide px) covers, with
/// two pixels for the edges' smoothing; `None` for none.
fn device_box(r: SlideRect, scale: f64, size: [usize; 2]) -> Option<PixelBox> {
    let edge = |v: f64, limit: usize| (v.max(0.0) as usize).min(limit);
    let x0 = edge((r.x * scale).floor() - 2.0, size[0]);
    let y0 = edge((r.y * scale).floor() - 2.0, size[1]);
    let x1 = edge((r.right() * scale).ceil() + 2.0, size[0]);
    let y1 = edge((r.bottom() * scale).ceil() + 2.0, size[1]);
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
}

/// The rows of `target` (from its top) that `r` (slide px) reaches at `scale`, with two pixels
/// for the edges' smoothing; `None` for none.
fn device_rows(r: SlideRect, scale: f64, target: PixelBox) -> Option<Range<usize>> {
    let row = |v: f64| (v.max(0.0) as usize).clamp(target[1], target[3]) - target[1];
    let rows = row((r.y * scale).floor() - 2.0)..row((r.bottom() * scale).ceil() + 2.0);
    (!rows.is_empty()).then_some(rows)
}

/// The rows `rows` of [`raster_box`]'s pixels of `target`, byte for byte: the box's own
/// transform into a target of its width cut at the last row, with only the items that can draw
/// in those rows ([`items_within`]).
fn raster_rows(
    list: &DisplayList,
    drawn: &DrawnSlide,
    scale: f64,
    target: PixelBox,
    rows: Range<usize>,
    images: &ImageCache,
) -> Result<egui::ColorImage, CanvasError> {
    let w = target[2] - target[0];
    let at = Affine::translate(-(target[0] as f64), -(target[1] as f64))
        .then(Affine::scale(scale, scale));
    let inside = SlideRect::new(
        target[0] as f64 / scale,
        (target[1] + rows.start) as f64 / scale,
        w as f64 / scale,
        (rows.end - rows.start) as f64 / scale,
    );
    let items = items_within(&list.items, inside);
    let raster = slideglance_raster::render_items_cached(
        list,
        drawn.rendered.faces.as_slice(),
        &items,
        at,
        u32::try_from(w).unwrap_or(u32::MAX),
        u32::try_from(rows.end).unwrap_or(u32::MAX),
        Some(images),
    )
    .map_err(CanvasError::Raster)?;
    let from = rows.start * w * 4;
    Ok(egui::ColorImage::from_rgba_premultiplied(
        [w, rows.end - rows.start],
        &raster.premultiplied()[from..],
    ))
}

/// The pixels of `target`, a box of the slide's picture at `scale`, of the slide drawn as
/// `list` (the drawing's own, with its faces), on the picture's pixel grid.
fn raster_box(
    list: &DisplayList,
    drawn: &DrawnSlide,
    scale: f64,
    target: PixelBox,
    images: &ImageCache,
) -> Result<egui::ColorImage, CanvasError> {
    let (w, h) = (target[2] - target[0], target[3] - target[1]);
    let at = Affine::translate(-(target[0] as f64), -(target[1] as f64))
        .then(Affine::scale(scale, scale));
    // Only the slide's items that can draw in the box are drawn: the rest leave it as it is.
    let inside = SlideRect::new(
        target[0] as f64 / scale,
        target[1] as f64 / scale,
        w as f64 / scale,
        h as f64 / scale,
    );
    let items = items_reaching(&list.items, inside);
    let raster = slideglance_raster::render_items_cached(
        list,
        drawn.rendered.faces.as_slice(),
        &items,
        at,
        u32::try_from(w).unwrap_or(u32::MAX),
        u32::try_from(h).unwrap_or(u32::MAX),
        Some(images),
    )
    .map_err(CanvasError::Raster)?;
    let size = [raster.width() as usize, raster.height() as usize];
    Ok(egui::ColorImage::from_rgba_premultiplied(
        size,
        raster.premultiplied(),
    ))
}

fn intersect(a: SlideRect, b: SlideRect) -> Option<SlideRect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (x1 > x0 && y1 > y0).then(|| SlideRect::new(x0, y0, x1 - x0, y1 - y0))
}

mod band;
#[cfg(test)]
mod memo_tests;
#[cfg(test)]
mod retouch_tests;
#[cfg(test)]
mod tests;
