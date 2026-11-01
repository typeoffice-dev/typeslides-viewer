//! The show's two toolbars (viewer.md 「쇼 도구 막대와 잉크 도구 막대」): the show tools bar of
//! PowerPoint's seven buttons and the ink tools bar, each along a screen edge the settings keep,
//! with a grip that moves it to another edge, opens its menu (the four edges │ 「고정」 │
//! 「접기」 · 「닫기」) and unfolds it when folded; the ink bar's 「색과 굵기」 picker.
//!
//! A bar that is not pinned shows while the show tools would (crate::show_tools); a pinned one
//! shows while the show does. A bar closed shows again from 「기타 슬라이드 쇼 옵션」 or its key.
//! Every change of place, pin, fold or opening is kept in the settings at once.
//!
//! Live editing: the bars draw no slide; a writer's edit leaves them as they are.

use egui::{Context, Id, Popup, Rect, Response, Ui, Vec2};
use slideglance_l10n::Key as TextKey;
use slideglance_look::tokens::show::PEN_WIDTHS;
use slideglance_look::widgets::MenuKind;

use crate::Viewer;
use crate::commands::Command;
use crate::components::{
    BarContent, BarGrip, BarMetrics, BarRule, InkDotButton, ShowBar, ShowMenuPressed, ShowMenuRow,
    ShowToolButton, bar_rect, bar_size, clear_of, dropped_place, fitting, named_extra, show_menu,
    tool_menu,
};
use crate::keys::{
    VIEWER_SHOW_BAR_CLOSE, VIEWER_SHOW_BAR_FOLD, VIEWER_SHOW_BAR_GRIP, VIEWER_SHOW_BAR_PIN,
    VIEWER_SHOW_BAR_TO_BOTTOM, VIEWER_SHOW_BAR_TO_LEFT, VIEWER_SHOW_BAR_TO_RIGHT,
    VIEWER_SHOW_BAR_TO_TOP, VIEWER_SHOW_COLOR_WIDTH, VIEWER_SHOW_EFFECT_BRONZE,
    VIEWER_SHOW_EFFECT_GALAXY, VIEWER_SHOW_EFFECT_GOLD, VIEWER_SHOW_EFFECT_LAVA,
    VIEWER_SHOW_EFFECT_OCEAN, VIEWER_SHOW_EFFECT_RAINBOW, VIEWER_SHOW_EFFECT_ROSE_GOLD,
    VIEWER_SHOW_EFFECT_SILVER, VIEWER_SHOW_ERASER_LARGE, VIEWER_SHOW_ERASER_MEDIUM,
    VIEWER_SHOW_ERASER_SIZE, VIEWER_SHOW_ERASER_SMALL, VIEWER_SHOW_INK_EFFECTS,
};
use crate::settings::{BarPlace, BarSize, Edge, EraserSize, InkColour, ShowBars};
use crate::show_ink::{EFFECT_PENS, InkColor, Tool, Width};
use slideglance_model::ink::InkEffect;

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
}

/// The ink tools bar's items (mockup `VWB_INK`).
pub(crate) const INK_BAR: [InkBarItem; 17] = [
    InkBarItem::Button(Command::Pen),
    InkBarItem::Button(Command::Pencil),
    InkBarItem::Button(Command::Highlighter),
    InkBarItem::Button(Command::Eraser),
    InkBarItem::Button(Command::PartEraser),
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

/// One of the show's two bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bar {
    /// The show tools bar.
    Controls,
    /// The ink tools bar.
    Ink,
}

impl Bar {
    fn place(self, bars: &ShowBars) -> BarPlace {
        match self {
            Bar::Controls => bars.controls,
            Bar::Ink => bars.ink,
        }
    }

    fn place_mut(self, bars: &mut ShowBars) -> &mut BarPlace {
        match self {
            Bar::Controls => &mut bars.controls,
            Bar::Ink => &mut bars.ink,
        }
    }

    fn id(self) -> Id {
        match self {
            Bar::Controls => Id::unique("slideglance-show-tools"),
            Bar::Ink => Id::unique("slideglance-ink-tools"),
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
}

impl Viewer {
    /// The ink bar's content, to size it.
    fn ink_bar_content() -> BarContent {
        BarContent {
            buttons: INK_BAR.iter().filter(|i| **i != InkBarItem::Rule).count(),
            rules: INK_BAR.iter().filter(|i| **i == InkBarItem::Rule).count(),
            extra: 0.0,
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

    /// Whether the bar `bar` is open in the settings.
    pub(crate) fn bar_open(&self, bar: Bar) -> bool {
        bar.place(&self.settings.show_bars).open
    }

    /// Opens or closes the bar `bar`; with touch input the show tools bar folds instead of
    /// closing, so it can always be reached.
    pub(crate) fn toggle_bar(&mut self, bar: Bar) {
        let open = !self.bar_open(bar);
        self.change_settings(|s| bar.place_mut(&mut s.show_bars).open = open);
    }

    fn act_on_bar(&mut self, bar: Bar, action: BarAction) {
        let touch = self.touch_input;
        self.change_settings(|s| {
            let place = bar.place_mut(&mut s.show_bars);
            match action {
                BarAction::Dock(edge) => {
                    place.edge = edge;
                    place.folded = false;
                }
                BarAction::Pin => place.pinned = !place.pinned,
                BarAction::Fold => place.folded = true,
                BarAction::Close if touch && bar == Bar::Controls => place.folded = true,
                BarAction::Close => place.open = false,
            }
        });
    }

    /// Both bars while they show over `screen` with the slide fitted at `slide`; `shown` says
    /// whether the show tools would show now. Answers the command pressed and whether the
    /// pointer stands over a bar.
    pub(crate) fn show_bars(
        &mut self,
        ctx: &Context,
        screen: Rect,
        slide: Rect,
        shown: bool,
    ) -> (Option<Command>, bool) {
        let mut pressed = None;
        let mut over = false;
        // The ink bar steps clear of where the show tools bar stands.
        let controls = self.placed(Bar::Controls, screen);
        let avoid = (controls.open && (shown || controls.pinned))
            .then(|| self.bar_rect_of(ctx, Bar::Controls, controls, screen, slide));
        for bar in [Bar::Ink, Bar::Controls] {
            let place = self.placed(bar, screen);
            if !place.open || !(shown || place.pinned) {
                continue;
            }
            let other = avoid.filter(|_| bar == Bar::Ink);
            let (command, hovered) = self.draw_bar(ctx, bar, place, screen, slide, other);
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
        let content = match bar {
            Bar::Controls => self.controls_content(ctx),
            Bar::Ink => Self::ink_bar_content(),
        };
        let size = bar_size(
            content,
            place.edge.upright(),
            self.bar_metrics(),
            place.folded,
        );
        bar_rect(screen, &place, size, self.touch_input.then_some(slide))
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
        let mut place = bar.place(&self.settings.show_bars);
        if let Some(drag) = self.show.as_ref().and_then(|s| s.bar_drag)
            && drag.bar == bar
        {
            place.edge = drag.edge;
            place.along = drag.along;
            place.folded = false;
        }
        let content = match bar {
            // The show tools bar's named 「쇼 마침」 is left out: it fits wherever it stood.
            Bar::Controls => return place,
            Bar::Ink => Self::ink_bar_content(),
        };
        fitting(place, content, screen, self.bar_metrics())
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
        let content = match bar {
            Bar::Controls => self.controls_content(ctx),
            Bar::Ink => Self::ink_bar_content(),
        };
        let mut rect = self.bar_rect_of(ctx, bar, place, screen, slide);
        if let Some(other) = avoid {
            rect = clear_of(rect, other, screen, upright);
        }
        let m = self.bar_metrics();
        let across = bar_size(content, false, m, false);
        let standing = bar_size(content, true, m, false);
        let drawn = ShowBar::new(bar.id(), rect, upright, m).show(ctx, |ui| {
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
                    Bar::Ink => self.ink_buttons(ui, upright),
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
        if grip.dragged()
            && let Some(at) = grip.interact_pointer_pos()
        {
            let (edge, along) = dropped_place(screen, at, across, standing);
            if let Some(show) = &mut self.show {
                show.bar_drag = Some(BarDrag { bar, edge, along });
            }
        }
        if grip.drag_stopped()
            && let Some(drag) = self.show.as_mut().and_then(|s| s.bar_drag.take())
        {
            self.change_settings(|s| {
                let p = drag.bar.place_mut(&mut s.show_bars);
                p.edge = drag.edge;
                p.along = drag.along;
                p.folded = false;
            });
            return None;
        }
        if place.folded {
            if grip.clicked() {
                self.change_settings(|s| bar.place_mut(&mut s.show_bars).folded = false);
            }
            return None;
        }
        if let Some(action) = self.bar_menu(grip, bar, place) {
            self.act_on_bar(bar, action);
        }
        None
    }

    /// The bar menu under the grip `grip` (mockup `VWB_MENU`): the four edges │ 「고정」 │
    /// 「접기」 · 「닫기」; a touch screen's show tools bar offers no 「닫기」.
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
        rows.push(item(VIEWER_SHOW_BAR_PIN, Some(place.pinned), true));
        actions.push(Some(BarAction::Pin));
        rows.push(ShowMenuRow::Separator);
        actions.push(None);
        rows.push(item(VIEWER_SHOW_BAR_FOLD, None, true));
        actions.push(Some(BarAction::Fold));
        if !(self.touch_input && bar == Bar::Controls) {
            rows.push(item(VIEWER_SHOW_BAR_CLOSE, None, true));
            actions.push(Some(BarAction::Close));
        }
        // A press opens the menu as a menu button does; a long touch opens it too.
        if grip.long_touched() {
            Popup::open_id(&grip.ctx, Popup::default_response_id(grip));
        }
        match show_menu(&self.look, grip, &rows)? {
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

    /// The ink tools bar's buttons (mockup `VWB_INK`); the command pressed. A colour or a width
    /// picked is applied here.
    fn ink_buttons(&mut self, ui: &mut Ui, upright: bool) -> Option<Command> {
        let mut pressed = None;
        for item in INK_BAR {
            let command = match item {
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
                InkBarItem::Button(command) => command,
            };
            let spec = command.spec();
            let Some(icon) = spec.icon else {
                continue;
            };
            let m = self.bar_metrics();
            let button = ShowToolButton::new(&self.look, icon, self.l10n.text(spec.label))
                .metrics(m)
                .enabled(self.enabled(command))
                .on(self.tool_on(command));
            if ui.add(button).clicked() {
                pressed = Some(command);
            }
        }
        pressed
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
        let Some(tools) = self.show_ink() else {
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
        let (chosen, width) = match self.show_ink() {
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
        match tool_menu(&self.look, response, MenuKind::Dark, false, &rows) {
            Some(ShowMenuPressed::Color(i)) => self.pick_color(i),
            Some(ShowMenuPressed::Width(i)) => {
                if let Some(w) = Width::ALL.get(i).copied() {
                    self.pick_width(w);
                }
            }
            Some(ShowMenuPressed::Effect(i)) => {
                if let (Some(effect), Some(tools)) =
                    (EFFECT_PENS.get(i).copied(), self.show_ink_mut())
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
        let Some(tools) = self.show_ink_mut() else {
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
        let Some(tools) = self.show_ink_mut() else {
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
