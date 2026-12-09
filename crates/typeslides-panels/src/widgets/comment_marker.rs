//! The mark a comment thread puts on the slide while its markers are shown (viewer.md 「메모
//! 창」, mockup `cmMarks`): a speech bubble at the comment's place, or one stack of bubbles for
//! the comments that have no place, filled in the accent while its thread is the active one.

use crate::tokens::comments as c;
use egui::epaint::{CornerRadiusF32, PathShape, PathStroke, RectShape};
use egui::{
    Color32, CornerRadius, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    Widget, WidgetInfo, pos2, vec2,
};
use typecore_l10n::ScreenText;
use typecore_look::palette::colors;
use typecore_look::tokens::LINE_WIDTH;

/// How many bubbles the stack of the comments with no place draws.
const STACK_BUBBLES: usize = 3;

/// A comment marker: one bubble, or the stack of the comments with no place; named to a screen
/// reader, with the hint its pointer shows.
#[derive(Debug)]
pub struct CommentMarker {
    name: ScreenText,
    hint: Option<ScreenText>,
    stacked: bool,
    active: bool,
}

impl CommentMarker {
    /// The marker named `name`.
    #[must_use]
    pub fn new(name: ScreenText) -> Self {
        CommentMarker {
            name,
            hint: None,
            stacked: false,
            active: false,
        }
    }

    /// The stack of the comments with no place.
    #[must_use]
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }

    /// Whether its thread is the active one.
    #[must_use]
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// The text its pointer shows.
    #[must_use]
    pub fn hint(mut self, hint: ScreenText) -> Self {
        self.hint = Some(hint);
        self
    }

    /// The size a marker takes, a stack's or one bubble's.
    #[must_use]
    pub fn size(stacked: bool) -> Vec2 {
        let behind = match stacked {
            true => (STACK_BUBBLES - 1) as f32,
            false => 0.0,
        };
        vec2(
            c::MARKER_WIDTH + behind * c::STACK_STEP_X,
            c::MARKER_HEIGHT + c::TAIL + behind * c::STACK_STEP_Y,
        )
    }

    /// The screen box of the marker of a comment at the screen point `at`: its box's left
    /// [`c::PLACE_LEFT`] left of it and its tip [`c::PLACE_BELOW`] below it.
    #[must_use]
    pub fn place(at: Pos2) -> Rect {
        let size = Self::size(false);
        Rect::from_min_size(
            pos2(at.x - c::PLACE_LEFT, at.y + c::PLACE_BELOW - size.y),
            size,
        )
    }

    /// The screen box of the stack on the slide covering `slide`: inside its top right corner.
    #[must_use]
    pub fn stack_place(slide: Rect) -> Rect {
        let size = Self::size(true);
        Rect::from_min_size(
            pos2(slide.max.x - c::STACK_INSET - size.x, slide.min.y),
            size,
        )
    }
}

/// One bubble whose box has its top left at `min`: the box and its tail as one outline.
fn bubble(min: Pos2, fill: Color32, edge: Color32) -> Vec<Shape> {
    let body = Rect::from_min_size(min, vec2(c::MARKER_WIDTH, c::MARKER_HEIGHT));
    let mouth = body.max.y - LINE_WIDTH;
    let tip = pos2(body.min.x + c::TAIL_LEFT, body.max.y + c::TAIL);
    let left = pos2(body.min.x + c::TAIL_LEFT, mouth);
    let right = pos2(body.min.x + c::TAIL_RIGHT, mouth);
    let radius = CornerRadiusF32::from(CornerRadius::same(c::MARKER_RADIUS));
    vec![
        Shape::Rect(RectShape::new(
            body,
            radius,
            fill,
            Stroke::new(LINE_WIDTH, edge),
            StrokeKind::Inside,
        )),
        // The tail's inside, over the box's bottom edge so the tail opens into the box, then its
        // two sides.
        Shape::convex_polygon(vec![left, right, tip], fill, Stroke::NONE),
        Shape::Path(PathShape::line(
            vec![left, tip, right],
            PathStroke::new(LINE_WIDTH, edge),
        )),
    ]
}

impl Widget for CommentMarker {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(Self::size(self.stacked), Sense::click());
        let p = colors(ui);
        let (fill, edge) = match self.active {
            true => (p.accent_soft, p.accent),
            false => (c::FILL, c::EDGE),
        };
        let mut shapes = Vec::new();
        let bubbles = match self.stacked {
            true => STACK_BUBBLES,
            false => 1,
        };
        // The bubbles behind first, each the step right and up of the one in front of it; the
        // ones behind keep the plain colours.
        let front = pos2(rect.min.x, rect.max.y - c::TAIL - c::MARKER_HEIGHT);
        for i in (0..bubbles).rev() {
            let step = vec2(i as f32 * c::STACK_STEP_X, -(i as f32) * c::STACK_STEP_Y);
            let (f, e) = match i {
                0 => (fill, edge),
                _ => (c::FILL, c::EDGE),
            };
            shapes.extend(bubble(front + step, f, e));
        }
        ui.painter().extend(shapes);
        let name = self.name.as_str().to_owned();
        let active = self.active;
        response
            .widget_info(move || WidgetInfo::selected(Role::Button, true, active, name.clone()));
        match self.hint {
            Some(hint) => response.on_hover_text(hint.as_str()),
            None => response,
        }
    }
}
