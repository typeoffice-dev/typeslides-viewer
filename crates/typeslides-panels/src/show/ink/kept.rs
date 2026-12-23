//! The show's strokes as PowerPoint keeps them (viewer.md 「잉크 저장」): the brushes, the
//! pressure of a mouse's pen and the content parts a slide's kept strokes are written as. Both
//! apps write a show's kept ink (`KeptInk`) and an app's own strokes through these, so the same
//! strokes give the same ink parts.

use crate::tokens::show::INK_COLORS;
use typecore_model::ink::{
    InkBrush, InkEffect, InkPoint, InkRasterOp, InkTip, InkTrace, TimedTrace,
};

use crate::show::strokes::{InkColor, Nib, Stroke};
use crate::widgets::effect_color;

/// The colour a stroke of `color` is kept in.
#[must_use]
pub fn rgb_of(color: InkColor) -> [u8; 3] {
    match color {
        InkColor::Menu(i) => {
            let c = INK_COLORS.get(i).copied().unwrap_or(INK_COLORS[0]);
            [c.r(), c.g(), c.b()]
        }
        InkColor::Rgb(r, g, b) => [r, g, b],
    }
}

/// The pen's width PowerPoint keeps, in EMU: 0.05292 cm (PowerPoint 16.114's kept show ink,
/// `testing/powerpoint-probes/ink-keep`).
pub const PEN_EMU: f64 = 0.05292 * 360_000.0;

/// The pressure PowerPoint 16.114 keeps a pen stroke drawn with a mouse at: 24575 of 32767,
/// which the pen's tip is drawn 1.375 times as wide by, the show's pen.
pub const MOUSE_PRESSURE: f64 = 24_575.0 / 32_767.0;

/// The pencil's nib PowerPoint 16.114's Draw tab keeps, in EMU: 0.05 cm wide and 0.3 cm high.
pub const PENCIL_EMU: (f64, f64) = (0.05 * 360_000.0, 0.3 * 360_000.0);

/// The colour an effect pen's strokes are kept in: its swatch's.
#[must_use]
pub fn effect_rgb(effect: InkEffect) -> [u8; 3] {
    let c = effect_color(effect);
    [c.r(), c.g(), c.b()]
}

/// The highlighter's flat nib PowerPoint keeps, in EMU: 0.08819 cm wide and 0.35278 cm high
/// (2.5 by 10 points).
pub const HIGHLIGHTER_EMU: (f64, f64) = (0.08819 * 360_000.0, 0.35278 * 360_000.0);

/// The brush a show's stroke is kept with, as PowerPoint 16.114 keeps it (measured,
/// `testing/powerpoint-probes/ink-keep`): the pen's round tip in the stroke's colour; the
/// highlighter's upright flat nib in its colour (its own `#FFFF00` unless another was picked),
/// masking what is under it. Each is scaled by the width chosen.
#[must_use]
pub fn brush_of(stroke: &Stroke, rgb: [u8; 3]) -> InkBrush {
    let factor = f64::from(stroke.width.factor());
    match stroke.nib {
        Nib::Pen => InkBrush {
            color: rgb,
            width: PEN_EMU * factor,
            height: PEN_EMU * factor,
            ..InkBrush::default()
        },
        // PowerPoint 16.114's Draw tab pencil: 0.05 by 0.3 cm (`testing/powerpoint-probes/ink-brushes`).
        Nib::Effect(InkEffect::Pencil) => InkBrush {
            color: rgb,
            width: PENCIL_EMU.0 * factor,
            height: PENCIL_EMU.1 * factor,
            effect: Some(InkEffect::Pencil),
            ..InkBrush::default()
        },
        // The effect pens draw in their own colour, as PowerPoint for Mac draws them.
        Nib::Effect(effect) => InkBrush {
            color: effect_rgb(effect),
            width: PEN_EMU * factor,
            height: PEN_EMU * factor,
            effect: Some(effect),
            ..InkBrush::default()
        },
        Nib::Highlighter => InkBrush {
            color: rgb,
            width: HIGHLIGHTER_EMU.0 * factor,
            height: HIGHLIGHTER_EMU.1 * factor,
            tip: InkTip::Rectangle,
            transparency: 0,
            raster_op: InkRasterOp::MaskPen,
            ignore_pressure: false,
            fit_to_curve: false,
            effect: None,
        },
    }
}

/// The show's `strokes` of one slide as the content parts to keep, each part's traces: the
/// highlighter's strokes in one part and the pen's in another after it, as PowerPoint 16.114
/// keeps them, points from slide heights to EMU of a slide `slide_height` EMU high, a pen's
/// at the mouse's pressure; `rgb` gives a stroke colour's value.
#[must_use]
pub fn kept_parts(
    strokes: &[Stroke],
    slide_height: f64,
    rgb: impl Fn(InkColor) -> [u8; 3],
) -> Vec<Vec<InkTrace>> {
    [false, true]
        .into_iter()
        .map(|pen| {
            strokes
                .iter()
                .filter(|s| s.nib.pen_like() == pen && !s.points.is_empty())
                .map(|s| trace_of(s, slide_height, rgb(s.color)))
                .collect::<Vec<_>>()
        })
        .filter(|part| !part.is_empty())
        .collect()
}

/// The show's `strokes` of one slide in the order they were drawn, as [`kept_parts`] keeps each,
/// with the time of each point ([`Stroke::times`]).
#[must_use]
pub fn timed_traces(
    strokes: &[Stroke],
    slide_height: f64,
    rgb: impl Fn(InkColor) -> [u8; 3],
) -> Vec<TimedTrace> {
    strokes
        .iter()
        .filter(|s| !s.points.is_empty())
        .map(|s| TimedTrace {
            trace: trace_of(s, slide_height, rgb(s.color)),
            times: s.times.clone(),
        })
        .collect()
}

/// The stroke `s` in the colour `rgb` as the trace it is kept as, on a slide `slide_height` EMU
/// high.
fn trace_of(s: &Stroke, slide_height: f64, rgb: [u8; 3]) -> InkTrace {
    InkTrace {
        brush: brush_of(s, rgb),
        at: s.at,
        points: s
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| InkPoint {
                x: f64::from(p.x) * slide_height,
                y: f64::from(p.y) * slide_height,
                // A pen stroke keeps the pressure it was drawn with, or a mouse's.
                pressure: s
                    .nib
                    .pen_like()
                    .then(|| s.force.get(i).map_or(MOUSE_PRESSURE, |f| f64::from(*f))),
            })
            .collect(),
    }
}
