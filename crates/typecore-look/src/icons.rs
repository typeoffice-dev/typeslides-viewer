//! The Fluent icons: the SVGs the build embedded ([`Icon`]), read by `usvg` and drawn into a
//! coverage mask by `vello_cpu`, and the egui textures made from those masks.
//!
//! **One colour.** An icon is a set of filled paths. It is drawn white into a texture once,
//! and a widget tints it with the colour it needs, so a texture serves every colour and a
//! disabled button tints the same texture at [`DISABLED_OPACITY`](crate::tokens::DISABLED_OPACITY):
//! the same path at 35 %.
//!
//! **Determinism.** The paths are filled by `vello_cpu` at its scalar level, single-threaded,
//! as `slideglance-raster` draws slides, and the arcs of the path data become curves through
//! the workspace's `kurbo`, which computes with `libm`: the same icon gives the same pixels on
//! the desktop and in wasm32.
//!
//! **Which design.** `@fluentui/svg-icons` draws most icons at several grid sizes. An icon is
//! drawn from the smallest design at least as large as the size asked for, or the largest one
//! when none is, scaled to the size asked for times the screen scale.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use vello_cpu::kurbo::{Affine, BezPath, Point};
use vello_cpu::peniko::Fill;
use vello_cpu::{Level, Pixmap, RenderContext, RenderSettings, Resources};

mod generated {
    include!(concat!(env!("OUT_DIR"), "/icons.rs"));
}

pub use generated::Icon;

/// The sizes widgets draw icons at, in points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IconSize {
    /// 12: a message bar's close button and a checkbox's mark (mockup `.fx-msg-x`).
    S12,
    /// 14: a button's and a text field's icon (mockup `.pbtn`, `.vtool .find`).
    S14,
    /// 15: the status bar (viewer.md 「치수」 창).
    S15,
    /// 16: a message bar (viewer.md 「색」 메시지 막대) and a large button (mockup
    /// `.vw-openrow .pbtn`).
    S16,
    /// 18: the backstage menu's rows (mockup `.bs-menu svg`).
    S18,
    /// 20: a toolbar button (viewer.md 「위젯」), the presenter view's top tools and the recent
    /// list's rows (mockup `.bs-list .r`).
    S20,
    /// 28: the presenter view's bottom tools and the show controls (viewer.md 「치수」).
    S28,
    /// 32: a large button of the editor's ribbon (mockup `.big .bi svg`).
    S32,
    /// 48: a slide that could not be drawn (viewer.md 「치수」 창 · 그리지 못한 슬라이드).
    S48,
}

impl IconSize {
    /// Every size, smallest first.
    pub const ALL: [IconSize; 9] = [
        IconSize::S12,
        IconSize::S14,
        IconSize::S15,
        IconSize::S16,
        IconSize::S18,
        IconSize::S20,
        IconSize::S28,
        IconSize::S32,
        IconSize::S48,
    ];

    /// Its side, in points.
    #[must_use]
    pub fn points(self) -> u16 {
        use crate::tokens::icon;
        match self {
            IconSize::S12 => icon::S12,
            IconSize::S14 => icon::S14,
            IconSize::S15 => icon::S15,
            IconSize::S16 => icon::S16,
            IconSize::S18 => icon::S18,
            IconSize::S20 => icon::S20,
            IconSize::S28 => icon::S28,
            IconSize::S32 => icon::S32,
            IconSize::S48 => icon::S48,
        }
    }
}

/// How many pixels a point of an icon's texture has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scale {
    /// One pixel a point.
    X1,
    /// Two pixels a point, for a screen with more than one pixel a point.
    X2,
}

impl Scale {
    /// Both scales.
    pub const ALL: [Scale; 2] = [Scale::X1, Scale::X2];

    /// The scale for a screen of `pixels_per_point`: [`Scale::X2`] when it has more than one.
    #[must_use]
    pub fn for_pixels_per_point(pixels_per_point: f32) -> Scale {
        if pixels_per_point > 1.0 {
            Scale::X2
        } else {
            Scale::X1
        }
    }

    /// Pixels a point.
    #[must_use]
    pub fn factor(self) -> u16 {
        match self {
            Scale::X1 => 1,
            Scale::X2 => 2,
        }
    }
}

/// An icon drawn: its coverage, one byte a pixel, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconMask {
    /// Its width and height in pixels.
    pub side: u16,
    /// How much of each pixel the icon covers, 0 to 255.
    pub coverage: Vec<u8>,
}

/// Why an icon was not drawn.
#[derive(Debug)]
pub enum IconError {
    /// Its SVG did not read.
    Svg(Icon, usvg::Error),
    /// Its SVG holds something other than filled paths, which one colour cannot draw.
    Unsupported(Icon),
}

impl Display for IconError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            IconError::Svg(icon, e) => write!(f, "icon {}: {e}", icon.name()),
            IconError::Unsupported(icon) => {
                write!(f, "icon {} holds more than filled paths", icon.name())
            }
        }
    }
}

impl Error for IconError {}

impl Icon {
    /// The design `size` is drawn from: the grid size and its SVG.
    #[must_use]
    pub fn design(self, size: IconSize) -> (u8, &'static str) {
        let designs = self.designs();
        let wanted = size.points();
        designs
            .iter()
            .find(|(grid, _)| u16::from(*grid) >= wanted)
            .or_else(|| designs.last())
            .copied()
            // The build refuses an icon with no design, so the list is never empty.
            .unwrap_or((0, ""))
    }
}

/// `icon` drawn `size` points wide at `scale`.
///
/// # Errors
///
/// [`IconError`] when its SVG does not read or holds anything but filled paths.
pub fn rasterize(icon: Icon, size: IconSize, scale: Scale) -> Result<IconMask, IconError> {
    let (_, svg) = icon.design(size);
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())
        .map_err(|e| IconError::Svg(icon, e))?;
    let side = size.points() * scale.factor();
    let grid = f64::from(tree.size().width());
    let fit = Affine::scale(f64::from(side) / grid);
    let settings = RenderSettings {
        // The scalar level on every target, as slideglance-raster draws: the SIMD level a
        // machine detects may round differently.
        level: Level::fallback(),
        num_threads: 0,
    };
    let mut ctx = RenderContext::new_with(side, side, settings);
    ctx.set_paint(vello_cpu::color::palette::css::WHITE);
    fill_group(tree.root(), fit, &mut ctx).ok_or(IconError::Unsupported(icon))?;
    ctx.flush();
    let mut pixmap = Pixmap::new(side, side);
    ctx.render(&mut pixmap, &mut Resources::new());
    let coverage = pixmap.data().iter().map(|p| p.a).collect();
    Ok(IconMask { side, coverage })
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
                ctx.set_transform(fit * affine(path.abs_transform()));
                ctx.fill_path(&bez_path(path.data()));
            }
            usvg::Node::Image(_) | usvg::Node::Text(_) => return None,
        }
    }
    Some(())
}

pub(crate) fn affine(t: usvg::Transform) -> Affine {
    Affine::new([
        f64::from(t.sx),
        f64::from(t.ky),
        f64::from(t.kx),
        f64::from(t.sy),
        f64::from(t.tx),
        f64::from(t.ty),
    ])
}

pub(crate) fn bez_path(path: &usvg::tiny_skia_path::Path) -> BezPath {
    use usvg::tiny_skia_path::PathSegment;
    let point = |p: usvg::tiny_skia_path::Point| Point::new(f64::from(p.x), f64::from(p.y));
    let mut out = BezPath::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => out.move_to(point(p)),
            PathSegment::LineTo(p) => out.line_to(point(p)),
            PathSegment::QuadTo(c, p) => out.quad_to(point(c), point(p)),
            PathSegment::CubicTo(c1, c2, p) => out.curve_to(point(c1), point(c2), point(p)),
            PathSegment::Close => out.close_path(),
        }
    }
    out
}
