//! The show's two toolbars (viewer.md 「쇼 도구 막대와 잉크 도구 막대」): the show tools bar of
//! PowerPoint's seven buttons and the ink tools bar, each along a screen edge the settings keep,
//! with a grip that moves it to another edge, opens its menu (the four edges │ 「고정」 │
//! 「접기」 · 「닫기」) and unfolds it when folded; the ink bar's 「색과 굵기」 picker.
//!
//! A bar that is not pinned shows while the show tools would (slideglance_panels::show::tools); a pinned one
//! shows while the show does. A bar closed shows again from 「기타 슬라이드 쇼 옵션」 or its key.
//! Every change of place, pin, fold or opening is kept in the settings at once.
//!
//! The normal view has two bars of its own (viewer.md 「기본 보기에서 그리기」): the same ink tools
//! bar, and a view tools bar (the slide steps, the zoom and the show). They stand over the slide
//! area at the places the settings keep for the normal view, stay while they are open, and
//! their menu has no 「고정」 but 「터치로 그리기」 with touch input. An ink tools bar that fits
//! along no edge of the area keeps the commands of its aids and its history's ends behind a
//! 「더 보기」 button.
//!
//! Live editing: the bars draw no slide; a writer's edit leaves them as they are.

use egui::{Context, Id, Popup, Rect, Response, Ui, Vec2, vec2};
use slideglance_l10n::Key as TextKey;
use slideglance_look::Icon;
use slideglance_look::tokens::show::{BAR_MARGIN, PEN_WIDTHS};

use crate::commands::{Command, Notation, shortcut_text};
use crate::components::{
    BarContent, BarGrip, BarMetrics, BarRule, InkDotButton, ShowBar, ShowMenuPressed, ShowMenuRow,
    ShowToolButton, bar_rect, bar_size, clear_of, dropped_place, fitting, long_press_menu,
    named_extra, show_menu, tool_menu,
};
use crate::keys::{
    VIEWER_COMMAND_INK_BAR, VIEWER_COMMAND_TOOLS_BAR, VIEWER_COMMAND_VIEW_BAR, VIEWER_DRAW_MORE,
    VIEWER_DRAW_TOUCH, VIEWER_SHOW_BAR_CLOSE, VIEWER_SHOW_BAR_FOLD, VIEWER_SHOW_BAR_GRIP,
    VIEWER_SHOW_BAR_PIN, VIEWER_SHOW_BAR_TO_BOTTOM, VIEWER_SHOW_BAR_TO_LEFT,
    VIEWER_SHOW_BAR_TO_RIGHT, VIEWER_SHOW_BAR_TO_TOP, VIEWER_SHOW_COLOR_WIDTH,
    VIEWER_SHOW_EFFECT_BRONZE, VIEWER_SHOW_EFFECT_GALAXY, VIEWER_SHOW_EFFECT_GOLD,
    VIEWER_SHOW_EFFECT_LAVA, VIEWER_SHOW_EFFECT_OCEAN, VIEWER_SHOW_EFFECT_RAINBOW,
    VIEWER_SHOW_EFFECT_ROSE_GOLD, VIEWER_SHOW_EFFECT_SILVER, VIEWER_SHOW_ERASER_LARGE,
    VIEWER_SHOW_ERASER_MEDIUM, VIEWER_SHOW_ERASER_SIZE, VIEWER_SHOW_ERASER_SMALL,
    VIEWER_SHOW_INK_EFFECTS,
};
use crate::settings::{BarPlace, BarSize, Edge, EraserSize, InkColour, Settings};
use crate::{View, Viewer};
use slideglance_model::ink::InkEffect;
use slideglance_panels::show::strokes::{EFFECT_PENS, InkColor, Tool, Width};

/// The names of the effect pens, in the order of [`EFFECT_PENS`].
const EFFECT_NAMES: [TextKey; 8] = [
    VIEWER_SHOW_EFFECT_GALAXY,
    VIEWER_SHOW_EFFECT_RAINBOW,
    VIEWER_SHOW_EFFECT_GOLD,
    VIEWER_SHOW_EFFECT_SILVER,
    VIEWER_SHOW_EFFECT_LAVA,
    VIEWER_SHOW_EFFECT_OCEAN,
    VIEWER_SHOW_EFFECT_ROSE_GOLD,
    VIEWER_SHOW_EFFECT_BRONZE,
];
use crate::show_pen::BAR;

/// An item of the ink tools bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InkBarItem {
    /// A command's button.
    Button(Command),
    /// The 「색과 굵기」 button.
    Dot,
    /// The rule between groups.
    Rule,
    /// The 「더 보기」 button holding the commands of [`INK_BAR_MORE`].
    More,
}

/// The ink tools bar's items (mockup `VWB_INK`).
pub(crate) const INK_BAR: [InkBarItem; 18] = [
    InkBarItem::Button(Command::Pen),
    InkBarItem::Button(Command::Pencil),
    InkBarItem::Button(Command::Highlighter),
    InkBarItem::Button(Command::Eraser),
    InkBarItem::Button(Command::PartEraser),
    InkBarItem::Button(Command::SegmentEraser),
    InkBarItem::Button(Command::InkSelect),
    InkBarItem::Rule,
    InkBarItem::Dot,
    InkBarItem::Rule,
    InkBarItem::Button(Command::StraightLine),
    InkBarItem::Button(Command::Ruler),
    InkBarItem::Button(Command::ShapeRecognition),
    InkBarItem::Rule,
    InkBarItem::Button(Command::InkReplay),
    InkBarItem::Button(Command::UndoInk),
    InkBarItem::Button(Command::RedoInk),
    InkBarItem::Button(Command::ClearInk),
];

/// The ink tools bar where it does not fit in one line: the aids and the history's ends
/// (mockup `VWN_INK_FIT`) behind 「더 보기」.
pub(crate) const INK_BAR_FIT: [InkBarItem; 13] = [
    InkBarItem::Button(Command::Pen),
    InkBarItem::Button(Command::Pencil),
    InkBarItem::Button(Command::Highlighter),
    InkBarItem::Button(Command::Eraser),
    InkBarItem::Button(Command::PartEraser),
    InkBarItem::Button(Command::SegmentEraser),
    InkBarItem::Button(Command::InkSelect),
    InkBarItem::Rule,
    InkBarItem::Dot,
    InkBarItem::Rule,
    InkBarItem::More,
    InkBarItem::Button(Command::UndoInk),
    InkBarItem::Button(Command::RedoInk),
];

/// What 「더 보기」 of the ink tools bar opens, in the bar's order, a rule after the aids.
pub(crate) const INK_BAR_MORE: [Option<Command>; 6] = [
    Some(Command::StraightLine),
    Some(Command::Ruler),
    Some(Command::ShapeRecognition),
    None,
    Some(Command::InkReplay),
    Some(Command::ClearInk),
];

/// The view tools bar's buttons, each with its icon (mockup `VWN_VIEW`), a rule between the
/// groups.
pub(crate) const VIEW_BAR: [(Option<Command>, Option<Icon>); 8] = [
    (Some(Command::PreviousSlide), Some(Icon::ChevronLeft)),
    (Some(Command::NextSlide), Some(Icon::ChevronRight)),
    (None, None),
    (Some(Command::ZoomIn), Some(Icon::ZoomIn)),
    (Some(Command::ZoomOut), Some(Icon::ZoomOut)),
    (Some(Command::ZoomFit), Some(Icon::ZoomFit)),
    (None, None),
    (Some(Command::FromCurrent), Some(Icon::Play)),
];

/// One of the bars: the show's two, the normal view's ink tools bar (the show's ink tools
/// bar, at the place the settings keep for its view) and its view tools bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bar {
    /// The show tools bar.
    Controls,
    /// The ink tools bar.
    Ink,
    /// The normal view's view tools bar.
    View,
}

impl Bar {
    fn id(self) -> Id {
        match self {
            Bar::Controls => Id::unique("slideglance-show-tools"),
            Bar::Ink => Id::unique("slideglance-ink-tools"),
            Bar::View => Id::unique("slideglance-view-tools"),
        }
    }

    /// The bar's place in `settings`, in the normal view's (`normal`) or the show's.
    fn place_in(self, settings: &Settings, normal: bool) -> BarPlace {
        match (self, normal) {
            (Bar::Controls, _) => settings.show_bars.controls,
            (Bar::Ink, false) => settings.show_bars.ink,
            (Bar::Ink, true) => settings.draw_bars.ink,
            (Bar::View, _) => settings.draw_bars.view,
        }
    }

    fn place_mut(self, settings: &mut Settings, normal: bool) -> &mut BarPlace {
        match (self, normal) {
            (Bar::Controls, _) => &mut settings.show_bars.controls,
            (Bar::Ink, false) => &mut settings.show_bars.ink,
            (Bar::Ink, true) => &mut settings.draw_bars.ink,
            (Bar::View, _) => &mut settings.draw_bars.view,
        }
    }
}

/// A grip being dragged: its bar and where the bar would stand if dropped now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BarDrag {
    pub(crate) bar: Bar,
    pub(crate) edge: Edge,
    pub(crate) along: f32,
}

/// What a grip's menu sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarAction {
    Dock(Edge),
    Pin,
    Fold,
    Close,
    TouchDraw,
}

impl Viewer {
    /// Whether the bars stand over the normal view's slide area, not over a show.
    fn normal_host(&self) -> bool {
        self.view == View::Normal
    }

    /// The place `bar` is set to, in the settings of the host it stands in.
    fn bar_place(&self, bar: Bar) -> BarPlace {
        bar.place_in(&self.settings, self.normal_host())
    }

    /// The content of the ink bar showing `items`, to size it.
    fn ink_bar_content(items: &[InkBarItem]) -> BarContent {
        BarContent {
            buttons: items.iter().filter(|i| **i != InkBarItem::Rule).count(),
            rules: items.iter().filter(|i| **i == InkBarItem::Rule).count(),
            extra: 0.0,
        }
    }

    /// The view bar's content.
    fn view_bar_content() -> BarContent {
        BarContent {
            buttons: VIEW_BAR.iter().filter(|(c, _)| c.is_some()).count(),
            rules: VIEW_BAR.iter().filter(|(c, _)| c.is_none()).count(),
            extra: 0.0,
        }
    }

    /// The room the ink bar has over `screen`: over the normal view, with the view tools bar
    /// open, the strip that bar stands in is left to it.
    fn ink_room(&self, screen: Rect) -> Rect {
        let view = self.bar_place(Bar::View);
        if !(self.normal_host() && view.open) {
            return screen;
        }
        let size = bar_size(
            Self::view_bar_content(),
            view.edge.upright(),
            self.bar_metrics(),
            view.folded,
        );
        let strip = BAR_MARGIN
            + match view.edge {
                Edge::Left | Edge::Right => size.x,
                Edge::Top | Edge::Bottom => size.y,
            };
        match view.edge {
            Edge::Left => Rect::from_min_max(screen.min + vec2(strip, 0.0), screen.max),
            Edge::Right => Rect::from_min_max(screen.min, screen.max - vec2(strip, 0.0)),
            Edge::Top => Rect::from_min_max(screen.min + vec2(0.0, strip), screen.max),
            Edge::Bottom => Rect::from_min_max(screen.min, screen.max - vec2(0.0, strip)),
        }
    }

    /// The items the ink bar shows over `room`: all of them, or with the aids and the
    /// history's ends behind 「더 보기」 when the whole bar fits along no edge of it.
    fn ink_items(&self, room: Rect) -> &'static [InkBarItem] {
        let whole = Self::ink_bar_content(&INK_BAR);
        let m = self.bar_metrics();
        let fits = |upright: bool| {
            let size = bar_size(whole, upright, m, false);
            match upright {
                true => size.y <= room.height() - 2.0 * BAR_MARGIN,
                false => size.x <= room.width() - 2.0 * BAR_MARGIN,
            }
        };
        match fits(true) || fits(false) {
            true => &INK_BAR,
            false => &INK_BAR_FIT,
        }
    }

    /// The show tools bar's content: with touch input 「쇼 마침」 first, named.
    fn controls_content(&self, ctx: &Context) -> BarContent {
        let extra = match self.touch_input {
            true => named_extra(
                ctx,
                self.l10n.text(Command::EndShow.spec().label).as_str(),
                self.bar_metrics(),
            ),
            false => 0.0,
        };
        BarContent {
            buttons: BAR.len() + usize::from(self.touch_input),
            rules: 0,
            extra,
        }
    }

    /// The content of `bar` over `screen`.
    fn content_of(&self, ctx: &Context, bar: Bar, screen: Rect) -> BarContent {
        match bar {
            Bar::Controls => self.controls_content(ctx),
            Bar::Ink => Self::ink_bar_content(self.ink_items(self.ink_room(screen))),
            Bar::View => Self::view_bar_content(),
        }
    }

    /// Whether the bar `bar` is open in the settings.
    pub(crate) fn bar_open(&self, bar: Bar) -> bool {
        self.bar_place(bar).open
    }

    /// Opens or closes the bar `bar`; with touch input the show tools bar folds instead of
    /// closing, so it can always be reached. Closing the normal view's ink bar turns its
    /// drawing tool off.
    pub(crate) fn toggle_bar(&mut self, bar: Bar) {
        let open = !self.bar_open(bar);
        let normal = self.normal_host();
        self.change_settings(|s| bar.place_mut(s, normal).open = open);
        if !open && normal && bar == Bar::Ink {
            self.draw_off();
        }
    }

    fn act_on_bar(&mut self, bar: Bar, action: BarAction) {
        let touch = self.touch_input;
        let normal = self.normal_host();
        if action == BarAction::TouchDraw {
            self.change_settings(|s| s.touch_draw = !s.touch_draw);
            return;
        }
        self.change_settings(|s| {
            let place = bar.place_mut(s, normal);
            match action {
                BarAction::Dock(edge) => {
                    place.edge = edge;
                    place.folded = false;
                }
                BarAction::Pin => place.pinned = !place.pinned,
                BarAction::Fold => place.folded = true,
                BarAction::Close if touch && bar == Bar::Controls => place.folded = true,
                BarAction::Close => place.open = false,
                BarAction::TouchDraw => {}
            }
        });
        if action == BarAction::Close && normal && bar == Bar::Ink {
            self.draw_off();
        }
    }

    /// The grip being dragged now, in the show or over the normal view.
    fn bar_drag(&self) -> Option<BarDrag> {
        match self.normal_host() {
            true => self.draw_drag,
            false => self.show.as_ref().and_then(|s| s.bar_drag),
        }
    }

    fn set_bar_drag(&mut self, drag: Option<BarDrag>) {
        match self.normal_host() {
            true => self.draw_drag = drag,
            false => {
                if let Some(show) = &mut self.show {
                    show.bar_drag = drag;
                }
            }
        }
    }

    /// Both bars while they show over `screen` with the slide fitted at `slide`; `shown` says
    /// whether the show tools would show now. Answers the command pressed and whether the
    /// pointer stands over a bar. Over the normal view the bars are the ink tools bar and the
    /// view tools bar, which show while they are open.
    pub(crate) fn show_bars(
        &mut self,
        ctx: &Context,
        screen: Rect,
        slide: Rect,
        shown: bool,
    ) -> (Option<Command>, bool) {
        let mut pressed = None;
        let mut over = false;
        let other = match self.normal_host() {
            true => Bar::View,
            false => Bar::Controls,
        };
        let shown = shown || self.normal_host();
        // The ink bar steps clear of where the other bar stands.
        let placed = self.placed(other, screen);
        let avoid = (placed.open && (shown || placed.pinned))
            .then(|| self.bar_rect_of(ctx, other, placed, screen, slide));
        for bar in [Bar::Ink, other] {
            let place = self.placed(bar, screen);
            if !place.open || !(shown || place.pinned) {
                continue;
            }
            let avoid = avoid.filter(|_| bar == Bar::Ink);
            let (command, hovered) = self.draw_bar(ctx, bar, place, screen, slide, avoid);
            pressed = pressed.or(command);
            over |= hovered;
        }
        (pressed, over)
    }

    /// Where `bar` at `place` stands on `screen`.
    fn bar_rect_of(
        &self,
        ctx: &Context,
        bar: Bar,
        place: BarPlace,
        screen: Rect,
        slide: Rect,
    ) -> Rect {
        let content = self.content_of(ctx, bar, screen);
        let size = bar_size(
            content,
            place.edge.upright(),
            self.bar_metrics(),
            place.folded,
        );
        let band = (self.touch_input && !self.normal_host()).then_some(slide);
        let area = match bar {
            Bar::Ink => self.ink_room(screen),
            _ => screen,
        };
        bar_rect(area, &place, size, band)
    }

    /// The bar `bar` alone, as [`Viewer::show_bars`] draws it.
    pub(crate) fn show_bars_only(
        &mut self,
        ctx: &Context,
        bar: Bar,
        screen: Rect,
        slide: Rect,
        shown: bool,
    ) -> (Option<Command>, bool) {
        let place = self.placed(bar, screen);
        if !place.open || !(shown || place.pinned) {
            return (None, false);
        }
        self.draw_bar(ctx, bar, place, screen, slide, None)
    }

    /// The place `bar` stands at now: where a drag of its grip would drop it, or its setting,
    /// along another edge when it does not fit along its own on `screen`.
    fn placed(&self, bar: Bar, screen: Rect) -> BarPlace {
        let mut place = self.bar_place(bar);
        if let Some(drag) = self.bar_drag()
            && drag.bar == bar
        {
            place.edge = drag.edge;
            place.along = drag.along;
            place.folded = false;
        }
        let content = match bar {
            // The show tools bar's named 「쇼 마침」 is left out: it fits wherever it stood.
            Bar::Controls | Bar::View => return place,
            Bar::Ink => Self::ink_bar_content(self.ink_items(self.ink_room(screen))),
        };
        fitting(place, content, self.ink_room(screen), self.bar_metrics())
    }

    fn draw_bar(
        &mut self,
        ctx: &Context,
        bar: Bar,
        place: BarPlace,
        screen: Rect,
        slide: Rect,
        avoid: Option<Rect>,
    ) -> (Option<Command>, bool) {
        let upright = place.edge.upright();
        let content = self.content_of(ctx, bar, screen);
        let mut rect = self.bar_rect_of(ctx, bar, place, screen, slide);
        if let Some(other) = avoid {
            rect = clear_of(rect, other, self.ink_room(screen), upright);
        }
        let m = self.bar_metrics();
        let across = bar_size(content, false, m, false);
        let standing = bar_size(content, true, m, false);
        let name = self.l10n.text(match bar {
            Bar::Controls => VIEWER_COMMAND_TOOLS_BAR,
            Bar::Ink => VIEWER_COMMAND_INK_BAR,
            Bar::View => VIEWER_COMMAND_VIEW_BAR,
        });
        let drawn = ShowBar::new(bar.id(), rect, upright, m)
            .named(name)
            .show(ctx, |ui| {
                let grip = ui.add(BarGrip::new(
                    &self.look,
                    upright,
                    m,
                    self.l10n.text(VIEWER_SHOW_BAR_GRIP),
                ));
                let mut pressed = self.grip_input(&grip, bar, place, screen, across, standing);
                if !place.folded {
                    let command = match bar {
                        Bar::Controls => self.controls_buttons(ui),
                        Bar::Ink => {
                            self.ink_buttons(ui, upright, self.ink_items(self.ink_room(screen)))
                        }
                        Bar::View => self.view_buttons(ui, upright),
                    };
                    pressed = pressed.or(command);
                }
                pressed
            });
        (drawn.inner, drawn.response.contains_pointer())
    }

    /// What the grip `grip` of `bar` did: a drag moves the bar to the edge it is dropped
    /// nearest, a press unfolds a folded bar and otherwise opens the bar menu.
    fn grip_input(
        &mut self,
        grip: &Response,
        bar: Bar,
        place: BarPlace,
        screen: Rect,
        across: Vec2,
        standing: Vec2,
    ) -> Option<Command> {
        let normal = self.normal_host();
        if grip.dragged()
            && let Some(at) = grip.interact_pointer_pos()
        {
            let (edge, along) = dropped_place(screen, at, across, standing);
            self.set_bar_drag(Some(BarDrag { bar, edge, along }));
        }
        if grip.drag_stopped()
            && let Some(drag) = self.bar_drag()
        {
            self.set_bar_drag(None);
            self.change_settings(|s| {
                let p = drag.bar.place_mut(s, normal);
                p.edge = drag.edge;
                p.along = drag.along;
                p.folded = false;
            });
            return None;
        }
        if place.folded {
            if grip.clicked() {
                self.change_settings(|s| bar.place_mut(s, normal).folded = false);
            }
            return None;
        }
        if let Some(action) = self.bar_menu(grip, bar, place) {
            self.act_on_bar(bar, action);
        }
        None
    }

    /// The bar menu under the grip `grip` (mockup `VWB_MENU`): the four edges │ 「고정」 │
    /// 「접기」 · 「닫기」; a touch screen's show tools bar offers no 「닫기」. The normal view's
    /// bars hide never, so their menu has no 「고정」, and the ink bar's has 「터치로 그리기」 with
    /// touch input.
    fn bar_menu(&self, grip: &Response, bar: Bar, place: BarPlace) -> Option<BarAction> {
        let item = |key, checked: Option<bool>, enabled: bool| ShowMenuRow::Item {
            text: self.l10n.text(key),
            shortcut: None,
            checked,
            enabled,
        };
        let mut actions: Vec<Option<BarAction>> = Vec::new();
        let mut rows = Vec::new();
        for (edge, key) in [
            (Edge::Top, VIEWER_SHOW_BAR_TO_TOP),
            (Edge::Bottom, VIEWER_SHOW_BAR_TO_BOTTOM),
            (Edge::Left, VIEWER_SHOW_BAR_TO_LEFT),
            (Edge::Right, VIEWER_SHOW_BAR_TO_RIGHT),
        ] {
            rows.push(item(key, None, place.edge != edge));
            actions.push(Some(BarAction::Dock(edge)));
        }
        rows.push(ShowMenuRow::Separator);
        actions.push(None);
        if !self.normal_host() {
            rows.push(item(VIEWER_SHOW_BAR_PIN, Some(place.pinned), true));
            actions.push(Some(BarAction::Pin));
            rows.push(ShowMenuRow::Separator);
            actions.push(None);
        } else if self.touch_input && bar == Bar::Ink {
            rows.push(item(
                VIEWER_DRAW_TOUCH,
                Some(self.settings.touch_draw),
                true,
            ));
            actions.push(Some(BarAction::TouchDraw));
            rows.push(ShowMenuRow::Separator);
            actions.push(None);
        }
        rows.push(item(VIEWER_SHOW_BAR_FOLD, None, true));
        actions.push(Some(BarAction::Fold));
        if !(self.touch_input && bar == Bar::Controls) {
            rows.push(item(VIEWER_SHOW_BAR_CLOSE, None, true));
            actions.push(Some(BarAction::Close));
        }
        // A press opens the menu as a menu button does; with touch input only a long press
        // does (viewer.md 「보기」 막대 손잡이).
        let pressed = match self.touch_input {
            true => long_press_menu(&self.look, grip, &rows),
            false => show_menu(&self.look, grip, &rows),
        };
        match pressed? {
            ShowMenuPressed::Row(i) => actions.get(i).copied().flatten(),
            _ => None,
        }
    }

    /// The show tools bar's buttons: with touch input 「쇼 마침」 named first, then PowerPoint's
    /// seven; the command pressed.
    fn controls_buttons(&mut self, ui: &mut Ui) -> Option<Command> {
        let mut pressed = None;
        if self.touch_input {
            let spec = Command::EndShow.spec();
            if let Some(icon) = spec.icon {
                let m = self.bar_metrics();
                let button = ShowToolButton::new(&self.look, icon, self.l10n.text(spec.label))
                    .metrics(m)
                    .named(true)
                    .enabled(self.enabled(Command::EndShow));
                if ui.add(button).clicked() {
                    pressed = Some(Command::EndShow);
                }
            }
        }
        self.show_tool_buttons(ui).or(pressed)
    }

    /// The view tools bar's buttons (mockup `VWN_VIEW`): the slide steps │ the zoom │ the show
    /// from the slide shown; the command pressed.
    fn view_buttons(&mut self, ui: &mut Ui, upright: bool) -> Option<Command> {
        let mut pressed = None;
        for (command, icon) in VIEW_BAR {
            let (Some(command), Some(icon)) = (command, icon) else {
                ui.add(BarRule::new(upright, self.bar_metrics().button));
                continue;
            };
            let button =
                ShowToolButton::new(&self.look, icon, self.l10n.text(command.spec().label))
                    .metrics(self.bar_metrics())
                    .enabled(self.enabled(command));
            if ui.add(button).clicked() {
                pressed = Some(command);
            }
        }
        pressed
    }

    /// The ink tools bar's buttons (mockup `VWB_INK`) as `items` give them; the command
    /// pressed. A colour or a width picked is applied here; a tool's button pressed while the
    /// tool is on turns it off.
    fn ink_buttons(&mut self, ui: &mut Ui, upright: bool, items: &[InkBarItem]) -> Option<Command> {
        let mut pressed = None;
        for item in items {
            let command = match *item {
                InkBarItem::Rule => {
                    ui.add(BarRule::new(upright, self.bar_metrics().button));
                    continue;
                }
                InkBarItem::Dot => {
                    let (color, width) = self.ink_dot();
                    // Whether the picker was open in the last frame: the button draws pressed.
                    let open_key = Id::unique("slideglance-ink-picker-open");
                    let open = ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(open_key))
                        .unwrap_or(false);
                    let response = ui.add(
                        InkDotButton::new(
                            color,
                            PEN_WIDTHS[width_index(width)] * DOT_SCALE,
                            self.bar_metrics(),
                            self.l10n.text(VIEWER_SHOW_COLOR_WIDTH),
                        )
                        .on(open),
                    );
                    self.ink_picker(&response);
                    let now_open =
                        Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
                    ui.ctx().data_mut(|d| d.insert_temp(open_key, now_open));
                    continue;
                }
                InkBarItem::More => {
                    let response = ui.add(
                        ShowToolButton::new(
                            &self.look,
                            Icon::MoreHorizontal,
                            self.l10n.text(VIEWER_DRAW_MORE),
                        )
                        .metrics(self.bar_metrics()),
                    );
                    if let Some(command) = self.ink_more(&response) {
                        pressed = Some(command);
                    }
                    continue;
                }
                InkBarItem::Button(command) => command,
            };
            let spec = command.spec();
            let Some(icon) = spec.icon else {
                continue;
            };
            let m = self.bar_metrics();
            let on = self.tool_on(command);
            let button = ShowToolButton::new(&self.look, icon, self.l10n.text(spec.label))
                .metrics(m)
                .enabled(self.enabled(command))
                .toggled(self.tool_state(command));
            if ui.add(button).clicked() {
                pressed = Some(match (on, command) {
                    (true, Command::Pen | Command::Pencil | Command::Highlighter)
                    | (
                        true,
                        Command::Eraser
                        | Command::PartEraser
                        | Command::SegmentEraser
                        | Command::InkSelect,
                    ) => Command::PenOff,
                    _ => command,
                });
            }
        }
        pressed
    }

    /// The menu under 「더 보기」 of the ink tools bar: the aids and the replay and clearing
    /// the bar leaves out where it does not fit; the command pressed.
    fn ink_more(&self, response: &Response) -> Option<Command> {
        let ctx = response.ctx.clone();
        let mut commands: Vec<Option<Command>> = Vec::new();
        let rows: Vec<ShowMenuRow> = INK_BAR_MORE
            .iter()
            .map(|c| match c {
                Some(command) => {
                    commands.push(Some(*command));
                    ShowMenuRow::Item {
                        text: self.l10n.text(command.spec().label),
                        shortcut: shortcut_text(&self.l10n, *command, Notation::of(&ctx)),
                        checked: self.checked_tool(*command),
                        enabled: self.enabled(*command),
                    }
                }
                None => {
                    commands.push(None);
                    ShowMenuRow::Separator
                }
            })
            .collect();
        match tool_menu(&self.look, response, self.menu_kind(), false, &rows)? {
            ShowMenuPressed::Row(i) => commands.get(i).copied().flatten(),
            _ => None,
        }
    }

    /// Whether the checkable tool `command` of a menu is on, as a check mark; `None` where it
    /// has none.
    fn checked_tool(&self, command: Command) -> Option<bool> {
        matches!(
            command,
            Command::StraightLine | Command::Ruler | Command::ShapeRecognition
        )
        .then(|| self.tool_on(command))
    }

    /// The show toolbars' metrics at the size the settings keep, the device's own when none.
    pub(crate) fn bar_metrics(&self) -> BarMetrics {
        let size = self
            .settings
            .show_bars
            .size
            .unwrap_or(BarSize::default_for(self.touch_input));
        BarMetrics::of(size, self.touch_input)
    }

    /// The colour and the width the 「색과 굵기」 dot shows: the tool's own (the highlighter's
    /// for the highlighter, the pen's otherwise).
    fn ink_dot(&self) -> (InkColor, Width) {
        let Some(tools) = self.tools() else {
            return (InkColor::Menu(0), Width::Medium);
        };
        let color = match tools.tool {
            Tool::Highlighter => tools.highlighter,
            _ => tools.pen,
        };
        (color, tools.width)
    }

    /// The 「색과 굵기」 picker under its button `response` (mockup `VWB_PICK`): the colours, the
    /// widths and the part eraser's sizes. A colour or a width picked goes to the tool on (the
    /// pen when none draws) and is kept in the settings; a size goes to the part eraser.
    fn ink_picker(&mut self, response: &Response) {
        let ctx = response.ctx.clone();
        let (chosen, width) = match self.tools() {
            Some(t) => {
                let c = match t.tool {
                    Tool::Highlighter => t.highlighter,
                    _ => t.pen,
                };
                (
                    match c {
                        InkColor::Menu(i) => i,
                        InkColor::Rgb(..) => usize::MAX,
                    },
                    t.width,
                )
            }
            None => (0, Width::Medium),
        };
        let size = self.settings.eraser_size;
        let effect = self
            .show_ink()
            .and_then(|t| t.effect)
            .and_then(|e| EFFECT_PENS.iter().position(|p| *p == e))
            .unwrap_or(usize::MAX);
        let rows = vec![
            self.colors_row(chosen),
            ShowMenuRow::Effects {
                text: self.l10n.text(VIEWER_SHOW_INK_EFFECTS),
                effects: EFFECT_NAMES.iter().map(|k| self.l10n.text(*k)).collect(),
                chosen: effect,
            },
            self.widths_row(width),
            ShowMenuRow::Sizes {
                text: self.l10n.text(VIEWER_SHOW_ERASER_SIZE),
                sizes: [
                    VIEWER_SHOW_ERASER_SMALL,
                    VIEWER_SHOW_ERASER_MEDIUM,
                    VIEWER_SHOW_ERASER_LARGE,
                ]
                .iter()
                .map(|k| self.l10n.text(*k))
                .collect(),
                chosen: EraserSize::ALL.iter().position(|s| *s == size).unwrap_or(1),
            },
        ];
        let _ = &ctx;
        match tool_menu(&self.look, response, self.menu_kind(), false, &rows) {
            Some(ShowMenuPressed::Color(i)) => self.pick_color(i),
            Some(ShowMenuPressed::Width(i)) => {
                if let Some(w) = Width::ALL.get(i).copied() {
                    self.pick_width(w);
                }
            }
            Some(ShowMenuPressed::Effect(i)) => {
                if let (Some(effect), Some(tools)) = (EFFECT_PENS.get(i).copied(), self.tools_mut())
                {
                    tools.effect = Some(effect);
                    tools.choose(Tool::Pen, false);
                }
            }
            Some(ShowMenuPressed::Size(i)) => {
                if let Some(s) = EraserSize::ALL.get(i).copied() {
                    self.change_settings(|st| st.eraser_size = s);
                }
            }
            _ => {}
        }
    }

    /// The colour `index` of the six picked: the highlighter's while the highlighter is on, the
    /// pen's otherwise, which turns the pen on when no drawing tool is; kept in the settings.
    pub(crate) fn pick_color(&mut self, index: usize) {
        let Some(colour) = InkColour::ALL.get(index).copied() else {
            return;
        };
        let Some(tools) = self.tools_mut() else {
            return;
        };
        if tools.tool == Tool::Highlighter {
            tools.highlighter = InkColor::Menu(index);
            self.change_settings(|s| s.highlighter_colour = Some(colour));
            return;
        }
        tools.pen = InkColor::Menu(index);
        // A colour picked gives the plain pen back from an effect pen; the pencil takes it.
        if tools.effect != Some(InkEffect::Pencil) {
            tools.effect = None;
        }
        if tools.tool != Tool::Pen {
            tools.choose(Tool::Pen, false);
        }
        self.change_settings(|s| s.pen_colour = colour);
    }

    /// The width `width` picked for the pen and the highlighter, which turns the pen on when no
    /// drawing tool is; kept in the settings.
    pub(crate) fn pick_width(&mut self, width: Width) {
        let Some(tools) = self.tools_mut() else {
            return;
        };
        tools.width = width;
        if tools.tool != Tool::Pen && tools.tool != Tool::Highlighter {
            tools.choose(Tool::Pen, false);
        }
        self.change_settings(|s| s.pen_width = width);
    }
}

/// How many times a width's menu dot the 「색과 굵기」 dot is.
const DOT_SCALE: f32 = 1.6;

fn width_index(width: Width) -> usize {
    Width::ALL.iter().position(|w| *w == width).unwrap_or(1)
}
