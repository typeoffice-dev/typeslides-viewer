//! The show's toolbars (viewer.md 「쇼 도구 막대와 잉크 도구 막대」, 「치수」 잉크 도구 막대): a
//! bar along one screen edge, across along the top and the bottom and upright along the left and
//! the right, its grip first; the grip, the colour and width button and the rule between the
//! bar's groups. The bar's place is computed from its edge and its share along it, so it stands
//! where the settings keep it from the first frame.

use egui::{
    Align2, Area, Context, CornerRadius, Frame, Id, InnerResponse, Order, Pos2, Rect, Response,
    Role, Sense, Stroke, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::tokens::{LINE_WIDTH, show, touch};
use slideglance_look::{Icon, IconSize, Look};

use crate::components::show_layers::ink_color;
use crate::settings::{BarPlace, Edge};
use crate::show_ink::InkColor;

/// The grip's short side.
pub const GRIP: f32 = 16.0;

/// The grip's icon.
const GRIP_ICON: f32 = 20.0;

/// The share of a button's length a rule between groups takes.
const RULE_SHARE: f32 = 0.6;

/// What a bar holds, to size it before it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarContent {
    /// The buttons after the grip.
    pub buttons: usize,
    /// The rules between groups.
    pub rules: usize,
    /// Extra length past the buttons (a named button's label), in points.
    pub extra: f32,
}

/// The gap between a bar's items: the touch gap with touch input.
#[must_use]
pub fn bar_gap(touch: bool) -> f32 {
    match touch {
        true => touch::GAP,
        false => show::TOOLS_GAP,
    }
}

/// The size of a bar holding `content`, upright or across, folded to its grip or not.
#[must_use]
pub fn bar_size(content: BarContent, upright: bool, touch: bool, folded: bool) -> Vec2 {
    let gap = bar_gap(touch);
    let length = match folded {
        true => GRIP,
        false => {
            let items = content.buttons + content.rules;
            GRIP + content.buttons as f32 * show::TOOLS_BUTTON
                + content.rules as f32 * LINE_WIDTH
                + items as f32 * gap
                + content.extra
        }
    } + 2.0 * show::TOOLS_PADDING;
    let thick = show::TOOLS_BUTTON + 2.0 * show::TOOLS_PADDING;
    match upright {
        true => vec2(thick, length),
        false => vec2(length, thick),
    }
}

/// How far a bar stands from the edge it is placed along.
fn margin(edge: Edge) -> f32 {
    match edge {
        Edge::Bottom => show::TOOLS_BOTTOM,
        _ => show::TOOLS_LEFT,
    }
}

/// Where a bar of `size` stands on `screen` at `place`. With touch input over the slide `slide`,
/// a bar along the bottom stands in the band under the slide when it fits there (viewer.md
/// 「터치 치수」), as the show tools bar always has.
#[must_use]
pub fn bar_rect(screen: Rect, place: &BarPlace, size: Vec2, slide: Option<Rect>) -> Rect {
    let along = place.along.clamp(0.0, 1.0);
    let m = margin(place.edge);
    match place.edge {
        Edge::Top | Edge::Bottom => {
            let room = (screen.width() - 2.0 * show::TOOLS_LEFT - size.x).max(0.0);
            let x = screen.left() + show::TOOLS_LEFT + along * room;
            let y = match (place.edge, slide) {
                (Edge::Top, _) => screen.top() + m,
                (_, Some(slide)) => {
                    let band = screen.bottom() - slide.bottom();
                    let lowest = screen.bottom() - show::TOOLS_TOUCH_BELOW;
                    let bottom = if band >= size.y + 2.0 * show::TOOLS_TOUCH_BELOW {
                        (slide.bottom() + (band - size.y) / 2.0 + size.y).min(lowest)
                    } else {
                        lowest
                    };
                    bottom - size.y
                }
                _ => screen.bottom() - m - size.y,
            };
            Rect::from_min_size(pos2(x, y), size)
        }
        Edge::Left | Edge::Right => {
            let room = (screen.height() - 2.0 * show::TOOLS_LEFT - size.y).max(0.0);
            let y = screen.top() + show::TOOLS_LEFT + along * room;
            let x = match place.edge {
                Edge::Left => screen.left() + m,
                _ => screen.right() - m - size.x,
            };
            Rect::from_min_size(pos2(x, y), size)
        }
    }
}

/// `place` for a bar holding `content` on `screen`: as it is when the bar fits along its edge,
/// else along the nearest edge across (the top for the left and the right, the left for the
/// top and the bottom), centred, as on a phone held sideways.
#[must_use]
pub fn fitting(place: BarPlace, content: BarContent, screen: Rect, touch: bool) -> BarPlace {
    if place.folded {
        return place;
    }
    let upright = place.edge.upright();
    let size = bar_size(content, upright, touch, false);
    let fits = match upright {
        true => size.y <= screen.height() - 2.0 * show::TOOLS_LEFT,
        false => size.x <= screen.width() - 2.0 * show::TOOLS_LEFT,
    };
    if fits {
        return place;
    }
    BarPlace {
        edge: match upright {
            true => Edge::Top,
            false => Edge::Left,
        },
        along: 0.5,
        ..place
    }
}

/// `rect` moved clear of `other` within `screen` when the two overlap: an upright bar goes up
/// above it (down below it when it stands lower), a bar lying across goes beside it, the gap
/// between them a bar's gap; kept inside the screen's margin.
#[must_use]
pub fn clear_of(rect: Rect, other: Rect, screen: Rect, upright: bool) -> Rect {
    if !rect.intersects(other) {
        return rect;
    }
    let gap = show::TOOLS_GAP * 2.0;
    let inner = screen.shrink(show::TOOLS_LEFT);
    let moved = match upright {
        true if rect.center().y <= other.center().y => {
            rect.translate(vec2(0.0, other.top() - gap - rect.bottom()))
        }
        true => rect.translate(vec2(0.0, other.bottom() + gap - rect.top())),
        false if rect.center().x >= other.center().x => {
            rect.translate(vec2(other.right() + gap - rect.left(), 0.0))
        }
        false => rect.translate(vec2(other.left() - gap - rect.right(), 0.0)),
    };
    // Kept inside the screen: a short screen lets the bars overlap rather than cut one off.
    let dx = (inner.left() - moved.left()).max(0.0) + (inner.right() - moved.right()).min(0.0);
    let dy = (inner.top() - moved.top()).max(0.0) + (inner.bottom() - moved.bottom()).min(0.0);
    moved.translate(vec2(dx, dy))
}

/// The place a bar dropped with its grip at `at` takes: the screen edge nearest `at`, and its
/// share along that edge for a bar `across` long lying across and `upright` long standing.
#[must_use]
pub fn dropped_place(screen: Rect, at: Pos2, across: Vec2, upright: Vec2) -> (Edge, f32) {
    let distances = [
        (Edge::Top, at.y - screen.top()),
        (Edge::Bottom, screen.bottom() - at.y),
        (Edge::Left, at.x - screen.left()),
        (Edge::Right, screen.right() - at.x),
    ];
    let edge = distances
        .iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(Edge::Bottom, |(e, _)| *e);
    let along = match edge.upright() {
        false => {
            let room = screen.width() - 2.0 * show::TOOLS_LEFT - across.x;
            (at.x - screen.left() - show::TOOLS_LEFT) / room.max(1.0)
        }
        true => {
            let room = screen.height() - 2.0 * show::TOOLS_LEFT - upright.y;
            (at.y - screen.top() - show::TOOLS_LEFT) / room.max(1.0)
        }
    };
    (edge, along.clamp(0.0, 1.0))
}

/// A show toolbar at `rect`: the show tools bar's fill, border and corners, its items in a row
/// or a column (viewer.md 「치수」 쇼 도구 막대, 잉크 도구 막대).
#[derive(Debug)]
pub struct ShowBar {
    id: Id,
    rect: Rect,
    upright: bool,
    touch: bool,
}

impl ShowBar {
    #[must_use]
    pub fn new(id: Id, rect: Rect, upright: bool, touch: bool) -> Self {
        ShowBar {
            id,
            rect,
            upright,
            touch,
        }
    }

    /// Draws the bar and what `add` puts in it, and answers what `add` answers with the bar's
    /// response, which tells whether the pointer stands over it.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let gap = bar_gap(self.touch);
        // The bar shows and hides at once, as PowerPoint's slide show controls do.
        Area::new(self.id)
            .fade_in(false)
            .order(Order::Foreground)
            .pivot(Align2::LEFT_TOP)
            .fixed_pos(self.rect.min)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(show::TOOLS_FILL)
                    .stroke(Stroke::new(LINE_WIDTH, show::TOOLS_BORDER))
                    .corner_radius(CornerRadius::same(show::TOOLS_RADIUS))
                    .inner_margin(show::TOOLS_PADDING)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        match self.upright {
                            true => {
                                ui.set_min_width(show::TOOLS_BUTTON);
                                ui.vertical_centered(add).inner
                            }
                            false => {
                                ui.set_min_height(show::TOOLS_BUTTON);
                                ui.horizontal_centered(add).inner
                            }
                        }
                    })
                    .inner
            })
    }
}

/// A bar's grip (viewer.md 「치수」 막대의 손잡이): 16 by 44 points across a bar lying across, 44 by
/// 16 standing; its dots in white at 60 %, white at 16 % under the pointer. It takes a press
/// (the bar menu, or unfolding a folded bar) and a drag (the bar to another edge), and is named
/// `text` for the screen reader.
pub struct BarGrip<'a> {
    look: &'a Look,
    upright: bool,
    text: ScreenText,
}

impl<'a> BarGrip<'a> {
    #[must_use]
    pub fn new(look: &'a Look, upright: bool, text: ScreenText) -> Self {
        BarGrip {
            look,
            upright,
            text,
        }
    }
}

impl Widget for BarGrip<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = match self.upright {
            true => vec2(show::TOOLS_BUTTON, GRIP),
            false => vec2(GRIP, show::TOOLS_BUTTON),
        };
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if response.hovered() || response.dragged() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(show::TOOLS_HOVER_RADIUS),
                show::TOOL_HOVER,
            );
        }
        let icon = match self.upright {
            true => Icon::ReOrderDotsHorizontal,
            false => Icon::ReOrderDotsVertical,
        };
        let at = Rect::from_center_size(rect.center(), Vec2::splat(GRIP_ICON));
        if let Some(texture) = self.look.icon(ui.ctx(), icon, IconSize::S20) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), at, uv, show::TOOLS_GRIP);
        }
        let name = self.text.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, name.clone()));
        response
    }
}

/// The ink bar's 「색과 굵기」 button (viewer.md 「치수」 「색과 굵기」 단추): 44 by 44 points, a dot
/// of `color` `diameter` points wide at its centre, a white dot ringed in grey; white at 16 %
/// under the pointer or while its picker is open.
pub struct InkDotButton {
    color: InkColor,
    diameter: f32,
    on: bool,
    text: ScreenText,
}

impl InkDotButton {
    #[must_use]
    pub(crate) fn new(color: InkColor, diameter: f32, text: ScreenText) -> Self {
        InkDotButton {
            color,
            diameter,
            on: false,
            text,
        }
    }

    /// Draws it pressed: its picker is open.
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
}

impl Widget for InkDotButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::splat(show::TOOLS_BUTTON), Sense::click());
        if self.on || response.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(show::TOOLS_HOVER_RADIUS),
                show::TOOL_HOVER,
            );
        }
        let radius = self.diameter / 2.0;
        let color = ink_color(self.color);
        ui.painter().circle_filled(rect.center(), radius, color);
        // A white dot would not stand out from the bar's white icons: it is ringed in grey.
        if color == show::INK_COLORS[show::INK_COLORS.len() - 1] {
            ui.painter().circle_stroke(
                rect.center(),
                radius,
                Stroke::new(LINE_WIDTH, show::INK_DOT_RING),
            );
        }
        let name = self.text.as_str().to_owned();
        let on = self.on;
        response.widget_info(move || {
            let mut info = WidgetInfo::labeled(Role::Button, true, name.clone());
            info.selected = on.then_some(true);
            info
        });
        response
    }
}

/// The rule between a bar's groups: a line one point thick, 60 % of a button's length, in white
/// at 24 %.
pub struct BarRule {
    upright: bool,
}

impl BarRule {
    #[must_use]
    pub fn new(upright: bool) -> Self {
        BarRule { upright }
    }
}

impl Widget for BarRule {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = match self.upright {
            true => vec2(show::TOOLS_BUTTON, LINE_WIDTH),
            false => vec2(LINE_WIDTH, show::TOOLS_BUTTON),
        };
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let line = match self.upright {
            true => Rect::from_center_size(
                rect.center(),
                vec2(show::TOOLS_BUTTON * RULE_SHARE, LINE_WIDTH),
            ),
            false => Rect::from_center_size(
                rect.center(),
                vec2(LINE_WIDTH, show::TOOLS_BUTTON * RULE_SHARE),
            ),
        };
        ui.painter()
            .rect_filled(line, CornerRadius::ZERO, show::TOOLS_RULE);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(edge: Edge, along: f32) -> BarPlace {
        BarPlace {
            edge,
            along,
            pinned: false,
            folded: false,
            open: true,
        }
    }

    const SCREEN: Rect = Rect {
        min: Pos2 { x: 0.0, y: 0.0 },
        max: Pos2 {
            x: 1600.0,
            y: 900.0,
        },
    };

    #[test]
    fn the_show_tools_bar_s_first_place_is_powerpoint_s_lower_left() {
        let size = vec2(300.0, 60.0);
        let r = bar_rect(SCREEN, &place(Edge::Bottom, 0.0), size, None);
        assert_eq!(r.min.x, show::TOOLS_LEFT);
        assert_eq!(r.max.y, SCREEN.max.y - show::TOOLS_BOTTOM);
    }

    #[test]
    fn an_upright_bar_stands_centred_at_half_along_its_edge() {
        let size = vec2(60.0, 500.0);
        let left = bar_rect(SCREEN, &place(Edge::Left, 0.5), size, None);
        assert_eq!(left.min.x, show::TOOLS_LEFT);
        assert!(
            (left.center().y - SCREEN.center().y).abs() < 1e-3,
            "{left:?}"
        );
        let right = bar_rect(SCREEN, &place(Edge::Right, 1.0), size, None);
        assert_eq!(right.max.x, SCREEN.max.x - show::TOOLS_LEFT);
        assert_eq!(right.max.y, SCREEN.max.y - show::TOOLS_LEFT);
    }

    #[test]
    fn a_bar_dropped_takes_the_nearest_edge_and_its_place_along_it() {
        let across = vec2(500.0, 60.0);
        let upright = vec2(60.0, 500.0);
        let (edge, along) = dropped_place(SCREEN, pos2(800.0, 20.0), across, upright);
        assert_eq!(edge, Edge::Top);
        let r = bar_rect(SCREEN, &place(edge, along), across, None);
        assert!((r.min.x - 800.0).abs() < 1.0, "{r:?}");
        let (edge, _) = dropped_place(SCREEN, pos2(1590.0, 400.0), across, upright);
        assert_eq!(edge, Edge::Right);
    }

    #[test]
    fn the_ink_bar_steps_clear_of_the_show_tools_bar() {
        let controls = Rect::from_min_size(pos2(26.0, 620.0), vec2(370.0, 60.0));
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let ink = Rect::from_min_size(pos2(26.0, 72.0), vec2(60.0, 575.0));
        let moved = clear_of(ink, controls, screen, true);
        assert!(!moved.intersects(controls), "{moved:?}");
        assert_eq!(moved.bottom(), controls.top() - 2.0 * show::TOOLS_GAP);
        let apart = Rect::from_min_size(pos2(1200.0, 72.0), vec2(60.0, 575.0));
        assert_eq!(clear_of(apart, controls, screen, true), apart);
    }

    #[test]
    fn a_bar_too_long_for_its_edge_lies_along_the_top() {
        let content = BarContent {
            buttons: 11,
            rules: 3,
            extra: 0.0,
        };
        let phone = Rect::from_min_size(Pos2::ZERO, vec2(852.0, 393.0));
        let p = fitting(place(Edge::Left, 0.5), content, phone, true);
        assert_eq!(p.edge, Edge::Top);
        assert_eq!(
            fitting(place(Edge::Left, 0.5), content, SCREEN, true).edge,
            Edge::Left
        );
    }

    #[test]
    fn a_folded_bar_is_its_grip_alone() {
        let content = BarContent {
            buttons: 11,
            rules: 3,
            extra: 0.0,
        };
        let folded = bar_size(content, true, false, true);
        assert_eq!(folded.y, GRIP + 2.0 * show::TOOLS_PADDING);
        let open = bar_size(content, true, false, false);
        assert!(open.y > 11.0 * show::TOOLS_BUTTON);
        assert_eq!(open.x, folded.x);
    }
}
