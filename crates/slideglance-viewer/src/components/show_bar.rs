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
use crate::settings::{BarPlace, BarSize, Edge};
use crate::show_ink::InkColor;

/// The grip's short side against the button's: 16 of 44 points at the large size.
const GRIP_SHARE: f32 = 16.0 / 44.0;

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

/// How large a show toolbar's parts draw at one of the sizes (viewer.md 「치수」 도구 막대 크기).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarMetrics {
    /// A button's side, in points.
    pub button: f32,
    /// The bar's padding, in points.
    pub padding: f32,
    /// The gap between its items, in points: with touch input at least the touch gap, and wide
    /// enough that neighbouring touch targets stand a whole target apart.
    pub gap: f32,
    /// The icons' size.
    pub icon: IconSize,
    /// The side of each item's touch target, in points: the touch target with touch input, the
    /// button with a pointer. A target larger than its button reaches past it on every side.
    pub target: f32,
    /// Whether the input is touch: only then is the grip widened to keep the touch targets
    /// apart.
    pub touch: bool,
}

impl BarMetrics {
    /// The metrics at `size`, with touch input or a pointer.
    #[must_use]
    pub fn of(size: BarSize, touch: bool) -> BarMetrics {
        let i = size.index();
        let button = show::BAR_BUTTONS[i];
        let (gap, target) = match touch {
            true => (touch::GAP.max(touch::TARGET - button), touch::TARGET),
            false => (show::BAR_GAP[i], button),
        };
        BarMetrics {
            button,
            padding: show::BAR_PADDING[i],
            gap,
            icon: [IconSize::S18, IconSize::S20, IconSize::S28][i],
            target,
            touch,
        }
    }

    /// The grip's short side: 16 of 44 of a button with a pointer; wide enough with touch input
    /// that its touch target and the first button's stand a whole target apart.
    #[must_use]
    pub fn grip(&self) -> f32 {
        let drawn = (self.button * GRIP_SHARE).round();
        match self.touch {
            true => drawn.max(2.0 * (self.target - self.gap) - self.button),
            false => drawn,
        }
    }

    /// The touch target around an item drawn at `rect`: at least [`BarMetrics::target`] on each
    /// side, centred on the item.
    #[must_use]
    pub fn hit(&self, rect: Rect) -> Rect {
        let grow = vec2(
            ((self.target - rect.width()) / 2.0).max(0.0),
            ((self.target - rect.height()) / 2.0).max(0.0),
        );
        rect.expand2(grow)
    }
}

/// Takes `size` for a bar item and senses `sense` over its touch target ([`BarMetrics::hit`]);
/// the rect the item draws in and the response of its target.
pub fn allocate_item(ui: &mut Ui, size: Vec2, m: BarMetrics, sense: Sense) -> (Rect, Response) {
    let (id, rect) = ui.allocate_space(size);
    (rect, ui.interact(m.hit(rect), id, sense))
}

/// The size of a bar holding `content`, upright or across, folded to its grip or not.
#[must_use]
pub fn bar_size(content: BarContent, upright: bool, m: BarMetrics, folded: bool) -> Vec2 {
    let gap = m.gap;
    let length = match folded {
        true => m.grip(),
        false => {
            let items = content.buttons + content.rules;
            m.grip()
                + content.buttons as f32 * m.button
                + content.rules as f32 * LINE_WIDTH
                + items as f32 * gap
                + content.extra
        }
    } + 2.0 * m.padding;
    let thick = m.button + 2.0 * m.padding;
    match upright {
        true => vec2(thick, length),
        false => vec2(length, thick),
    }
}

/// How far a bar stands from the edge it is placed along, and from the edges at its ends.
const MARGIN: f32 = show::BAR_MARGIN;

/// Where a bar of `size` stands on `screen` at `place`. With touch input over the slide `slide`,
/// a bar along the bottom stands in the band under the slide when it fits there (viewer.md
/// 「터치 치수」), as the show tools bar always has.
#[must_use]
pub fn bar_rect(screen: Rect, place: &BarPlace, size: Vec2, slide: Option<Rect>) -> Rect {
    let along = place.along.clamp(0.0, 1.0);
    match place.edge {
        Edge::Top | Edge::Bottom => {
            let room = (screen.width() - 2.0 * MARGIN - size.x).max(0.0);
            let x = screen.left() + MARGIN + along * room;
            let y = match (place.edge, slide) {
                (Edge::Top, _) => screen.top() + MARGIN,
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
                _ => screen.bottom() - MARGIN - size.y,
            };
            Rect::from_min_size(pos2(x, y), size)
        }
        Edge::Left | Edge::Right => {
            let room = (screen.height() - 2.0 * MARGIN - size.y).max(0.0);
            let y = screen.top() + MARGIN + along * room;
            let x = match place.edge {
                Edge::Left => screen.left() + MARGIN,
                _ => screen.right() - MARGIN - size.x,
            };
            Rect::from_min_size(pos2(x, y), size)
        }
    }
}

/// `place` for a bar holding `content` on `screen`: as it is when the bar fits along its edge,
/// else along the nearest edge across (the top for the left and the right, the left for the
/// top and the bottom), centred, as on a phone held sideways.
#[must_use]
pub fn fitting(place: BarPlace, content: BarContent, screen: Rect, m: BarMetrics) -> BarPlace {
    if place.folded {
        return place;
    }
    let upright = place.edge.upright();
    let size = bar_size(content, upright, m, false);
    let fits = match upright {
        true => size.y <= screen.height() - 2.0 * MARGIN,
        false => size.x <= screen.width() - 2.0 * MARGIN,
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
    let gap = show::BAR_GAP[2] * 2.0;
    let inner = screen.shrink(MARGIN);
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
            let room = screen.width() - 2.0 * MARGIN - across.x;
            (at.x - screen.left() - MARGIN) / room.max(1.0)
        }
        true => {
            let room = screen.height() - 2.0 * MARGIN - upright.y;
            (at.y - screen.top() - MARGIN) / room.max(1.0)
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
    metrics: BarMetrics,
    name: Option<ScreenText>,
}

impl ShowBar {
    #[must_use]
    pub fn new(id: Id, rect: Rect, upright: bool, metrics: BarMetrics) -> Self {
        ShowBar {
            id,
            rect,
            upright,
            metrics,
            name: None,
        }
    }

    /// Names the bar `name` for the screen reader, which finds it as a toolbar of that name
    /// holding its buttons (viewer.md 「접근성」).
    #[must_use]
    pub fn named(mut self, name: ScreenText) -> Self {
        self.name = Some(name);
        self
    }

    /// Draws the bar and what `add` puts in it, and answers what `add` answers with the bar's
    /// response, which tells whether the pointer stands over it.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let (gap, m) = (self.metrics.gap, self.metrics);
        // The bar shows and hides at once, as PowerPoint's slide show controls do.
        Area::new(self.id)
            .fade_in(false)
            .order(Order::Foreground)
            .pivot(Align2::LEFT_TOP)
            .fixed_pos(self.rect.min)
            .show(ctx, |ui| {
                let bar = Frame::new()
                    .fill(show::TOOLS_FILL)
                    .stroke(Stroke::new(LINE_WIDTH, show::TOOLS_BORDER))
                    .corner_radius(CornerRadius::same(show::TOOLS_RADIUS))
                    .inner_margin(m.padding)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        // A centred layout takes all the room it is given across the bar, and an
                        // area gives the size it had the frame before: the room is the buttons'.
                        match self.upright {
                            true => {
                                ui.set_min_width(m.button);
                                ui.set_max_width(m.button);
                                ui.vertical_centered(add).inner
                            }
                            false => {
                                ui.set_min_height(m.button);
                                ui.set_max_height(m.button);
                                ui.horizontal_centered(add).inner
                            }
                        }
                    });
                if let Some(name) = self.name {
                    let label = name.as_str().to_owned();
                    bar.response.widget_info(move || {
                        WidgetInfo::labeled(Role::Toolbar, true, label.clone())
                    });
                }
                bar.inner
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
    metrics: BarMetrics,
    text: ScreenText,
}

impl<'a> BarGrip<'a> {
    #[must_use]
    pub fn new(look: &'a Look, upright: bool, metrics: BarMetrics, text: ScreenText) -> Self {
        BarGrip {
            look,
            upright,
            metrics,
            text,
        }
    }
}

impl Widget for BarGrip<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = match self.upright {
            true => vec2(self.metrics.button, self.metrics.grip()),
            false => vec2(self.metrics.grip(), self.metrics.button),
        };
        let (rect, response) = allocate_item(ui, size, self.metrics, Sense::click_and_drag());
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
    metrics: BarMetrics,
    on: bool,
    text: ScreenText,
}

impl InkDotButton {
    #[must_use]
    pub(crate) fn new(
        color: InkColor,
        diameter: f32,
        metrics: BarMetrics,
        text: ScreenText,
    ) -> Self {
        InkDotButton {
            color,
            diameter,
            metrics,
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
        let side = Vec2::splat(self.metrics.button);
        let (rect, response) = allocate_item(ui, side, self.metrics, Sense::click());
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
    side: f32,
}

impl BarRule {
    #[must_use]
    pub fn new(upright: bool, side: f32) -> Self {
        BarRule { upright, side }
    }
}

impl Widget for BarRule {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = match self.upright {
            true => vec2(self.side, LINE_WIDTH),
            false => vec2(LINE_WIDTH, self.side),
        };
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let line = match self.upright {
            true => Rect::from_center_size(rect.center(), vec2(self.side * RULE_SHARE, LINE_WIDTH)),
            false => {
                Rect::from_center_size(rect.center(), vec2(LINE_WIDTH, self.side * RULE_SHARE))
            }
        };
        ui.painter()
            .rect_filled(line, CornerRadius::ZERO, show::TOOLS_RULE);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LARGE: BarMetrics = BarMetrics {
        button: 44.0,
        padding: 8.0,
        gap: 4.0,
        icon: IconSize::S28,
        target: 44.0,
        touch: false,
    };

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
    fn the_show_tools_bar_s_first_place_is_the_lower_left_corner() {
        let size = vec2(300.0, 60.0);
        let r = bar_rect(SCREEN, &place(Edge::Bottom, 0.0), size, None);
        assert_eq!(r.min.x, MARGIN);
        assert_eq!(r.max.y, SCREEN.max.y - MARGIN);
    }

    #[test]
    fn an_upright_bar_stands_centred_at_half_along_its_edge() {
        let size = vec2(60.0, 500.0);
        let left = bar_rect(SCREEN, &place(Edge::Left, 0.5), size, None);
        assert_eq!(left.min.x, MARGIN);
        assert!(
            (left.center().y - SCREEN.center().y).abs() < 1e-3,
            "{left:?}"
        );
        let right = bar_rect(SCREEN, &place(Edge::Right, 1.0), size, None);
        assert_eq!(right.max.x, SCREEN.max.x - MARGIN);
        assert_eq!(right.max.y, SCREEN.max.y - MARGIN);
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
        assert_eq!(moved.bottom(), controls.top() - 2.0 * show::BAR_GAP[2]);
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
        let p = fitting(
            place(Edge::Left, 0.5),
            content,
            phone,
            BarMetrics::of(BarSize::Small, true),
        );
        assert_eq!(p.edge, Edge::Top);
        assert_eq!(
            fitting(
                place(Edge::Left, 0.5),
                content,
                SCREEN,
                BarMetrics::of(BarSize::Small, true)
            )
            .edge,
            Edge::Left
        );
    }

    #[test]
    fn each_bar_too_long_for_its_edge_lies_along_the_edge_across() {
        let content = BarContent {
            buttons: 11,
            rules: 3,
            extra: 0.0,
        };
        let m = BarMetrics::of(BarSize::Small, true);
        let sideways = Rect::from_min_size(Pos2::ZERO, vec2(852.0, 393.0));
        let upright = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 852.0));
        // Left and right bars that do not fit the screen's height lie along the top, centred.
        for edge in [Edge::Left, Edge::Right] {
            let p = fitting(place(edge, 0.1), content, sideways, m);
            assert_eq!((p.edge, p.along), (Edge::Top, 0.5), "{edge:?}");
        }
        // Top and bottom bars that do not fit the screen's width stand along the left, centred.
        for edge in [Edge::Top, Edge::Bottom] {
            let p = fitting(place(edge, 0.9), content, upright, m);
            assert_eq!((p.edge, p.along), (Edge::Left, 0.5), "{edge:?}");
            // Where they fit they stay where they were put.
            let kept = fitting(place(edge, 0.9), content, SCREEN, m);
            assert_eq!((kept.edge, kept.along), (edge, 0.9), "{edge:?}");
        }
    }

    #[test]
    fn a_folded_bar_is_its_grip_alone() {
        let content = BarContent {
            buttons: 11,
            rules: 3,
            extra: 0.0,
        };
        let folded = bar_size(content, true, LARGE, true);
        assert_eq!(folded.y, LARGE.grip() + 2.0 * LARGE.padding);
        let open = bar_size(content, true, LARGE, false);
        assert!(open.y > 11.0 * LARGE.button);
        assert_eq!(open.x, folded.x);
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn a_smaller_size_draws_a_smaller_bar() {
        let content = BarContent {
            buttons: 7,
            rules: 0,
            extra: 0.0,
        };
        let sizes: Vec<Vec2> = BarSize::ALL
            .into_iter()
            .map(|s| bar_size(content, false, BarMetrics::of(s, false), false))
            .collect();
        assert!(
            sizes[0].x < sizes[1].x && sizes[1].x < sizes[2].x,
            "{sizes:?}"
        );
        assert_eq!(sizes[2].y, 44.0 + 16.0);
    }

    #[test]
    fn touch_targets_stand_a_whole_target_apart_at_every_size() {
        for size in BarSize::ALL {
            let m = BarMetrics::of(size, true);
            assert_eq!(m.target, touch::TARGET);
            assert!(m.button + m.gap >= touch::TARGET, "{size:?} {m:?}");
            assert!(
                m.grip() / 2.0 + m.gap + m.button / 2.0 >= touch::TARGET,
                "{size:?} {m:?}"
            );
            let hit = m.hit(Rect::from_min_size(Pos2::ZERO, Vec2::splat(m.button)));
            assert_eq!(hit.size(), Vec2::splat(touch::TARGET.max(m.button)));
        }
        let small = BarMetrics::of(BarSize::Small, true);
        assert_eq!((small.button, small.gap, small.grip()), (32.0, 12.0, 32.0));
    }

    #[test]
    fn a_pointer_bar_has_the_grip_of_viewer_md_and_touch_widens_it() {
        let grips = BarSize::ALL.map(|size| BarMetrics::of(size, false).grip());
        assert_eq!(grips, [12.0, 14.0, 16.0]);
        let normal = BarMetrics::of(BarSize::Medium, false);
        // The ink tools bar: 15 buttons, 3 rules (frame 「뷰어 웹 · 슬라이드 쇼 · 도구 막대」).
        let ink = BarContent {
            buttons: 15,
            rules: 3,
            extra: 0.0,
        };
        assert_eq!(bar_size(ink, true, normal, false).y, 653.0);
        assert!(BarMetrics::of(BarSize::Medium, true).grip() > normal.grip());
    }
}
