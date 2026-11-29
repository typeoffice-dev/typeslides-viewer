//! The pixels of a played layer: the box of device pixels its items can reach, which bounds the
//! target they are rasterised into, the cut of what they cover, an element folded onto the pixels
//! a layer holds, and the upload of a cut as a texture.
//!
//! Bound: a raster target is the reach of its items, never past the place's target: a filter's
//! reach is its region, past which it draws nothing.

use egui::{ColorImage, Context, Rect, TextureHandle, TextureOptions, pos2};
use slideglance_draw::{Affine, DisplayList, Item, Rect as SlideRect};
use slideglance_font::FontFace;
use std::sync::Arc;

use typecore_canvas::error::CanvasError;

/// Pixels of a place's target, premultiplied RGBA: the box of `size` pixels whose top left
/// corner stands `at` pixels into the target.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pixels {
    pub at: [usize; 2],
    pub size: [usize; 2],
    pub data: Vec<u8>,
}

impl Pixels {
    pub(crate) fn bytes(&self) -> usize {
        self.data.len()
    }
}

/// A box of a target's device pixels: left, top, right and bottom, the last two past it.
pub(crate) type PixelBox = [usize; 4];

/// The bytes a raster target of `b` takes.
pub(crate) fn box_bytes(b: PixelBox) -> usize {
    (b[2] - b[0]) * (b[3] - b[1]) * 4
}

/// What an item can draw: nothing, or inside a box of slide px.
enum Reach {
    Nothing,
    Inside(SlideRect),
}

impl Reach {
    fn join(self, other: Reach) -> Reach {
        match (self, other) {
            (Reach::Nothing, r) | (r, Reach::Nothing) => r,
            (Reach::Inside(a), Reach::Inside(b)) => Reach::Inside(a.union(b)),
        }
    }
}

/// The device pixels of a target of `size` at `scale` pixels a slide px that `items` can draw
/// into, with two pixels for the edges' smoothing; `None` when they draw nothing.
pub(crate) fn reach(items: &[Item], scale: f64, size: [u32; 2]) -> Option<PixelBox> {
    let reach = items.iter().fold(Reach::Nothing, |r, item| {
        r.join(reach_of(item, Affine::IDENTITY))
    });
    let (w, h) = (size[0] as usize, size[1] as usize);
    match reach {
        Reach::Nothing => None,
        Reach::Inside(r) => {
            let edge = |v: f64, limit: usize| (v.max(0.0) as usize).min(limit);
            let x0 = edge((r.x * scale).floor() - 2.0, w);
            let y0 = edge((r.y * scale).floor() - 2.0, h);
            let x1 = edge((r.right() * scale).ceil() + 2.0, w);
            let y1 = edge((r.bottom() * scale).ceil() + 2.0, h);
            (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
        }
    }
}

/// What `item` can draw in slide px, `at` mapping its space to the slide's; `None` for
/// nothing.
pub(crate) fn item_reach(item: &Item, at: Affine) -> Option<SlideRect> {
    match reach_of(item, at) {
        Reach::Inside(r) => Some(r),
        Reach::Nothing => None,
    }
}

/// What `item` can draw in slide px, `at` mapping its space to the slide's.
fn reach_of(item: &Item, at: Affine) -> Reach {
    match item {
        Item::Path(p) => {
            let b = p.path.control_bounds();
            // A stroke reaches half its width out, a mitred corner its miter limit times that.
            let out = p
                .stroke
                .as_ref()
                .map_or(0.0, |s| s.width() * s.miter_limit().max(1.0) / 2.0);
            Reach::Inside(at.covering(inflate(b, out)))
        }
        Item::Glyphs(run) => {
            let em = run.size();
            let o = run.origin();
            let (mut x0, mut x1, mut y0, mut y1) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for g in run.glyphs() {
                x0 = x0.min(g.x);
                x1 = x1.max(g.x + g.advance.max(0.0));
                y0 = y0.min(g.y);
                y1 = y1.max(g.y);
            }
            // A glyph stands within two ems of its origin, turned or not.
            let out = 2.0 * em
                + run
                    .stroke
                    .as_ref()
                    .map_or(0.0, |s| s.width() * s.miter_limit().max(1.0) / 2.0);
            let b = SlideRect::new(o.x + x0, o.y + y0, x1 - x0, y1 - y0);
            Reach::Inside(at.covering(inflate(b, out)))
        }
        Item::Picture(p) => Reach::Inside(at.covering(p.dest())),
        // A warp draws only into the box its cells cover.
        Item::Warp(w) => w
            .bounds()
            .map_or(Reach::Nothing, |b| Reach::Inside(at.covering(b))),
        Item::Group(g) => {
            let here = at.then(g.transform);
            // A filter draws nothing past its region, however far its blur or offset reaches.
            let inside = match &g.filter {
                Some(filter) => Reach::Inside(here.covering(filter.region())),
                None => g
                    .items
                    .iter()
                    .fold(Reach::Nothing, |r, i| r.join(reach_of(i, here))),
            };
            match (inside, &g.clip) {
                (Reach::Inside(r), Some(clip)) => {
                    let c = here.covering(clip.path.control_bounds());
                    match intersect(r, c) {
                        Some(r) => Reach::Inside(r),
                        None => Reach::Nothing,
                    }
                }
                (r, _) => r,
            }
        }
    }
}

/// What the group keyed `key` among `items` (at any depth, each group's transform taken in)
/// can draw, in slide px; `None` when no group is so keyed or it draws nothing.
pub(crate) fn reach_of_key(items: &[Item], key: &str) -> Option<SlideRect> {
    fn find(items: &[Item], key: &str, at: Affine) -> Option<Reach> {
        items.iter().find_map(|item| match item {
            Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == key) => {
                Some(reach_of(item, at))
            }
            Item::Group(g) => find(&g.items, key, at.then(g.transform)),
            _ => None,
        })
    }
    match find(items, key, Affine::IDENTITY)? {
        Reach::Inside(r) => Some(r),
        Reach::Nothing => None,
    }
}

/// The items of `items` that can draw inside `r` (slide px), in order: the others leave every
/// pixel there as it is, so drawing these alone gives the same pixels there.
pub(crate) fn items_reaching(items: &[Item], r: SlideRect) -> Vec<Item> {
    items
        .iter()
        .filter(|item| match reach_of(item, Affine::IDENTITY) {
            Reach::Inside(b) => intersect(b, r).is_some(),
            Reach::Nothing => false,
        })
        .cloned()
        .collect()
}

fn inflate(r: SlideRect, by: f64) -> SlideRect {
    SlideRect::new(r.x - by, r.y - by, r.width + 2.0 * by, r.height + 2.0 * by)
}

fn intersect(a: SlideRect, b: SlideRect) -> Option<SlideRect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (x1 > x0 && y1 > y0).then(|| SlideRect::new(x0, y0, x1 - x0, y1 - y0))
}

/// `items` of `list` rasterised at `scale` into the box `target` of the place's target, cut to
/// the pixels they cover; `None` when they cover none.
pub(crate) fn draw(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    items: &[Item],
    scale: f64,
    target: PixelBox,
) -> Result<Option<Pixels>, CanvasError> {
    let (w, h) = (target[2] - target[0], target[3] - target[1]);
    let at = Affine::translate(-(target[0] as f64), -(target[1] as f64))
        .then(Affine::scale(scale, scale));
    let raster = slideglance_raster::render_items(
        list,
        faces,
        items,
        at,
        u32::try_from(w).unwrap_or(u32::MAX),
        u32::try_from(h).unwrap_or(u32::MAX),
    )
    .map_err(CanvasError::Raster)?;
    let (rw, rh) = (raster.width() as usize, raster.height() as usize);
    let pixels = raster.premultiplied();
    let Some((x0, y0, x1, y1)) = covered(pixels, rw, rh) else {
        return Ok(None);
    };
    let (cw, ch) = (x1 - x0, y1 - y0);
    let mut data = Vec::with_capacity(cw * ch * 4);
    for y in y0..y1 {
        let row = (y * rw + x0) * 4;
        data.extend_from_slice(&pixels[row..row + cw * 4]);
    }
    Ok(Some(Pixels {
        at: [target[0] + x0, target[1] + y0],
        size: [cw, ch],
        data,
    }))
}

/// `top` drawn over `base` by the source-over rule, into the box holding both.
pub(crate) fn over(base: &Pixels, top: &Pixels) -> Pixels {
    let x0 = base.at[0].min(top.at[0]);
    let y0 = base.at[1].min(top.at[1]);
    let x1 = (base.at[0] + base.size[0]).max(top.at[0] + top.size[0]);
    let y1 = (base.at[1] + base.size[1]).max(top.at[1] + top.size[1]);
    let (w, h) = (x1 - x0, y1 - y0);
    let mut data = vec![0u8; w * h * 4];
    for y in 0..base.size[1] {
        let from = y * base.size[0] * 4;
        let to = ((base.at[1] - y0 + y) * w + (base.at[0] - x0)) * 4;
        data[to..to + base.size[0] * 4].copy_from_slice(&base.data[from..from + base.size[0] * 4]);
    }
    for y in 0..top.size[1] {
        for x in 0..top.size[0] {
            let s = (y * top.size[0] + x) * 4;
            let d = ((top.at[1] - y0 + y) * w + (top.at[0] - x0 + x)) * 4;
            let keep = 255 - u16::from(top.data[s + 3]);
            for c in 0..4 {
                let under = (u16::from(data[d + c]) * keep + 127) / 255;
                data[d + c] = (u16::from(top.data[s + c]) + under).min(255) as u8;
            }
        }
    }
    Pixels {
        at: [x0, y0],
        size: [w, h],
        data,
    }
}

/// `pixels` uploaded to `ctx` as the texture `name`, with where they stand in a target of
/// `size` pixels, from 0 to 1 across and down.
pub(crate) fn upload(
    ctx: &Context,
    pixels: &Pixels,
    size: [u32; 2],
    name: String,
) -> (TextureHandle, Rect) {
    upload_image(ctx, image_of(pixels), pixels, size, name)
}

/// The picture of `pixels`, as a texture takes it.
pub(crate) fn image_of(pixels: &Pixels) -> ColorImage {
    ColorImage::from_rgba_premultiplied(pixels.size, &pixels.data)
}

/// [`upload`], from `image`, the picture of `pixels` made already ([`image_of`]).
pub(crate) fn upload_image(
    ctx: &Context,
    image: ColorImage,
    pixels: &Pixels,
    size: [u32; 2],
    name: String,
) -> (TextureHandle, Rect) {
    let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
    let (fw, fh) = (size[0] as f32, size[1] as f32);
    let place = Rect::from_min_max(
        pos2(pixels.at[0] as f32 / fw, pixels.at[1] as f32 / fh),
        pos2(
            (pixels.at[0] + pixels.size[0]) as f32 / fw,
            (pixels.at[1] + pixels.size[1]) as f32 / fh,
        ),
    );
    (texture, place)
}

/// The box of the pixels of a `w` by `h` premultiplied picture that are not wholly
/// transparent, as left, top, right and bottom (the last two past the box).
fn covered(pixels: &[u8], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let alpha = |x: usize, y: usize| pixels[(y * w + x) * 4 + 3];
    let top = (0..h).find(|&y| (0..w).any(|x| alpha(x, y) != 0))?;
    let bottom = (top..h).rev().find(|&y| (0..w).any(|x| alpha(x, y) != 0))? + 1;
    let left = (0..w).find(|&x| (top..bottom).any(|y| alpha(x, y) != 0))?;
    let right = (left..w)
        .rev()
        .find(|&x| (top..bottom).any(|y| alpha(x, y) != 0))?
        + 1;
    Some((left, top, right, bottom))
}

#[cfg(test)]
mod tests {
    use slideglance_color::{ResolvedColor, Rgb};
    use slideglance_draw::{
        Fill, FillRule, Filter, Group, Input as FilterInput, Paint, Path, PathItem, Primitive,
    };

    use super::*;

    #[test]
    fn a_filtered_group_reaches_its_filter_region_not_the_whole_target() {
        let square = Item::Path(PathItem::filled(
            Path::rect(SlideRect::new(100.0, 100.0, 50.0, 50.0)).unwrap(),
            Fill {
                paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
                rule: FillRule::NonZero,
            },
        ));
        let blur = Primitive::GaussianBlur {
            input: FilterInput::SourceGraphic,
            std_dev_x: 4.0,
            std_dev_y: 4.0,
        };
        let mut shadow = Group::new(vec![square]);
        shadow.filter = Some(Box::new(
            Filter::new(SlideRect::new(80.0, 80.0, 90.0, 90.0), vec![blur]).unwrap(),
        ));
        let reach = reach(&[Item::Group(shadow)], 2.0, [1000, 1000]);
        assert_eq!(
            reach,
            Some([158, 158, 342, 342]),
            "the region at 2 px, with the edges"
        );
    }

    #[test]
    fn the_covered_box_holds_every_pixel_drawn() {
        let (w, h) = (6, 4);
        let mut pixels = vec![0u8; w * h * 4];
        pixels[(w + 2) * 4 + 3] = 9;
        pixels[(2 * w + 4) * 4 + 3] = 1;
        assert_eq!(covered(&pixels, w, h), Some((2, 1, 5, 3)));
        assert_eq!(covered(&vec![0u8; w * h * 4], w, h), None);
    }

    #[test]
    fn a_folded_element_is_drawn_over_the_layer_in_the_box_holding_both() {
        let base = Pixels {
            at: [2, 2],
            size: [2, 1],
            data: vec![0, 0, 255, 255, 0, 0, 255, 255],
        };
        let top = Pixels {
            at: [3, 2],
            size: [2, 2],
            data: [[128u8, 0, 0, 128]; 4].concat(),
        };
        let both = over(&base, &top);
        assert_eq!((both.at, both.size), ([2, 2], [3, 2]));
        let px = |x: usize, y: usize| &both.data[(y * 3 + x) * 4..(y * 3 + x) * 4 + 4];
        assert_eq!(
            px(0, 0),
            [0, 0, 255, 255],
            "the layer where nothing is over it"
        );
        assert_eq!(px(1, 0), [128, 0, 127, 255], "half red over blue");
        assert_eq!(px(2, 1), [128, 0, 0, 128], "the element alone");
    }
}
