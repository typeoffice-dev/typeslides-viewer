//! The tip edit mode draws beside the pointer while an element is moved, resized or turned:
//! where it stands (「왼쪽」 · 「위쪽」), how large it is (「너비」 · 「높이」), or its angle. PowerPoint
//! 16.114 draws it so (measured): a dark box with a lighter edge, values with two decimals in
//! the ruler's unit, the angle with one, the box 14.5 screen points right of the pointer and
//! 15 below it (the angle's 15 above). Its words are the owner's ([`TipLabels`]); it costs one
//! box a frame, however large the document.

use egui::{
    Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shadow, Stroke, StrokeKind, Vec2, pos2,
    vec2,
};

use crate::style::OverlayStyle;

/// What the tip shows, in page px and degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragTip {
    /// A move: the left and the top of the element's frame.
    Position { left: f64, top: f64 },
    /// A resize: the frame's width and height.
    Size { width: f64, height: f64 },
    /// A turn: the angle, clockwise.
    Angle(f64),
}

/// The tip's words and unit, which the owner names in the app's language: `per_px` units a
/// page px, written after the value as `symbol`.
#[derive(Clone, Debug, PartialEq)]
pub struct TipLabels {
    pub left: String,
    pub top: String,
    pub width: String,
    pub height: String,
    pub symbol: String,
    pub per_px: f64,
}

/// Where the tip's box stands from the pointer, in screen points (measured).
const BELOW: Vec2 = vec2(14.5, 15.0);
const ABOVE: Vec2 = vec2(14.5, -15.0);

/// The space between the box's edge and its words, in screen points (measured).
const PADDING: Vec2 = vec2(4.0, 3.5);

/// The size of the tip's words, in screen points.
const FONT: f32 = 12.0;

impl DragTip {
    /// The tip's lines, as `labels` write them.
    #[must_use]
    pub fn lines(&self, labels: &TipLabels) -> Vec<String> {
        let length = |v: f64| format!("{:.2} {}", v * labels.per_px, labels.symbol);
        match *self {
            DragTip::Position { left, top } => vec![
                format!("{}: {}", labels.left, length(left)),
                format!("{}: {}", labels.top, length(top)),
            ],
            DragTip::Size { width, height } => vec![
                format!("{}: {}", labels.width, length(width)),
                format!("{}: {}", labels.height, length(height)),
            ],
            DragTip::Angle(degrees) => vec![format!("{:.1}°", degrees.rem_euclid(360.0))],
        }
    }
}

/// Draws `tip` beside the pointer at `pointer`.
pub fn paint(
    painter: &Painter,
    pointer: Pos2,
    tip: &DragTip,
    labels: &TipLabels,
    style: &OverlayStyle,
) {
    let text = tip.lines(labels).join("\n");
    let galley = painter.layout_no_wrap(text, FontId::proportional(FONT), style.tip_text);
    let size = galley.size() + PADDING * 2.0;
    let offset = match tip {
        DragTip::Angle(_) => ABOVE,
        _ => BELOW,
    };
    let rect = Rect::from_min_size(pointer + offset, size);
    painter.add(
        Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(80),
        }
        .as_shape(rect, CornerRadius::same(2)),
    );
    painter.rect(
        rect,
        CornerRadius::same(2),
        style.tip_fill,
        Stroke::new(style.stroke, style.tip_edge),
        StrokeKind::Inside,
    );
    let at = pos2(rect.left() + PADDING.x, rect.top() + PADDING.y);
    painter.galley(at, galley, style.tip_text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> TipLabels {
        TipLabels {
            left: "왼쪽".into(),
            top: "위쪽".into(),
            width: "너비".into(),
            height: "높이".into(),
            symbol: "cm".into(),
            per_px: 2.54 / 96.0,
        }
    }

    #[test]
    fn a_move_names_the_frames_left_and_top_in_the_unit_with_two_decimals() {
        // PowerPoint 16.114 showed 「왼쪽: 14.81 cm」 「위쪽: 4.17 cm」 for 419.75 × 118.09 pt.
        let tip = DragTip::Position {
            left: 419.75 / 0.75,
            top: 118.09 / 0.75,
        };
        assert_eq!(tip.lines(&labels()), ["왼쪽: 14.81 cm", "위쪽: 4.17 cm"]);
        let size = DragTip::Size {
            width: 162.29 / 0.75,
            height: 60.5 / 0.75,
        };
        assert_eq!(size.lines(&labels()), ["너비: 5.73 cm", "높이: 2.13 cm"]);
    }

    #[test]
    fn an_angle_has_one_decimal_within_a_turn() {
        assert_eq!(DragTip::Angle(66.3964).lines(&labels()), ["66.4°"]);
        assert_eq!(DragTip::Angle(-15.0).lines(&labels()), ["345.0°"]);
    }
}
