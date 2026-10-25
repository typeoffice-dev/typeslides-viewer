//! The logo: a coloured SVG drawn once into a texture at the size the screen needs.
//!
//! The SVG is filled paths with solid or linear gradient paints, drawn by `vello_cpu` at its
//! scalar level as the icons are, so the same logo gives the same pixels on every target.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use egui::{
    ColorImage, Rect, Response, Role, Sense, TextureHandle, TextureOptions, Ui, Widget, pos2, vec2,
};
use slideglance_l10n::ScreenText;
use usvg::{Paint, SpreadMethod};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, Point};
use vello_cpu::peniko::{ColorStop, Extend, Fill, Gradient};
use vello_cpu::{Level, Pixmap, RenderContext, RenderSettings, Resources};

use super::name;
use crate::icons::{affine, bez_path};
use crate::tokens::AS_DRAWN;

/// Why a logo was not drawn.
#[derive(Debug)]
pub enum LogoError {
    /// Its SVG did not read.
    Svg(usvg::Error),
    /// Its SVG holds something other than filled paths with a solid or linear gradient paint.
    Unsupported,
}

impl Display for LogoError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            LogoError::Svg(e) => write!(f, "the logo does not read: {e}"),
            LogoError::Unsupported => write!(
                f,
                "the logo holds more than filled paths with solid or linear gradient paints"
            ),
        }
    }
}

impl Error for LogoError {}

/// `svg` drawn `side` pixels wide and high: the pixels premultiplied, four bytes each, rows
/// top first.
///
/// # Errors
///
/// [`LogoError`] when the SVG does not read or holds anything but filled paths with solid or
/// linear gradient paints.
pub fn rasterize_logo(svg: &str, side: u16) -> Result<Vec<u8>, LogoError> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).map_err(LogoError::Svg)?;
    let fit = Affine::scale(f64::from(side) / f64::from(tree.size().width()));
    let settings = RenderSettings {
        level: Level::fallback(),
        num_threads: 0,
    };
    let mut ctx = RenderContext::new_with(side, side, settings);
    fill_group(tree.root(), fit, &mut ctx).ok_or(LogoError::Unsupported)?;
    ctx.flush();
    let mut pixmap = Pixmap::new(side, side);
    ctx.render(&mut pixmap, &mut Resources::new());
    Ok(pixmap.data_as_u8_slice().to_vec())
}

/// Fills every path of `group` through `fit`; `None` when the group holds anything else.
fn fill_group(group: &usvg::Group, fit: Affine, ctx: &mut RenderContext) -> Option<()> {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => fill_group(g, fit, ctx)?,
            usvg::Node::Path(path) => {
                if path.stroke().is_some() {
                    return None;
                }
                let Some(fill) = path.fill() else {
                    continue;
                };
                ctx.set_fill_rule(match fill.rule() {
                    usvg::FillRule::NonZero => Fill::NonZero,
                    usvg::FillRule::EvenOdd => Fill::EvenOdd,
                });
                let opacity = fill.opacity().get();
                match fill.paint() {
                    Paint::Color(c) => {
                        ctx.reset_paint_transform();
                        ctx.set_paint(color(c.red, c.green, c.blue, opacity));
                    }
                    Paint::LinearGradient(g) => {
                        let gradient = Gradient::new_linear(
                            Point::new(f64::from(g.x1()), f64::from(g.y1())),
                            Point::new(f64::from(g.x2()), f64::from(g.y2())),
                        );
                        let stops: Vec<ColorStop> = g
                            .stops()
                            .iter()
                            .map(|s| {
                                let c = s.color();
                                let alpha = opacity * s.opacity().get();
                                ColorStop::from((
                                    s.offset().get(),
                                    color(c.red, c.green, c.blue, alpha),
                                ))
                            })
                            .collect();
                        let mut gradient = gradient.with_stops(stops.as_slice());
                        gradient.extend = match g.spread_method() {
                            SpreadMethod::Pad => Extend::Pad,
                            SpreadMethod::Reflect => Extend::Reflect,
                            SpreadMethod::Repeat => Extend::Repeat,
                        };
                        ctx.set_paint_transform(affine(g.transform()));
                        ctx.set_paint(gradient);
                    }
                    Paint::RadialGradient(_) | Paint::Pattern(_) => return None,
                }
                ctx.set_transform(fit * affine(path.abs_transform()));
                ctx.fill_path(&bez_path(path.data()));
            }
            usvg::Node::Image(_) | usvg::Node::Text(_) => return None,
        }
    }
    Some(())
}

fn color(red: u8, green: u8, blue: u8, alpha: f32) -> AlphaColor<Srgb> {
    let channel = |v: u8| f32::from(v) / 255.0;
    AlphaColor::new([channel(red), channel(green), channel(blue), alpha])
}

/// The logo `svg`, `side` points wide and high, named `name` for screen readers. It is drawn
/// at the pixel size the screen needs and the texture is kept while the size stays.
#[derive(Debug)]
pub struct Logo {
    svg: &'static str,
    name: ScreenText,
    side: f32,
}

impl Logo {
    /// The logo `svg`, `side` points wide, named `name`.
    #[must_use]
    pub fn new(svg: &'static str, name: ScreenText, side: f32) -> Self {
        Logo { svg, name, side }
    }

    /// The texture of the logo at `pixels` pixels a side, made once per size.
    fn texture(&self, ui: &Ui, pixels: u16) -> Option<TextureHandle> {
        let id = ui.make_persistent_id(("slideglance-look logo", self.svg.len(), pixels));
        if let Some(texture) = ui.data(|d| d.get_temp::<TextureHandle>(id)) {
            return Some(texture);
        }
        let bytes = rasterize_logo(self.svg, pixels).ok()?;
        let image = ColorImage::from_rgba_premultiplied([usize::from(pixels); 2], &bytes);
        let texture = ui.ctx().load_texture(
            format!("slideglance-look logo {pixels}"),
            image,
            TextureOptions::LINEAR,
        );
        ui.data_mut(|d| d.insert_temp(id, texture.clone()));
        Some(texture)
    }
}

impl Widget for Logo {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(self.side, self.side), Sense::hover());
        if ui.is_rect_visible(rect) {
            let scale = ui.ctx().pixels_per_point();
            // Clamped to the side a texture can have, so the cast is exact.
            let pixels = (self.side * scale).round().clamp(1.0, 4096.0) as u16;
            if let Some(texture) = self.texture(ui, pixels) {
                ui.painter().image(
                    texture.id(),
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    AS_DRAWN,
                );
            }
        }
        name(&response, Role::Image, true, &self.name);
        response
    }
}
