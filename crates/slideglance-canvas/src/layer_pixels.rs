//! The pixels of a played layer: the cut of what its items cover inside the box they reach
//! ([`typecore_canvas::reach`]), an element folded onto the pixels a layer holds, and the upload of a cut
//! as a texture.

use egui::{ColorImage, Context, Rect, TextureHandle, TextureOptions, pos2};
use slideglance_draw::{Affine, DisplayList, Item};
use slideglance_font::FontFace;
use std::sync::Arc;

use typecore_canvas::error::CanvasError;

use typecore_canvas::reach::PixelBox;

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
    use super::*;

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
