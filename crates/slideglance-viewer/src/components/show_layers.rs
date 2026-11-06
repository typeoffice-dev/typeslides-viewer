//! What the show draws over or in place of its slide: the ink and the laser pointer, the black
//! and white screens, the all-slides grid and the menus of the show tools (viewer.md 「보기」
//! 슬라이드 쇼, 「펜」, 「치수」 슬라이드 쇼).

use std::ops::Range;

use egui::epaint::{Mesh, PathShape, PathStroke};
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Popup, PopupCloseBehavior, Pos2,
    Rect, Response, Role, ScrollArea, Sense, SetOpenCommand, Shape, Stroke, StrokeKind, TextureId,
    Ui, UiBuilder, Vec2, Widget, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::Look;
use slideglance_look::form::Metrics;
use slideglance_look::palette::colors_of;
use slideglance_look::tokens::{LINE_WIDTH, menu, show};
use slideglance_look::widgets::{MenuItem, MenuKind, menu_frame, menu_separator};

use crate::ink_ruler::{self, Ruler};
use crate::show_ink::{EFFECT_PENS, InkColor, Nib, Stroke as InkStroke};
use slideglance_model::ink::{InkEffect, InkPoint, InkRasterOp, InkTip, InkTrace};

/// The colour `color` draws in.
/// The colour an effect pen draws in: its swatch's; the pencil draws in the pen's colour, which
/// it is never asked for (black then).
pub(crate) fn effect_color(effect: InkEffect) -> Color32 {
    EFFECT_PENS
        .iter()
        .position(|e| *e == effect)
        .map_or(show::INK_COLORS[4], |i| show::EFFECT_COLORS[i])
}

pub(crate) fn ink_color(color: InkColor) -> Color32 {
    match color {
        InkColor::Menu(i) => show::INK_COLORS
            .get(i)
            .copied()
            .unwrap_or(show::INK_COLORS[0]),
        InkColor::Rgb(r, g, b) => show::deck_ink(r, g, b),
    }
}

/// The ink of one slide and the laser pointer over it, drawn over the slide standing at
/// `slide` (screen points) and kept within `clip`. With [`InkLayer::sense`] it takes the
/// presses and drags over the slide, which the pen, the eraser, the laser and the zoom read;
/// it publishes no node of its own, the slide's node standing for the place.
pub struct InkLayer<'a> {
    slide: Rect,
    clip: Rect,
    strokes: &'a [InkStroke],
    drawing: Option<&'a InkStroke>,
    laser: Option<(Pos2, Color32)>,
    picked: Option<Rect>,
    lasso: &'a [Pos2],
    ruler: Option<RulerView>,
    sense: bool,
}

/// The ruler to draw over the ink and what the screen reader calls it.
#[derive(Clone)]
pub(crate) struct RulerView {
    pub(crate) ruler: Ruler,
    /// A millimetre of the slide in slide heights.
    pub(crate) mm: f32,
    pub(crate) name: ScreenText,
}

impl<'a> InkLayer<'a> {
    /// The ink `strokes` of the slide at `slide`.
    #[must_use]
    pub fn new(slide: Rect, strokes: &'a [InkStroke]) -> Self {
        InkLayer {
            slide,
            clip: slide,
            strokes,
            drawing: None,
            laser: None,
            picked: None,
            lasso: &[],
            ruler: None,
            sense: false,
        }
    }

    /// The ruler laid over the ink (viewer.md 「펜 보조 기능」 자).
    #[must_use]
    pub(crate) fn ruler(mut self, ruler: Option<RulerView>) -> Self {
        self.ruler = ruler;
        self
    }

    /// The lasso a drag draws now, on the screen (viewer.md 「잉크 편집」).
    #[must_use]
    pub fn lasso(mut self, lasso: &'a [Pos2]) -> Self {
        self.lasso = lasso;
        self
    }

    /// The box of the stroke picked, on the screen (viewer.md 「잉크 편집」).
    #[must_use]
    pub fn picked(mut self, picked: Option<Rect>) -> Self {
        self.picked = picked;
        self
    }

    /// Keeps the ink within `clip`: a zoomed slide stands larger than the screen.
    #[must_use]
    pub fn clip(mut self, clip: Rect) -> Self {
        self.clip = clip;
        self
    }

    /// The stroke a drag draws now.
    #[must_use]
    pub fn drawing(mut self, stroke: Option<&'a InkStroke>) -> Self {
        self.drawing = stroke;
        self
    }

    /// The laser pointer's dot at `at` (slide heights) in the laser's colour `color` (its
    /// place in `LASER_COLORS`).
    #[must_use]
    pub fn laser(mut self, at: Option<Pos2>, color: usize) -> Self {
        let color = show::LASER_COLORS
            .get(color)
            .copied()
            .unwrap_or(show::LASER_COLORS[0]);
        self.laser = at.map(|a| (a, color));
        self
    }

    /// Takes the presses and drags over the slide.
    #[must_use]
    pub fn sense(mut self, sense: bool) -> Self {
        self.sense = sense;
        self
    }

    fn to_screen(&self, at: Pos2) -> Pos2 {
        self.slide.min + at.to_vec2() * self.slide.height()
    }

    fn stroke_shape(&self, stroke: &InkStroke) -> Vec<Shape> {
        let points: Vec<Pos2> = stroke.points.iter().map(|p| self.to_screen(*p)).collect();
        let h = self.slide.height();
        match stroke.nib {
            Nib::Pen | Nib::Effect(_) => {
                let width = show::PEN_WIDTH * h * stroke.width.factor();
                // The pencil at its texture's coverage; an effect pen in its own colour.
                let color = match stroke.nib {
                    Nib::Effect(InkEffect::Pencil) => {
                        ink_color(stroke.color).gamma_multiply(show::PENCIL_COVERAGE)
                    }
                    Nib::Effect(effect) => effect_color(effect),
                    _ => ink_color(stroke.color),
                };
                // A pen that gave its pressure draws as the renderer will draw what is kept:
                // the tip scaled by `0.25 + 1.5 p` over the mouse's scale.
                let scale = |i: usize| {
                    stroke.force.get(i).map_or(1.0, |p| {
                        (0.25 + 1.5 * p.clamp(0.0, 1.0)) / show::MOUSE_TIP_SCALE
                    })
                };
                let mut shapes = Vec::new();
                if stroke.force.is_empty() {
                    shapes.push(Shape::Path(PathShape::line(
                        points.clone(),
                        PathStroke::new(width, color),
                    )));
                } else {
                    for (i, w) in points.windows(2).enumerate() {
                        let segment = width * (scale(i) + scale(i + 1)) / 2.0;
                        shapes.push(Shape::line_segment([w[0], w[1]], (segment, color)));
                        shapes.push(Shape::circle_filled(w[1], segment / 2.0, color));
                    }
                }
                // Round ends, as PowerPoint's pen draws them; a single press is a dot.
                let last = points.len().saturating_sub(1);
                for (end, i) in [(points.first(), 0), (points.last(), last)] {
                    if let Some(end) = end {
                        shapes.push(Shape::circle_filled(*end, width * scale(i) / 2.0, color));
                    }
                }
                shapes
            }
            Nib::Highlighter => {
                let nib = show::HIGHLIGHTER_NIB * h * stroke.width.factor();
                vec![Shape::mesh(flat_nib_ribbon(
                    &points,
                    nib,
                    ink_color(stroke.color).linear_multiply(show::HIGHLIGHTER_OPACITY),
                ))]
            }
        }
    }
}

/// The ribbon a flat nib `nib` wide and high leaves along `points`, one mesh so the stroke
/// blends with what is under it once: across each step the ribbon is as thick as the nib's
/// extent across that step.
fn flat_nib_ribbon(points: &[Pos2], nib: Vec2, color: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let half = nib / 2.0;
    if points.len() == 1 {
        mesh.add_colored_rect(Rect::from_center_size(points[0], nib), color);
        return mesh;
    }
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let along = (b - a).normalized();
        let across = vec2(-along.y, along.x);
        // The nib's extent across the step, from its half sizes.
        let reach = (half.x * across.x).abs() + (half.y * across.y).abs();
        let side = across * reach;
        let base = mesh.vertices.len() as u32;
        for p in [a + side, a - side, b + side, b - side] {
            mesh.colored_vertex(p, color);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 1, base + 3, base + 2);
    }
    mesh
}

/// Draws the ruler `view` laid on the slide at `slide`, and answers the box around it: the
/// body, a mark every millimetre, five and centimetre along both long edges, a number at each
/// centimetre along the upper one and the angle in the middle (viewer.md 「치수」 자).
fn draw_ruler(painter: &Painter, slide: Rect, view: &RulerView) -> Rect {
    let h = slide.height();
    let to_screen = |p: Pos2| slide.min + p.to_vec2() * h;
    let ruler = &view.ruler;
    let corners: Vec<Pos2> = ruler.corners().iter().map(|c| to_screen(*c)).collect();
    let bounds = Rect::from_points(&corners);
    let ink = show::RULER_INK;
    painter.add(Shape::convex_polygon(
        corners,
        show::RULER_BODY.gamma_multiply(show::RULER_BODY_OPACITY),
        Stroke::new(LINE_WIDTH, ink),
    ));
    let (axis, normal) = (ruler.axis(), ruler.normal());
    let half = ink_ruler::THICKNESS / 2.0;
    let min_gap = 3.0 / h.max(1.0);
    let numbers = view.mm * 10.0 * h >= 24.0;
    let number_font = FontId::proportional(ink_ruler::THICKNESS * h * show::RULER_NUMBER);
    for (offset, tick) in ink_ruler::marks(view.mm, min_gap) {
        let along = offset - ink_ruler::LENGTH / 2.0;
        let long = ink_ruler::THICKNESS * show::RULER_MARKS[tick];
        for side in [-1.0_f32, 1.0] {
            let base = ruler.center + axis * along + normal * (side * half);
            let tip = base - normal * (side * long);
            painter.line_segment(
                [to_screen(base), to_screen(tip)],
                Stroke::new(LINE_WIDTH, ink),
            );
        }
        if tick == 2 && numbers {
            let at = ruler.center
                + axis * along
                + normal * (-half + ink_ruler::THICKNESS * (show::RULER_MARKS[2] + 0.2));
            painter.text(
                to_screen(at),
                Align2::CENTER_CENTER,
                format!("{}", (offset / (view.mm * 10.0)).round() as u32),
                number_font.clone(),
                ink,
            );
        }
    }
    painter.text(
        to_screen(ruler.center),
        Align2::CENTER_CENTER,
        format!("{}°", ruler.degrees()),
        FontId::proportional(ink_ruler::THICKNESS * h * show::RULER_ANGLE),
        ink,
    );
    bounds
}

/// The ink a replay has drawn so far over the slide standing at `slide` (viewer.md 「잉크 재생」):
/// each stroke of the presentation as far as `share` of its length, in its own brush. `height`
/// is the slide's height in EMU, which the strokes' points are laid out in.
pub(crate) struct ReplayLayer<'a> {
    slide: Rect,
    clip: Rect,
    strokes: &'a [(InkTrace, f64)],
    height: f64,
}

impl<'a> ReplayLayer<'a> {
    #[must_use]
    pub(crate) fn new(
        slide: Rect,
        clip: Rect,
        strokes: &'a [(InkTrace, f64)],
        height: f64,
    ) -> Self {
        ReplayLayer {
            slide,
            clip,
            strokes,
            height,
        }
    }
}

impl Widget for ReplayLayer<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let response = ui.interact(
            self.slide.intersect(self.clip),
            ui.scope_id().with("replay"),
            Sense::hover(),
        );
        let painter = ui.painter_at(self.clip);
        for (trace, share) in self.strokes {
            painter.extend(trace_shapes(trace, *share, self.slide, self.height));
        }
        response
    }
}

/// The part of the stroke's points within `share` (0 to 1) of its length, the last cut where
/// the share ends.
fn revealed(points: &[InkPoint], share: f64) -> Vec<InkPoint> {
    let segment = |a: &InkPoint, b: &InkPoint| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        (dx * dx + dy * dy).sqrt()
    };
    let length: f64 = points.windows(2).map(|w| segment(&w[0], &w[1])).sum();
    if share >= 1.0 || length <= 0.0 || !length.is_finite() {
        return match share > 0.0 || points.len() == 1 {
            true => points.to_vec(),
            false => points.iter().take(1).copied().collect(),
        };
    }
    let reach = length * share.max(0.0);
    let mut out = Vec::new();
    let mut walked = 0.0;
    for (i, p) in points.iter().enumerate() {
        out.push(*p);
        let Some(next) = points.get(i + 1) else {
            break;
        };
        let step = segment(p, next);
        if walked + step >= reach {
            let k = if step > 0.0 {
                (reach - walked) / step
            } else {
                0.0
            };
            out.push(InkPoint {
                x: p.x + (next.x - p.x) * k,
                y: p.y + (next.y - p.y) * k,
                pressure: p.pressure,
            });
            break;
        }
        walked += step;
    }
    out
}

/// The shapes of `trace` drawn `share` of the way, in its brush as the renderer draws it: a round
/// nib as wide as the brush's width scaled by pressure (`0.25 + 1.5 p`, none with
/// `ignorePressure`), a rectangle nib as a ribbon, the highlighter's `maskPen` at half
/// opacity, the brush's transparency, and the pencil at its texture's coverage.
fn trace_shapes(trace: &InkTrace, share: f64, slide: Rect, height: f64) -> Vec<Shape> {
    let scale = (f64::from(slide.height()) / height.max(1.0)) as f32;
    let shown = revealed(&trace.points, share);
    let at = |p: &InkPoint| slide.min + vec2(p.x as f32, p.y as f32) * scale;
    let points: Vec<Pos2> = shown.iter().map(at).collect();
    let brush = &trace.brush;
    let [r, g, b] = brush.color;
    let mut color = show::deck_ink(r, g, b);
    if brush.effect == Some(InkEffect::Pencil) {
        color = color.gamma_multiply(show::PENCIL_COVERAGE);
    }
    let mut alpha = f32::from(255 - brush.transparency) / 255.0;
    if brush.raster_op == InkRasterOp::MaskPen {
        alpha *= 0.5;
    }
    let color = color.linear_multiply(alpha);
    if points.is_empty() {
        return Vec::new();
    }
    match brush.tip {
        InkTip::Rectangle => {
            let nib = vec2(brush.width as f32, brush.height as f32) * scale;
            vec![Shape::mesh(flat_nib_ribbon(&points, nib, color))]
        }
        InkTip::Ellipse => {
            let width = brush.width as f32 * scale;
            let pressed = |p: &InkPoint| match (brush.ignore_pressure, p.pressure) {
                (false, Some(f)) => 0.25 + 1.5 * f as f32,
                _ => 1.0,
            };
            let mut shapes = Vec::new();
            for (w, pair) in shown.windows(2).zip(points.windows(2)) {
                let segment = width * (pressed(&w[0]) + pressed(&w[1])) / 2.0;
                shapes.push(Shape::line_segment([pair[0], pair[1]], (segment, color)));
                shapes.push(Shape::circle_filled(pair[1], segment / 2.0, color));
            }
            if let (Some(first), Some(p)) = (points.first(), shown.first()) {
                shapes.push(Shape::circle_filled(
                    *first,
                    width * pressed(p) / 2.0,
                    color,
                ));
            }
            shapes
        }
    }
}

/// The laser pointer's dot at `at`: a glow, a ring in `color` and a core of `color` toward
/// white (viewer.md 「치수」 슬라이드 쇼 · 레이저 포인터).
fn laser_shapes(at: Pos2, color: Color32) -> Vec<Shape> {
    let radius = show::LASER_DIAMETER / 2.0;
    let mut shapes = Vec::new();
    // The glow fades out in steps from the ring to its reach.
    let steps = 4;
    for i in (1..=steps).rev() {
        let r = radius + (show::LASER_GLOW - radius) * i as f32 / steps as f32;
        let alpha = 0.12 * (steps - i + 1) as f32 / steps as f32;
        shapes.push(Shape::circle_filled(at, r, color.gamma_multiply(alpha)));
    }
    let core = show::laser_core(color);
    shapes.push(Shape::circle_filled(at, radius, core));
    shapes.push(Shape::circle_stroke(
        at,
        radius - show::LASER_RING / 2.0,
        Stroke::new(show::LASER_RING, color),
    ));
    shapes
}

impl Widget for InkLayer<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let sense = match self.sense {
            true => Sense::click_and_drag(),
            false => Sense::hover(),
        };
        let place = self.slide.intersect(self.clip);
        let response = ui.interact(place, ui.scope_id().with("ink"), sense);
        let painter = ui.painter_at(self.clip);
        for stroke in self.strokes.iter().chain(self.drawing) {
            painter.extend(self.stroke_shape(stroke));
        }
        if let Some(view) = &self.ruler {
            let bounds = draw_ruler(&painter, self.slide, view);
            // The ruler is a node of its own, its angle the value: the ink layer takes the
            // slide's presses and drags, the ruler none.
            let node = ui.interact(
                bounds.intersect(self.clip),
                ui.scope_id().with("ruler"),
                Sense::focusable_noninteractive(),
            );
            let (name, degrees) = (view.name.clone(), f64::from(view.ruler.degrees()));
            node.widget_info(move || WidgetInfo::slider(true, degrees, name.as_str().to_owned()));
        }
        if let Some((at, color)) = self.laser {
            painter.extend(laser_shapes(self.to_screen(at), color));
        }
        if let Some(picked) = self.picked {
            ink_pick(&painter, picked);
        }
        ink_lasso(&painter, self.lasso);
        response
    }
}

/// The normal view's ink over the slide standing at `slide` (screen points): the picked
/// stroke's outline at `picked` and the part eraser's reach at the pointer. With
/// [`InkPick::sense`] it takes the presses and drags over the slide, which pick a stroke and
/// erase a part of one; it publishes no node of its own, the slide's node standing for the
/// place.
pub struct InkPick {
    slide: Rect,
    picked: Option<Rect>,
    eraser: Option<(Pos2, f32)>,
    sense: bool,
}

impl InkPick {
    /// Over the slide at `slide`.
    #[must_use]
    pub fn new(slide: Rect) -> Self {
        InkPick {
            slide,
            picked: None,
            eraser: None,
            sense: false,
        }
    }

    /// The picked stroke's box.
    #[must_use]
    pub fn picked(mut self, picked: Option<Rect>) -> Self {
        self.picked = picked;
        self
    }

    /// The part eraser's reach `reach` around `at`.
    #[must_use]
    pub fn eraser(mut self, eraser: Option<(Pos2, f32)>) -> Self {
        self.eraser = eraser;
        self
    }

    /// Takes the presses and drags over the slide.
    #[must_use]
    pub fn sense(mut self, sense: bool) -> Self {
        self.sense = sense;
        self
    }
}

impl Widget for InkPick {
    fn ui(self, ui: &mut Ui) -> Response {
        let sense = match self.sense {
            true => Sense::click_and_drag(),
            false => Sense::hover(),
        };
        let response = ui.interact(self.slide, ui.scope_id().with("ink-pick"), sense);
        let painter = ui.painter_at(self.slide);
        if let Some(picked) = self.picked {
            ink_pick(&painter, picked);
        }
        if let Some((at, reach)) = self.eraser {
            let color = colors_of(ui.ctx()).select;
            painter.circle_stroke(at, reach, Stroke::new(LINE_WIDTH, color));
        }
        response
    }
}

/// The selection-colour outline around the picked strokes' box `rect` and its four resize
/// handles (viewer.md 「치수」 고른 잉크, 크기 조절 핸들).
pub(crate) fn ink_pick(painter: &Painter, rect: Rect) {
    let color = colors_of(painter.ctx()).select;
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(show::INK_PICK, color),
        StrokeKind::Outside,
    );
    let outer = rect.expand(show::INK_PICK);
    for corner in [
        outer.left_top(),
        outer.right_top(),
        outer.left_bottom(),
        outer.right_bottom(),
    ] {
        let handle = Rect::from_center_size(corner, Vec2::splat(show::INK_HANDLE));
        painter.rect_filled(handle, CornerRadius::ZERO, colors_of(painter.ctx()).panel);
        painter.rect_stroke(
            handle,
            CornerRadius::ZERO,
            Stroke::new(LINE_WIDTH, color),
            StrokeKind::Inside,
        );
    }
}

/// The lasso a drag draws through `points` (screen points): a dashed line in the selection
/// colour (viewer.md 「치수」 올가미).
pub(crate) fn ink_lasso(painter: &Painter, points: &[Pos2]) {
    if points.len() < 2 {
        return;
    }
    let color = colors_of(painter.ctx()).select;
    let mut closed = points.to_vec();
    closed.push(points[0]);
    painter.extend(Shape::dashed_line(
        &closed,
        Stroke::new(show::LASSO_LINE, color),
        show::LASSO_DASH,
        show::LASSO_DASH,
    ));
}

/// The black or white screen in place of the slide: all of the space in `#000000` or
/// `#FFFFFF`; a press on it is read by the show.
pub struct BlankScreen {
    color: Color32,
    name: ScreenText,
}

impl BlankScreen {
    /// The white screen when `white`, else the black one, named `name` to the screen reader.
    #[must_use]
    pub fn new(white: bool, name: ScreenText) -> Self {
        let color = match white {
            true => show::WHITE,
            false => show::BLACK,
        };
        BlankScreen { color, name }
    }
}

impl Widget for BlankScreen {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click());
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, self.color);
        let name = self.name.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Image, true, name.clone()));
        response
    }
}

/// A slide of the all-slides grid: its picture, its number and whether it is a hidden one.
pub struct GridSlide {
    pub picture: Option<TextureId>,
    pub label: ScreenText,
    pub hidden: bool,
}

/// A key the all-slides grid reads: the arrows move the chosen slide by one place or one row,
/// Page Up and Page Down by the rows the screen holds, Home and End to the first and the last
/// slide, and Return goes to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridKey {
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
}

/// What the all-slides grid answers: the slide pressed or chosen with Return, the slide its
/// border marks, the rows that stood on the screen and the rows one screen holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridOutcome {
    pub pressed: Option<usize>,
    pub chosen: usize,
    pub shown: Range<usize>,
    pub screenful: usize,
}

/// The all-slides grid over the whole show (viewer.md 「치수」 슬라이드 쇼 · 모든 슬라이드):
/// the heading and the slides four to a row, scaled from the 2560 point screen it is measured
/// on to the screen's width, scrolled when the rows pass the screen's foot. Only the rows on
/// the screen ask for their slides, so a long deck costs a frame what one screen of it costs.
/// The border marks the chosen slide, the slide shown until a key moves it; the chosen slide is
/// scrolled into view when the grid opens and when a key moves it.
pub struct ShowGrid<'a> {
    heading: ScreenText,
    count: usize,
    slide: Option<Box<dyn FnMut(usize) -> GridSlide + 'a>>,
    ratio: f32,
    current: Option<usize>,
    chosen: Option<usize>,
    keys: &'a [GridKey],
}

impl<'a> ShowGrid<'a> {
    /// The grid headed `heading`, each slide `ratio` (height over width) of its width, with no
    /// slides until [`Self::slides`] names them.
    #[must_use]
    pub fn new(heading: ScreenText, ratio: f32) -> Self {
        ShowGrid {
            heading,
            count: 0,
            slide: None,
            ratio,
            current: None,
            chosen: None,
            keys: &[],
        }
    }

    /// The grid's `count` slides: `slide` answers the slide at a place, asked only for the
    /// slides on the screen.
    #[must_use]
    pub fn slides(mut self, count: usize, slide: impl FnMut(usize) -> GridSlide + 'a) -> Self {
        self.count = count;
        self.slide = Some(Box::new(slide));
        self
    }

    /// The slide the show stands on, by its place in the slides.
    #[must_use]
    pub fn current(mut self, current: Option<usize>) -> Self {
        self.current = current;
        self
    }

    /// The slide a key chose earlier, by its place in the slides; none when the grid has just
    /// opened.
    #[must_use]
    pub fn chosen(mut self, chosen: Option<usize>) -> Self {
        self.chosen = chosen;
        self
    }

    /// The keys pressed this frame.
    #[must_use]
    pub fn keys(mut self, keys: &'a [GridKey]) -> Self {
        self.keys = keys;
        self
    }

    /// The width of a slide's picture on a screen `width` points wide.
    #[must_use]
    pub fn tile_width(width: f32) -> f32 {
        show::GRID_TILE.x * width / show::GRID_SCREEN
    }

    /// The slide `keys` move the choice to from `from`, among `count` slides, with `page`
    /// rows to a screen; and whether Return was among them.
    fn moved(from: usize, count: usize, page: usize, keys: &[GridKey]) -> (usize, bool) {
        let last = count.saturating_sub(1);
        let columns = show::GRID_COLUMNS;
        let mut at = from.min(last);
        let mut enter = false;
        for key in keys {
            at = match key {
                GridKey::Left => at.saturating_sub(1),
                GridKey::Right => (at + 1).min(last),
                GridKey::Up => at.checked_sub(columns).unwrap_or(at),
                GridKey::Down => match at + columns <= last {
                    true => at + columns,
                    false => at,
                },
                // A page keeps the column, stopping at the first or the last row.
                GridKey::PageUp => at.checked_sub(columns * page).unwrap_or(at % columns),
                GridKey::PageDown => match at + columns * page <= last {
                    true => at + columns * page,
                    false => at + (last - at) / columns * columns,
                },
                GridKey::Home => 0,
                GridKey::End => last,
                GridKey::Enter => {
                    enter = true;
                    at
                }
            };
        }
        (at, enter)
    }

    /// Draws the grid and answers the slide pressed and the slide chosen, by their place in
    /// the slides, and the rows shown. The background covers the whole screen; the heading and
    /// the rows stand inside the safe-area insets (egui's content rect).
    pub fn show(mut self, ui: &mut Ui) -> GridOutcome {
        let whole = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(whole, CornerRadius::ZERO, show::PRESENTER);
        let screen = whole.intersect(ui.ctx().content_rect());
        let mut inside = ui.new_child(UiBuilder::new().max_rect(screen));
        let ui = &mut inside;
        let k = screen.width() / show::GRID_SCREEN;
        let tile = vec2(show::GRID_TILE.x * k, show::GRID_TILE.x * k * self.ratio);
        let gap = vec2(show::GRID_GAP_X * k, show::GRID_GAP_Y * k);
        let number = FontId::new(show::GRID_NUMBER * k.max(0.5), FontFamily::Proportional);
        let heading = FontId::new(show::GRID_HEADING * k.max(0.5), FontFamily::Proportional);
        // A row is its pictures, their numbers and the space under the numbers.
        let row_height = tile.y + (show::GRID_NUMBER_GAP * k) + number.size + gap.y;
        let page = ((screen.height() / row_height.max(1.0)) as usize).max(1);
        let count = self.count;
        let rows = count.div_ceil(show::GRID_COLUMNS);
        let (chosen, enter) = Self::moved(
            self.chosen.or(self.current).unwrap_or(0),
            count,
            page,
            self.keys,
        );
        let reveal = self.chosen.is_none() || !self.keys.is_empty();
        let mut pressed = (enter && count > 0).then_some(chosen);
        let mut shown = 0..0;
        let mut slide = self.slide.take();
        ScrollArea::vertical()
            .id_salt("slideglance-show-grid")
            .show(ui, |ui| {
                let heading_galley = ui.painter().layout_no_wrap(
                    self.heading.as_str().to_owned(),
                    heading,
                    show::TEXT,
                );
                let heading_height = heading_galley.size().y;
                let height = (show::GRID_TOP + show::GRID_HEADING_GAP) * k
                    + heading_height
                    + rows as f32 * row_height;
                // The content's own place, which moves with the scroll offset.
                let (_, content) = ui.allocate_space(vec2(screen.width(), height));
                let left = content.left() + show::GRID_SIDE * k;
                let heading_at = pos2(left, content.top() + show::GRID_TOP * k);
                let top = heading_at.y + heading_height + show::GRID_HEADING_GAP * k;
                let heading_rect = Rect::from_min_size(heading_at, heading_galley.size());
                ui.painter().galley(heading_at, heading_galley, show::TEXT);
                let title = self.heading.as_str().to_owned();
                ui.interact(
                    heading_rect,
                    ui.scope_id().with("grid heading"),
                    Sense::hover(),
                )
                .widget_info(move || WidgetInfo::labeled(Role::Heading, true, title.clone()));
                let place = |i: usize| {
                    let (row, column) = (i / show::GRID_COLUMNS, i % show::GRID_COLUMNS);
                    Rect::from_min_size(
                        pos2(
                            left + column as f32 * (tile.x + gap.x),
                            top + row as f32 * row_height,
                        ),
                        tile,
                    )
                };
                if reveal && count > 0 {
                    // The number under the picture comes into view with it, and the heading
                    // with the first row.
                    let rect = place(chosen);
                    let from = match chosen < show::GRID_COLUMNS {
                        true => content.top(),
                        false => rect.top(),
                    };
                    ui.scroll_to_rect(
                        Rect::from_min_max(
                            pos2(rect.left(), from),
                            pos2(rect.right(), rect.bottom() + gap.y),
                        ),
                        None,
                    );
                }
                // The rows that meet the screen, a row being its picture and its number.
                let clip = ui.clip_rect();
                let first = ((clip.top() - top) / row_height.max(1.0)).floor().max(0.0) as usize;
                let end = ((clip.bottom() - top) / row_height.max(1.0))
                    .ceil()
                    .max(0.0) as usize;
                shown = first.min(rows)..end.min(rows);
                let Some(slide) = slide.as_mut() else {
                    return;
                };
                let places =
                    shown.start * show::GRID_COLUMNS..(shown.end * show::GRID_COLUMNS).min(count);
                for i in places {
                    let GridSlide {
                        picture,
                        label,
                        hidden,
                    } = slide(i);
                    let rect = place(i);
                    // The preview and its number are one control, as a person sees them.
                    let whole = Rect::from_min_max(
                        rect.min,
                        pos2(
                            rect.right(),
                            rect.bottom() + (show::GRID_NUMBER_GAP * k) + number.size,
                        ),
                    );
                    let response =
                        ui.interact(whole, ui.scope_id().with(("grid", i)), Sense::click());
                    let name = label.as_str().to_owned();
                    response
                        .widget_info(move || WidgetInfo::labeled(Role::Button, true, name.clone()));
                    let opacity = match hidden {
                        true => show::GRID_HIDDEN_OPACITY,
                        false => 1.0,
                    };
                    let painter = ui.painter();
                    match picture {
                        Some(texture) => painter.image(
                            texture,
                            rect,
                            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                            show::WHITE.gamma_multiply(opacity),
                        ),
                        None => painter.rect_filled(
                            rect,
                            CornerRadius::ZERO,
                            show::LINE.gamma_multiply(opacity),
                        ),
                    };
                    if i == chosen {
                        painter.rect_stroke(
                            rect,
                            CornerRadius::ZERO,
                            Stroke::new(show::GRID_CURRENT_WIDTH, show::GRID_CURRENT),
                            StrokeKind::Outside,
                        );
                    }
                    painter.text(
                        pos2(rect.left(), rect.bottom() + show::GRID_NUMBER_GAP * k),
                        Align2::LEFT_TOP,
                        label.as_str(),
                        number.clone(),
                        show::TEXT,
                    );
                    if response.clicked() {
                        pressed = Some(i);
                    }
                }
            });
        GridOutcome {
            pressed,
            chosen,
            shown,
            screenful: page,
        }
    }
}

/// A row of a show tools menu.
pub enum ShowMenuRow {
    /// A command's row: its name, its key, whether it is the tool on and whether it runs.
    Item {
        text: ScreenText,
        shortcut: Option<ScreenText>,
        checked: Option<bool>,
        enabled: bool,
    },
    /// The line between groups.
    Separator,
    /// The pen's colours under their name, the chosen one ringed.
    Colors {
        text: ScreenText,
        /// The names of the pen's colours, in the order of `INK_COLORS`.
        colors: Vec<ScreenText>,
        chosen: usize,
    },
    /// The pen's widths under their name, the chosen one ringed.
    Widths {
        text: ScreenText,
        /// The names of the widths, thinnest first.
        widths: Vec<ScreenText>,
        chosen: usize,
    },
    /// The effect pens under their name, each a swatch of its colour, the chosen one ringed.
    Effects {
        text: ScreenText,
        /// The names of the effects, in the order of `EFFECT_COLORS`.
        effects: Vec<ScreenText>,
        chosen: usize,
    },
    /// The part eraser's sizes under their name, each a ring as wide as it reaches, the chosen
    /// one ringed.
    Sizes {
        text: ScreenText,
        /// The names of the sizes, smallest first.
        sizes: Vec<ScreenText>,
        chosen: usize,
    },
}

/// What was pressed in a show tools menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowMenuPressed {
    /// The row at this place in the rows.
    Row(usize),
    /// The colour at this place of the colours row.
    Color(usize),
    /// The width at this place of the widths row.
    Width(usize),
    /// The size at this place of the sizes row.
    Size(usize),
    /// The effect at this place of the effects row.
    Effect(usize),
}

/// The dark menu a press on the show tools button `response` opens above it (viewer.md
/// 「치수」 발표자 보기 · 메뉴; mockup `VW_PEN_MENU`, `VW_MORE`). Escape or a press outside
/// closes it, as a pressed row does.
pub fn show_menu(
    look: &Look,
    response: &Response,
    rows: &[ShowMenuRow],
) -> Option<ShowMenuPressed> {
    tool_menu(look, response, MenuKind::Dark, false, rows)
}

/// A menu of `rows` of `kind` that a press on `response` opens, or a secondary press when
/// `secondary` (the ink menu on a picked stroke, viewer.md 「잉크 편집」).
pub fn tool_menu(
    look: &Look,
    response: &Response,
    kind: MenuKind,
    secondary: bool,
    rows: &[ShowMenuRow],
) -> Option<ShowMenuPressed> {
    let popup = match secondary {
        true => Popup::context_menu(response),
        false => Popup::menu(response),
    };
    menu_rows(look, response, kind, popup, rows)
}

/// The dark menu a touch held on `response` past the long press time opens (viewer.md 「보기」
/// 막대 손잡이: a touch screen opens the bar menu by a long press). A short press, which is a
/// click, does not open it; Escape or a press outside closes it, as a pressed row does.
pub fn long_press_menu(
    look: &Look,
    response: &Response,
    rows: &[ShowMenuRow],
) -> Option<ShowMenuPressed> {
    let popup = Popup::menu(response).open_memory(
        response
            .long_touched()
            .then_some(SetOpenCommand::Bool(true)),
    );
    menu_rows(look, response, MenuKind::Dark, popup, rows)
}

/// `rows` in the menu `popup` of `response`; what was pressed.
fn menu_rows(
    look: &Look,
    response: &Response,
    kind: MenuKind,
    popup: Popup<'_>,
    rows: &[ShowMenuRow],
) -> Option<ShowMenuPressed> {
    let frame = menu_frame(kind, colors_of(&response.ctx));
    let mut pressed = None;
    popup
        .frame(frame)
        .close_behavior(PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, row) in rows.iter().enumerate() {
                match row {
                    ShowMenuRow::Item {
                        text,
                        shortcut,
                        checked,
                        enabled,
                    } => {
                        let mut item = MenuItem::new(look, kind, text.clone()).enabled(*enabled);
                        if let Some(s) = shortcut {
                            item = item.shortcut(s.clone());
                        }
                        if let Some(c) = checked {
                            item = item.checked(*c);
                        }
                        if ui.add(item).clicked() {
                            pressed = Some(ShowMenuPressed::Row(i));
                            ui.close();
                        }
                    }
                    ShowMenuRow::Separator => {
                        menu_separator(ui, kind);
                    }
                    ShowMenuRow::Colors {
                        text,
                        colors,
                        chosen,
                    } => {
                        let swatches = show::INK_COLORS.map(Swatch::Color);
                        if let Some(c) = ui
                            .add(InkColors::new(kind, text, colors, &swatches, *chosen))
                            .inner_pressed()
                        {
                            pressed = Some(ShowMenuPressed::Color(c));
                            ui.close();
                        }
                    }
                    ShowMenuRow::Widths {
                        text,
                        widths,
                        chosen,
                    } => {
                        let swatches = show::PEN_WIDTHS.map(Swatch::Width);
                        if let Some(w) = ui
                            .add(InkColors::new(kind, text, widths, &swatches, *chosen))
                            .inner_pressed()
                        {
                            pressed = Some(ShowMenuPressed::Width(w));
                            ui.close();
                        }
                    }
                    ShowMenuRow::Effects {
                        text,
                        effects,
                        chosen,
                    } => {
                        let swatches = show::EFFECT_COLORS.map(Swatch::Color);
                        if let Some(e) = ui
                            .add(InkColors::new(kind, text, effects, &swatches, *chosen))
                            .inner_pressed()
                        {
                            pressed = Some(ShowMenuPressed::Effect(e));
                            ui.close();
                        }
                    }
                    ShowMenuRow::Sizes {
                        text,
                        sizes,
                        chosen,
                    } => {
                        let swatches = show::ERASER_RINGS.map(Swatch::Ring);
                        if let Some(w) = ui
                            .add(InkColors::new(kind, text, sizes, &swatches, *chosen))
                            .inner_pressed()
                        {
                            pressed = Some(ShowMenuPressed::Size(w));
                            ui.close();
                        }
                    }
                }
            }
        });
    pressed
}

/// What a swatch of a menu row shows: a pen colour, a pen width as a dot that wide, or an
/// eraser's size as a ring that wide.
#[derive(Clone, Copy)]
enum Swatch {
    Color(Color32),
    Width(f32),
    Ring(f32),
}

/// The colours row or the widths row of the pen menu and the ink menu: its name and a swatch
/// per choice, the chosen one ringed (mockup `.vw-colors`).
struct InkColors<'a> {
    kind: MenuKind,
    text: &'a ScreenText,
    colors: &'a [ScreenText],
    swatches: &'a [Swatch],
    chosen: usize,
}

impl<'a> InkColors<'a> {
    fn new(
        kind: MenuKind,
        text: &'a ScreenText,
        colors: &'a [ScreenText],
        swatches: &'a [Swatch],
        chosen: usize,
    ) -> Self {
        InkColors {
            kind,
            text,
            colors,
            swatches,
            chosen,
        }
    }
}

/// The swatch pressed in an [`InkColors`] row, carried on its response's id.
trait InnerPressed {
    fn inner_pressed(&self) -> Option<usize>;
}

impl InnerPressed for Response {
    fn inner_pressed(&self) -> Option<usize> {
        self.ctx
            .data_mut(|d| d.remove_temp::<usize>(self.id.with("swatch")))
    }
}

impl Widget for InkColors<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::new(self.kind.text_size(ui), FontFamily::Proportional);
        let ink = self.kind.text_color(ui);
        let galley = ui
            .painter()
            .layout_no_wrap(self.text.as_str().to_owned(), font, ink);
        // At the touch sizes a swatch is 28 across in a 44 point row, 6 apart (mockup
        // `.vk-full .vk-menu .vw-colors i`).
        let (side, gap, lead, padding) = match Metrics::of(ui).touch() {
            true => (
                show::TOUCH_SWATCH,
                show::TOUCH_SWATCH_GAP,
                show::TOUCH_SWATCH_LEAD,
                (menu::TOUCH_DARK_PADDING, menu::DARK_PADDING.1),
            ),
            false => (
                show::SWATCH,
                show::SWATCH_GAP,
                show::SWATCH_GAP * 3.0,
                self.kind.padding(ui),
            ),
        };
        let swatches = self.colors.len() as f32 * (side + gap) - gap;
        let mut width = padding.0 * 2.0 + galley.size().x + lead + swatches;
        // As wide as the menu's rows when the menu lays them out justified.
        if ui.layout().horizontal_justify() {
            width = width.max(ui.available_width());
        }
        let height = (padding.1 * 2.0 + galley.size().y.max(side)).max(Metrics::of(ui).min_target);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        // The row's name is read as the swatches' label: the swatches are named one by one.
        let row = self.text.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, row.clone()));
        let painter = ui.painter();
        painter.galley(
            pos2(
                rect.left() + padding.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            ink,
        );
        let mut x = rect.right() - padding.0 - swatches;
        for (i, (swatch_kind, name)) in self.swatches.iter().zip(self.colors).enumerate() {
            let at = Rect::from_min_size(pos2(x, rect.center().y - side / 2.0), Vec2::splat(side));
            let swatch = ui.interact(at, response.id.with(("swatch", i)), Sense::click());
            let named = name.as_str().to_owned();
            let chosen = i == self.chosen;
            swatch.widget_info(move || {
                WidgetInfo::selected(Role::RadioButton, true, chosen, named.clone())
            });
            match swatch_kind {
                Swatch::Color(color) => {
                    painter.circle_filled(at.center(), side / 2.0, *color);
                    painter.circle_stroke(
                        at.center(),
                        side / 2.0,
                        Stroke::new(LINE_WIDTH, show::SWATCH_EDGE),
                    );
                }
                Swatch::Width(width) => {
                    painter.circle_filled(at.center(), width / 2.0, ink);
                }
                Swatch::Ring(width) => {
                    painter.circle_stroke(at.center(), width / 2.0, Stroke::new(LINE_WIDTH, ink));
                }
            }
            if chosen {
                painter.circle_stroke(
                    at.center(),
                    side / 2.0 + 3.0,
                    Stroke::new(2.0, show::SWATCH_CHOSEN),
                );
            }
            if swatch.clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(response.id.with("swatch"), i));
            }
            x += side + gap;
        }
        response
    }
}
