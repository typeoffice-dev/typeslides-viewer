//! The marks of linked text (components-ui.md 「연결된 글자 표시」): a tint of the link's colour
//! over each line a run of it covers, from the top of its letters to their bottom and 2 px past
//! its first and last letter, a bracket at each end of the run, and, while the caret stands in or
//! beside the run, its label over it. Sizes are screen pixels at every zoom. The marks are drawn
//! by the editor's overlay outside the slide's picture, so they change neither the letters nor
//! the lines.

use egui::{Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use typecore_text::editing::TextPos;

use crate::edit::{EditState, LinkKind};
use typecore_canvas::hit::Answers;
use typecore_canvas::style::OverlayStyle;

/// How far the tint reaches past the first and the last letter, screen px.
const REACH: f32 = 2.0;
/// The bracket's stroke and the length of its arms, screen px.
const BRACKET_STROKE: f32 = 1.5;
const BRACKET_ARM: f32 = 4.0;
/// The white halo around a bracket, screen px.
const HALO: f32 = 1.0;
/// The label's text size, padding (vertical, horizontal) and corner radius, screen px.
const LABEL_SIZE: f32 = 11.0;
const LABEL_PADDING: (f32, f32) = (1.0, 6.0);
const LABEL_RADIUS: f32 = 3.0;
/// The label's pointer: its width, height and inset from the label's left end, screen px.
const POINTER: (f32, f32, f32) = (10.0, 5.0, 4.0);

/// The mark of one run of linked text, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkedMark {
    pub kind: LinkKind,
    /// One box a line, its corners in order.
    pub lines: Vec<[Pos2; 4]>,
    /// The label, drawn while the caret stands in or beside the run.
    pub label: Option<String>,
}

/// The marks of the linked text `edit` names on the slide read through `slide`, `screen`
/// placing a slide point.
pub(crate) fn marks(
    edit: &EditState,
    slide: &dyn Answers,
    screen: &dyn Fn(slideglance_draw::Point) -> Pos2,
) -> Vec<LinkedMark> {
    let caret = edit
        .editing
        .as_ref()
        .map(|w| (w.key.clone(), w.cell, w.cursor.pos));
    let order = |p: TextPos| (p.paragraph, p.offset);
    edit.linked
        .iter()
        .filter_map(|l| {
            let body = slide.body(&l.key, l.cell)?;
            let lines: Vec<[Pos2; 4]> = body
                .selection_rects(l.range)
                .iter()
                .map(|r| r.quad.corners.map(screen))
                .collect();
            if lines.is_empty() {
                return None;
            }
            let near = caret.as_ref().is_some_and(|(key, cell, pos)| {
                *key == l.key
                    && *cell == l.cell
                    && order(l.range.start) <= order(*pos)
                    && order(*pos) <= order(l.range.end)
            });
            Some(LinkedMark {
                kind: l.kind,
                lines,
                label: near.then(|| l.label.clone()),
            })
        })
        .collect()
}

/// The colour of a link.
fn colour(style: &OverlayStyle, kind: LinkKind) -> Color32 {
    match kind {
        LinkKind::Variable => style.linked_variable,
        LinkKind::Data => style.linked_data,
        LinkKind::Computed => style.linked_computed,
    }
}

/// The axis-aligned box around a line's corners.
fn bounds(q: &[Pos2; 4]) -> Rect {
    Rect::from_points(q)
}

/// A bracket at `x` from `top` to `bottom`, its arms toward `inward` (+1 right, -1 left).
fn bracket(x: f32, top: f32, bottom: f32, inward: f32) -> Vec<Pos2> {
    vec![
        pos2(x + inward * BRACKET_ARM, top),
        pos2(x, top),
        pos2(x, bottom),
        pos2(x + inward * BRACKET_ARM, bottom),
    ]
}

/// Draws `marks` in `style`.
pub(crate) fn paint(marks: &[LinkedMark], painter: &Painter, style: &OverlayStyle) {
    for mark in marks {
        let c = colour(style, mark.kind);
        for q in &mark.lines {
            let r = bounds(q).expand2(vec2(REACH, 0.0));
            painter.rect_filled(r, 0.0, c.gamma_multiply(style.linked_fill));
        }
        let (Some(first), Some(last)) = (mark.lines.first(), mark.lines.last()) else {
            continue;
        };
        let (first, last) = (
            bounds(first).expand2(vec2(REACH, 0.0)),
            bounds(last).expand2(vec2(REACH, 0.0)),
        );
        for (x, top, bottom, inward) in [
            (first.left(), first.top(), first.bottom(), 1.0),
            (last.right(), last.top(), last.bottom(), -1.0),
        ] {
            let points = bracket(x, top, bottom, inward);
            painter.add(Shape::line(
                points.clone(),
                Stroke::new(BRACKET_STROKE + 2.0 * HALO, Color32::WHITE),
            ));
            painter.add(Shape::line(points, Stroke::new(BRACKET_STROKE, c)));
        }
        if let Some(label) = &mark.label {
            let font = FontId::proportional(LABEL_SIZE);
            let galley = painter.layout_no_wrap(label.clone(), font, Color32::WHITE);
            let size = galley.size() + vec2(2.0 * LABEL_PADDING.1, 2.0 * LABEL_PADDING.0);
            // The label stands over the run, its left end at the left bracket, its pointer's tip
            // at the bracket's top.
            let bottom = first.top() - POINTER.1;
            let rect = Rect::from_min_size(pos2(first.left(), bottom - size.y), size);
            painter.rect_filled(rect, LABEL_RADIUS, c);
            let tip_x = rect.left() + POINTER.2 + POINTER.0 / 2.0;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(rect.left() + POINTER.2, rect.bottom()),
                    pos2(rect.left() + POINTER.2 + POINTER.0, rect.bottom()),
                    pos2(tip_x, first.top()),
                ],
                c,
                Stroke::NONE,
            ));
            painter.galley(
                rect.min + vec2(LABEL_PADDING.1, LABEL_PADDING.0),
                galley,
                Color32::WHITE,
            );
        }
    }
}
