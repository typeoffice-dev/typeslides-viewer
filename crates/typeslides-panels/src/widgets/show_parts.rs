//! The show's own parts that are not its bars or layers: the end screen, the show tools bar of a
//! touch screen or a phone held upright with its buttons, and the place of a trigger shape.

use egui::{
    Align2, Area, Context, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Id, InnerResponse,
    Order, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, Widget, WidgetInfo,
    pos2, vec2,
};
use typecore_l10n::ScreenText;

use crate::tokens::show;
use typecore_look::form::Metrics;
use typecore_look::palette::colors;
use typecore_look::tokens::{DISABLED_OPACITY, LINE_WIDTH, dark, touch};
use typecore_look::{Icon, IconSize, Look};

/// The grip's short side against the button's: 16 of 44 points at the large size.
const GRIP_SHARE: f32 = 16.0 / 44.0;

/// The three sizes a show toolbar draws at, smallest first (viewer.md 「치수」 도구 막대 크기): the
/// columns of `show::BAR_BUTTONS`, `show::BAR_PADDING` and `show::BAR_GAP`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarScale {
    Small,
    Medium,
    Large,
}

impl BarScale {
    /// Its column in the size tokens.
    fn index(self) -> usize {
        match self {
            BarScale::Small => 0,
            BarScale::Medium => 1,
            BarScale::Large => 2,
        }
    }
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
    /// The metrics at `scale`, with touch input or a pointer.
    #[must_use]
    pub fn of(scale: BarScale, touch: bool) -> BarMetrics {
        let i = scale.index();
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

/// The show's end screen: black, its line 28 points large and 64 points from the top,
/// centred (viewer.md 「치수」 슬라이드 쇼 · 끝 화면 문구).
#[derive(Debug)]
pub struct EndScreen {
    text: ScreenText,
}

impl EndScreen {
    /// The end screen saying `text`.
    #[must_use]
    pub fn new(text: ScreenText) -> Self {
        EndScreen { text }
    }
}

impl Widget for EndScreen {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click());
        // A touch screen's end line is smaller and higher.
        let (size, top) = match Metrics::of(ui).touch() {
            true => (show::TOUCH_END_TEXT, show::TOUCH_END_TOP),
            false => (show::END_TEXT, show::END_TOP),
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, dark::BLACK);
        painter.text(
            pos2(rect.center().x, rect.top() + top),
            Align2::CENTER_TOP,
            self.text.as_str(),
            FontId::new(size, FontFamily::Proportional),
            dark::TEXT,
        );
        let name = self.text.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, name.clone()));
        response
    }
}

/// The show tools bar over the screen `screen` (viewer.md 「치수」 슬라이드 쇼 · 쇼 도구 막대):
/// a row at its lower left on `#191919` at 78 %, holding what `add` draws, the buttons the
/// show passes it.
#[derive(Debug)]
pub struct ShowTools {
    screen: Rect,
    touch: bool,
    slide: Option<Rect>,
    rows: bool,
    metrics: Option<BarMetrics>,
}

impl ShowTools {
    #[must_use]
    pub fn new(screen: Rect) -> Self {
        ShowTools {
            screen,
            touch: false,
            slide: None,
            rows: false,
            metrics: None,
        }
    }

    /// Draws it at a show toolbar's size: its buttons, padding and gap, on both axes (viewer.md
    /// 「치수」 도구 막대 크기).
    #[must_use]
    pub fn metrics(mut self, m: BarMetrics) -> Self {
        self.metrics = Some(m);
        self
    }

    /// Lets the buttons stand on two rows, where `add` ends the first ([`Ui::end_row`]): the
    /// phone held upright has no room for one (viewer.md 「휴대폰 등급」 슬라이드 쇼).
    #[must_use]
    pub fn rows(mut self, rows: bool) -> Self {
        self.rows = rows;
        self
    }

    /// With touch input, over the screen whose slide stands at `slide`: its buttons stand the
    /// touch gap apart (viewer.md 「터치 치수」) and the bar in the band below the slide when it
    /// fits there, from the slide's left edge.
    #[must_use]
    pub fn touch(mut self, touch: bool, slide: Rect) -> Self {
        self.touch = touch;
        self.slide = Some(slide);
        self
    }

    /// The bar's lower left corner for a bar `height` points high.
    fn corner(&self, height: f32) -> Pos2 {
        let s = self.screen;
        match (self.touch, self.slide) {
            (true, Some(slide)) => {
                let band = s.bottom() - slide.bottom();
                let lowest = s.bottom() - show::TOOLS_TOUCH_BELOW;
                let bottom = if band >= height + 2.0 * show::TOOLS_TOUCH_BELOW {
                    (slide.bottom() + (band - height) / 2.0 + height).min(lowest)
                } else {
                    lowest
                };
                // The bar keeps to the slide's left edge where the slide stands between bars.
                pos2(slide.left().max(s.left()) + show::TOOLS_TOUCH_LEFT, bottom)
            }
            _ => pos2(s.left() + show::TOOLS_LEFT, s.bottom() - show::TOOLS_BOTTOM),
        }
    }

    /// Draws the bar and what `add` puts in it, and answers what `add` answers with the bar's
    /// response, which tells whether the pointer stands over it.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let lines = if self.rows { 2.0 } else { 1.0 };
        let (button, padding, gap) = match (self.metrics, self.touch) {
            (Some(m), _) => (m.button, m.padding, m.gap),
            (None, true) => (show::TOOLS_BUTTON, show::TOOLS_PADDING, touch::GAP),
            (None, false) => (show::TOOLS_BUTTON, show::TOOLS_PADDING, show::TOOLS_GAP),
        };
        let corner = self.corner(button * lines + gap * (lines - 1.0) + 2.0 * padding);
        // The bar shows and hides at once, as PowerPoint's slide show controls do.
        Area::new(Id::unique("slideglance-show-tools"))
            .fade_in(false)
            .order(Order::Foreground)
            .pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(corner)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(show::TOOLS_FILL)
                    .stroke(Stroke::new(LINE_WIDTH, show::TOOLS_BORDER))
                    .corner_radius(CornerRadius::same(show::TOOLS_RADIUS))
                    .inner_margin(padding)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        ui.set_min_height(button);
                        match self.rows {
                            true => ui.horizontal_wrapped(add).inner,
                            false => ui.horizontal_centered(add).inner,
                        }
                    })
                    .inner
            })
    }
}

/// A button of the show tools bar (viewer.md 「치수」 슬라이드 쇼 · 쇼 도구 막대): 44 by 44 points,
/// its icon 28 points in white, widened to hold its name when it shows one; white at 16 % under
/// the pointer, faint while its command does not run.
pub struct ShowToolButton<'a> {
    look: &'a Look,
    icon: Icon,
    text: ScreenText,
    named: bool,
    enabled: bool,
    /// `Some` for a toggle button (its tool or its picker is on or off), `None` for a plain one.
    on: Option<bool>,
    side: f32,
    icon_size: IconSize,
    target: Option<BarMetrics>,
}

impl<'a> ShowToolButton<'a> {
    /// The button of `icon`, named `text` for the screen reader and the tooltip.
    #[must_use]
    pub fn new(look: &'a Look, icon: Icon, text: ScreenText) -> Self {
        ShowToolButton {
            look,
            icon,
            text,
            named: false,
            enabled: true,
            on: None,
            side: show::TOOLS_BUTTON,
            icon_size: IconSize::S28,
            target: None,
        }
    }

    /// Draws it at a show toolbar's size and senses over that size's touch target.
    #[must_use]
    pub fn metrics(mut self, m: BarMetrics) -> Self {
        self.side = m.button;
        self.icon_size = m.icon;
        self.target = Some(m);
        self
    }

    /// Makes it a toggle button when `state` is `Some`, drawn pressed while it holds `true`, and a
    /// plain button when it is `None`.
    #[must_use]
    pub fn toggled(mut self, state: Option<bool>) -> Self {
        self.on = state;
        self
    }

    /// Makes it a toggle button, drawn pressed while `on`: the tool it turns on is on (mockup
    /// `.vw-ctl span.hov`). A screen reader hears its pressed state both ways.
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// Shows its name beside its icon (「쇼 마침」).
    #[must_use]
    pub fn named(mut self, named: bool) -> Self {
        self.named = named;
        self
    }

    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// How much wider than a bare button a button named `text` is, at the show tools bar's text
/// size: the room its name takes beside its icon.
#[must_use]
pub fn named_extra(ctx: &Context, text: &str, m: BarMetrics) -> f32 {
    let font = FontId::new(dark::TOOLS_TEXT, FontFamily::Proportional);
    let label = ctx.fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), font, dark::TOOLS_INK)
            .size()
            .x
    });
    let icon = f32::from(m.icon.points());
    (show::TOOLS_LABEL_LEFT + icon + show::TOOLS_LABEL_GAP + label + show::TOOLS_LABEL_RIGHT
        - m.button)
        .max(0.0)
}

impl Widget for ShowToolButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::new(dark::TOOLS_TEXT, FontFamily::Proportional);
        let galley = self.named.then(|| {
            ui.painter()
                .layout_no_wrap(self.text.as_str().to_owned(), font, dark::TOOLS_INK)
        });
        let icon = f32::from(self.icon_size.points());
        let width = match &galley {
            Some(g) => (show::TOOLS_LABEL_LEFT
                + icon
                + show::TOOLS_LABEL_GAP
                + g.size().x
                + show::TOOLS_LABEL_RIGHT)
                .max(self.side),
            None => self.side,
        };
        let sense = match self.enabled {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let size = vec2(width, self.side);
        let (rect, response) = match self.target {
            Some(m) => allocate_item(ui, size, m, sense),
            None => ui.allocate_exact_size(size, sense),
        };
        let tint = match self.enabled {
            true => dark::TOOLS_INK,
            false => dark::TOOLS_INK.gamma_multiply(DISABLED_OPACITY),
        };
        if self.on == Some(true) || (self.enabled && response.hovered()) {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(show::TOOLS_HOVER_RADIUS),
                dark::TOOL_HOVER,
            );
        }
        let left = match &galley {
            Some(_) => rect.left() + show::TOOLS_LABEL_LEFT,
            None => rect.center().x - icon / 2.0,
        };
        let at = Rect::from_min_size(pos2(left, rect.center().y - icon / 2.0), vec2(icon, icon));
        if let Some(texture) = self.look.icon(ui.ctx(), self.icon, self.icon_size) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), at, uv, tint);
        }
        if let Some(g) = galley {
            let pos = pos2(
                at.right() + show::TOOLS_LABEL_GAP,
                rect.center().y - g.size().y / 2.0,
            );
            ui.painter().galley(pos, g, tint);
        }
        let name = self.text.as_str().to_owned();
        let (enabled, on) = (self.enabled, self.on);
        response.widget_info(move || {
            let mut info = WidgetInfo::labeled(Role::Button, enabled, name.clone());
            info.selected = on;
            info
        });
        response
    }
}

/// The place `rect` (screen points) of a trigger shape on the show's slide, named `name` for
/// the keyboard and the screen reader. It draws nothing of the shape, which the slide draws;
/// it shows the hand pointer over it and a ring while it has the keyboard, and a press or
/// Space and Return while it has the keyboard click it.
#[derive(Debug)]
pub struct TriggerSpot {
    rect: Rect,
    name: String,
}

impl TriggerSpot {
    #[must_use]
    pub fn new(rect: Rect, name: String) -> Self {
        TriggerSpot { rect, name }
    }
}

impl Widget for TriggerSpot {
    fn ui(self, ui: &mut Ui) -> Response {
        let id = ui
            .scope_id()
            .with(("trigger", self.name.as_str(), self.rect.min.x as i32));
        let response = ui
            .interact(self.rect, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if response.has_focus() {
            ui.painter().rect_stroke(
                self.rect,
                CornerRadius::ZERO,
                Stroke::new(LINE_WIDTH * 2.0, colors(ui).accent),
                StrokeKind::Outside,
            );
        }
        let name = self.name;
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, name.clone()));
        response
    }
}
