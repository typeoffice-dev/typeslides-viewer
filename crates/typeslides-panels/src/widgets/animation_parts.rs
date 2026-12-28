//! The animation pane's shared widgets (viewer.md 「애니메이션 창」): the order tag a shape with
//! an animation carries on the slide, an effect's row, the heading above the effects a click on a
//! shape starts, the class icon and colour, and the edit
//! controls (remove, earlier and later buttons, the add list, the start and direction lists, the
//! delay and duration fields). The viewer's pane and the editor's pane each compose their own pane
//! from these (mockup `vaTags`, `vaRow`, `vaeBar`, `vaeAdd`, `vaeField`, `vaeFold`).

use crate::tokens::animations as a;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Layout, Margin, Pos2, Rect,
    Response, RichText, Role, Sense, Shape, Stroke, Ui, UiBuilder, Widget, WidgetInfo, pos2, vec2,
};
use typecore_l10n::{SHOWN_LINE, ScreenText, shown};
use typecore_look::fonts::bold;
use typecore_look::palette::colors;
use typecore_look::tokens::{DISABLED_OPACITY, LINE_WIDTH, dropdown, radio};
use typecore_look::widgets::{Checkbox, Dropdown, FoldSection, Radio, TextField, ToolbarButton};
use typecore_look::{Icon, IconSize, Look};
use typeslides_model::effects::{EffectClass, EffectStart};

/// The icon an effect of `class` carries.
#[must_use]
pub fn class_icon(class: EffectClass) -> Icon {
    match class {
        EffectClass::Entrance => Icon::Star,
        EffectClass::Emphasis => Icon::StarEmphasis,
        EffectClass::Exit => Icon::StarOff,
        EffectClass::MotionPath => Icon::ArrowFlowUpRight,
        EffectClass::Media => Icon::Play,
        EffectClass::Other => Icon::Star,
    }
}

/// The colour an effect's icon is drawn in by its class: green for an entrance, yellow for an
/// emphasis, red for an exit and for a motion path the blue of the selection.
#[must_use]
pub fn class_color(class: EffectClass) -> Color32 {
    match class {
        EffectClass::Entrance => a::ENTRANCE,
        EffectClass::Emphasis => a::EMPHASIS,
        EffectClass::Exit => a::EXIT,
        EffectClass::MotionPath => a::PATH,
        EffectClass::Media | EffectClass::Other => a::OTHER,
    }
}

/// What an order tag shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagMark {
    /// The click step the effect belongs to, 0 for one that starts with the slide.
    Step(u32),
    /// A bolt: a trigger starts the effect, a click on a shape or a bookmark of a media.
    Trigger,
}

impl TagMark {
    /// The width a tag showing it takes.
    #[must_use]
    pub fn width(self) -> f32 {
        let digits = match self {
            TagMark::Step(step) => step.to_string().len() as f32,
            TagMark::Trigger => 1.0,
        };
        a::TAG_MIN_WIDTH + (digits - 1.0) * a::TAG_DIGIT
    }
}

/// The small box a shape with an animation carries at its top left, with the number of its
/// effect's click step or a bolt in it.
#[derive(Debug)]
pub struct AnimationTag {
    mark: TagMark,
    name: ScreenText,
    lit: bool,
}

impl AnimationTag {
    /// The tag showing `mark`, named `name` to a screen reader.
    #[must_use]
    pub fn new(mark: TagMark, name: ScreenText) -> Self {
        AnimationTag {
            mark,
            name,
            lit: false,
        }
    }

    /// Whether its shape is selected.
    #[must_use]
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }
}

impl Widget for AnimationTag {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = colors(ui);
        let size = vec2(self.mark.width(), a::TAG_HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let edge = match self.lit {
            true => p.accent,
            false => a::TAG_EDGE,
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(a::TAG_RADIUS),
            a::TAG_FILL,
            Stroke::new(LINE_WIDTH, edge),
            egui::StrokeKind::Inside,
        );
        match self.mark {
            TagMark::Step(step) => {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    step.to_string(),
                    FontId::new(a::TAG_TEXT, FontFamily::Proportional),
                    a::TAG_INK,
                );
            }
            TagMark::Trigger => {
                for half in bolt(rect.center()) {
                    painter.add(Shape::convex_polygon(half, a::TAG_INK, Stroke::NONE));
                }
            }
        }
        let name = self.name.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, name.clone()));
        response
    }
}

/// The two triangles of a bolt standing on `center`: one hangs from its top, the other rises
/// from its foot, and they overlap in the middle.
fn bolt(center: Pos2) -> [Vec<Pos2>; 2] {
    let [w, h] = a::TAG_BOLT;
    let at = |x: f32, y: f32| pos2(center.x + (x - 0.5) * w, center.y + (y - 0.5) * h);
    [
        vec![at(0.7, 0.0), at(0.6, 0.58), at(0.0, 0.58)],
        vec![at(0.3, 1.0), at(0.4, 0.42), at(1.0, 0.42)],
    ]
}

/// The places of the tags of one shape whose top left is `corner`: they stand one under another,
/// right-aligned `TAG_OFFSET` left of the shape, the first at its top.
#[must_use]
pub fn tag_places(corner: Pos2, marks: &[TagMark]) -> Vec<Rect> {
    let right = corner.x - a::TAG_OFFSET;
    marks
        .iter()
        .enumerate()
        .map(|(i, mark)| {
            let w = mark.width();
            let top = corner.y + i as f32 * (a::TAG_HEIGHT + a::TAG_GAP);
            Rect::from_min_size(pos2(right - w, top), vec2(w, a::TAG_HEIGHT))
        })
        .collect()
}

/// One effect of a pane's list.
#[derive(Debug, Clone)]
pub struct EffectItem {
    /// The click step, shown in the first column of every row of it.
    pub step: u32,
    pub start: EffectStart,
    pub class: EffectClass,
    /// The shape's name.
    pub text: String,
    /// What a screen reader says of the row.
    pub name: ScreenText,
    /// Whether the row is selected: its shape on the slide, or the effect itself in a pane that
    /// selects effects.
    pub selected: bool,
    /// Whether the row is lowered: an effect the app cannot draw.
    pub lowered: bool,
    /// For an effect kept as the file wrote it, which no command changes: the mark that says so.
    /// Its row draws the class icon in the secondary ink and the mark after the shape's name.
    pub preserved: Option<ScreenText>,
    /// The heading above the row, for the first of the effects a click on a shape starts.
    pub head: Option<ScreenText>,
}

/// The heading above the effects a click on a shape starts, which names the shape (mockup
/// `vaHead`).
#[derive(Debug)]
pub struct EffectGroupHead<'a> {
    text: &'a ScreenText,
}

impl<'a> EffectGroupHead<'a> {
    #[must_use]
    pub fn new(text: &'a ScreenText) -> Self {
        EffectGroupHead { text }
    }
}

impl Widget for EffectGroupHead<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let ink = colors(ui).ink_2;
        let text = shown(self.text.as_str(), SHOWN_LINE);
        ui.add_space(a::HEAD_ABOVE);
        let size = vec2(ui.available_width(), a::HEAD_HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let font = FontId::new(a::HEAD_TEXT, bold());
        let width = rect.width() - 2.0 * a::HEAD_INSET;
        let mut words = LayoutJob::simple_singleline(text.to_owned(), font, ink);
        words.wrap = TextWrapping::truncate_at_width(width);
        let galley = ui.painter().layout_job(words);
        let at = pos2(
            rect.left() + a::HEAD_INSET,
            rect.center().y - galley.size().y / 2.0,
        );
        let cut = galley.elided;
        ui.painter().galley(at, galley, ink);
        let name = text.to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, &name));
        match cut {
            true => response.on_hover_text(text),
            false => response,
        }
    }
}

/// An effect's row: its click step, a cursor or a clock for how it starts, its class icon and
/// its shape's name; selected, hovered or lowered (mockup `vaRow`).
#[derive(Debug)]
pub struct EffectItemRow<'a> {
    look: &'a Look,
    item: &'a EffectItem,
    hint: Option<&'a ScreenText>,
    sense: Sense,
}

impl<'a> EffectItemRow<'a> {
    /// The row of `item`.
    #[must_use]
    pub fn new(look: &'a Look, item: &'a EffectItem) -> Self {
        EffectItemRow {
            look,
            item,
            hint: None,
            sense: Sense::click(),
        }
    }

    /// The text a lowered row shows when hovered: why it is lowered.
    #[must_use]
    pub fn hint(mut self, hint: &'a ScreenText) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Whether the row can be dragged as well as pressed.
    #[must_use]
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.sense = match draggable {
            true => Sense::click_and_drag(),
            false => Sense::click(),
        };
        self
    }
}

impl Widget for EffectItemRow<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let item = self.item;
        let p = colors(ui);
        let fade = |c: Color32| match item.lowered {
            true => c.gamma_multiply(DISABLED_OPACITY),
            false => c,
        };
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), a::ROW_HEIGHT), self.sense);
        if item.selected || response.hovered() {
            let fill = match item.selected {
                true => p.accent_soft,
                false => p.hover,
            };
            ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
        }
        let painter = ui.painter();
        let mid = rect.center().y;
        let step_rect = painter.text(
            pos2(rect.left() + 6.0, mid),
            egui::Align2::LEFT_CENTER,
            item.step.to_string(),
            FontId::new(a::ROW_TEXT, FontFamily::Proportional),
            fade(p.ink_2),
        );
        let mut x = rect.left() + a::STEP_WIDTH;
        let side = a::ROW_ICON;
        // How it starts: a clock after the previous effect, a cursor on a click.
        let start = match item.start {
            EffectStart::After => Some(Icon::Clock),
            EffectStart::Click => Some(Icon::CursorClick),
            EffectStart::With => None,
        };
        if let Some(icon) = start {
            self.look.paint_icon(
                ui,
                icon,
                IconSize::S16,
                pos2(x, mid - side / 2.0),
                fade(p.ink_2),
                true,
            );
        }
        x += side + a::ROW_GAP;
        // A preserved effect's class icon is drawn in the secondary ink: no command changes it.
        let tint = match item.preserved {
            Some(_) => p.ink_2,
            None => class_color(item.class),
        };
        self.look.paint_icon(
            ui,
            class_icon(item.class),
            IconSize::S16,
            pos2(x, mid - side / 2.0),
            fade(tint),
            true,
        );
        x += side + a::ROW_GAP;
        let galley = ui.painter().layout_no_wrap(
            shown(&item.text, SHOWN_LINE).to_owned(),
            FontId::new(a::ROW_TEXT, FontFamily::Proportional),
            fade(p.ink),
        );
        let width = galley.size().x;
        ui.painter().galley(
            Pos2::new(x, mid - galley.size().y / 2.0),
            galley,
            fade(p.ink),
        );
        if let Some(mark) = &item.preserved {
            // The mark after the name: its text in a soft outlined box (mockup `chip def`).
            let galley = ui.painter().layout_no_wrap(
                mark.as_str().to_owned(),
                FontId::new(a::MARK_TEXT, FontFamily::Proportional),
                a::MARK_INK,
            );
            let size = galley.size() + vec2(2.0 * a::MARK_PAD, 2.0);
            let left = x + width + a::ROW_GAP;
            let mark_rect = Rect::from_min_size(pos2(left, mid - size.y / 2.0), size);
            ui.painter().rect(
                mark_rect,
                CornerRadius::same(a::MARK_RADIUS),
                a::MARK_FILL,
                Stroke::new(LINE_WIDTH, a::MARK_EDGE),
                egui::StrokeKind::Inside,
            );
            ui.painter().galley(
                pos2(left + a::MARK_PAD, mid - galley.size().y / 2.0),
                galley,
                a::MARK_INK,
            );
        }
        let response = match (item.lowered, self.hint) {
            (true, Some(hint)) => response.on_hover_text(hint.as_str()),
            _ => response,
        };
        let name = item.name.as_str().to_owned();
        let selected = item.selected;
        response.widget_info(move || {
            WidgetInfo::selected(Role::ListItem, true, selected, name.clone())
        });
        // The click step painted at the row's start is read where it is drawn, under the row's
        // node; it senses no press.
        let step = item.step.to_string();
        ui.new_child(
            UiBuilder::new()
                .max_rect(step_rect)
                .accessibility_parent(response.id),
        )
        .interact(step_rect, response.id.with("step"), Sense::hover())
        .widget_info(move || WidgetInfo::labeled(Role::Label, true, &step));
        // The mark painted after the name is the row's description to screen readers.
        if let Some(mark) = &item.preserved {
            let description = mark.as_str().to_owned();
            response
                .ctx
                .accesskit_node_builder(response.id, move |node| {
                    node.set_description(description);
                });
        }
        response
    }
}

/// The row a drag carries over the effect list while the pointer holds it: the dragged effect's
/// class icon and name in a lifted, see-through box standing on the pointer's height (mockup
/// `.ea-ghost`). It is a state of the list, so a screen reader reads it as a label of its own,
/// named as the row it carries.
#[derive(Debug)]
pub struct EffectDragGhost<'a> {
    look: &'a Look,
    item: &'a EffectItem,
}

impl<'a> EffectDragGhost<'a> {
    /// The ghost of `item`'s row.
    #[must_use]
    pub fn new(look: &'a Look, item: &'a EffectItem) -> Self {
        EffectDragGhost { look, item }
    }

    /// Draws the ghost across `rows` (the rows' extent in the list), its middle at height `y`,
    /// over the rows and without taking room in the list. Its node is a label named as the row.
    pub fn show(self, ui: &mut Ui, rows: Rect, y: f32) -> Response {
        let p = colors(ui);
        let rect = Rect::from_min_max(
            pos2(rows.left() + a::GHOST_LEFT, y - a::ROW_HEIGHT / 2.0),
            pos2(rows.right() - a::GHOST_RIGHT, y + a::ROW_HEIGHT / 2.0),
        );
        let see = |c: Color32| c.gamma_multiply(a::GHOST_OPACITY);
        let radius = CornerRadius::same(a::GHOST_RADIUS);
        let painter = ui.painter();
        painter.add(a::GHOST_SHADOW.as_shape(rect, radius));
        painter.rect_filled(rect, radius, see(p.accent_soft));
        let mid = rect.center().y;
        let side = a::ROW_ICON;
        let x = rect.left() + a::GHOST_PAD;
        self.look.paint_icon(
            ui,
            class_icon(self.item.class),
            IconSize::S16,
            pos2(x, mid - side / 2.0),
            see(p.ink),
            true,
        );
        let galley = ui.painter().layout_no_wrap(
            shown(&self.item.text, SHOWN_LINE).to_owned(),
            FontId::new(a::ROW_TEXT, FontFamily::Proportional),
            see(p.ink),
        );
        ui.painter().galley(
            pos2(x + side + a::ROW_GAP, mid - galley.size().y / 2.0),
            galley,
            see(p.ink),
        );
        let name = shown(&self.item.text, SHOWN_LINE).to_owned();
        let response = ui.interact(
            rect,
            Id::unique("typeslides-panels effect drag ghost"),
            Sense::hover(),
        );
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, &name));
        response
    }
}

/// The sides an effect that takes a `from` offers, in the order the direction list shows them.
pub const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// How often an effect plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectRepeat {
    /// So many times, once for an effect that repeats nothing.
    Times(f64),
    UntilNextClick,
    UntilSlideEnd,
}

/// What starts an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectStarter {
    /// Its turn in the slide's own sequence.
    Own,
    /// A click on the shape at this place of [`EffectTriggers::shapes`]; none for a shape the
    /// list does not hold.
    Shape(Option<usize>),
    /// A media reaching the bookmark at this place of [`EffectTriggers::bookmarks`]; none for one
    /// the list does not hold.
    Bookmark(Option<usize>),
}

/// What can start the effect selected, and what starts it now.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectTriggers {
    pub shapes: Vec<ScreenText>,
    pub bookmarks: Vec<ScreenText>,
    /// None for a trigger the slide's source computes.
    pub now: Option<EffectStarter>,
}

/// The texts of the edit controls.
#[derive(Clone, Debug)]
pub struct EffectEditNames {
    pub delete: ScreenText,
    pub earlier: ScreenText,
    pub later: ScreenText,
    pub add: ScreenText,
    pub options: ScreenText,
    pub timing: ScreenText,
    pub start: ScreenText,
    pub starts: [ScreenText; 3],
    pub delay: ScreenText,
    pub duration: ScreenText,
    pub repeat: ScreenText,
    /// The repeats the list offers, in its order.
    pub repeats: Vec<(EffectRepeat, ScreenText)>,
    pub rewind: ScreenText,
    pub from: ScreenText,
    pub sides: [ScreenText; 4],
    /// The section of what starts the effect, the name of its items, and the items: its turn in
    /// the slide's own order, a click on a shape, a media reaching a bookmark.
    pub trigger: ScreenText,
    pub starts_by: ScreenText,
    pub starters: [ScreenText; 3],
    /// The mark of a preserved effect's row ([`EffectItem::preserved`]).
    pub preserved: ScreenText,
}

/// What a selected effect writes, for the edit controls.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectDetail {
    /// The effect's place in the list.
    pub index: usize,
    pub start: EffectStart,
    /// The delay in seconds as written.
    pub delay: f64,
    /// The duration in seconds as written, none for the effect's own default.
    pub duration: Option<f64>,
    /// How often it plays; none for a repeat no single value states.
    pub repeat: Option<EffectRepeat>,
    /// Whether its shape goes back to its state before the effect; none for one no single value
    /// states.
    pub rewind: Option<bool>,
    /// The place of the side in [`SIDES`] for an effect that takes one.
    pub side: Option<usize>,
    /// Whether the effect is written where it can be edited.
    pub editable: bool,
}

/// A button of [`EffectTools`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectTool {
    Delete,
    Earlier,
    Later,
}

/// The remove, earlier and later buttons at the right of a pane's header (mockup `vaeBar`),
/// each enabled on its own, a dimmed one telling why when hovered.
#[derive(Debug)]
pub struct EffectTools<'a> {
    look: &'a Look,
    names: &'a EffectEditNames,
    /// For remove, earlier and later: whether it is enabled, or why not.
    states: [Result<(), Option<ScreenText>>; 3],
}

impl<'a> EffectTools<'a> {
    /// The three buttons named by `names`, with `delete`, `earlier` and `later` saying whether
    /// each is enabled.
    #[must_use]
    pub fn new(
        look: &'a Look,
        names: &'a EffectEditNames,
        delete: bool,
        earlier: bool,
        later: bool,
    ) -> Self {
        let state = |on: bool| if on { Ok(()) } else { Err(None) };
        EffectTools {
            look,
            names,
            states: [state(delete), state(earlier), state(later)],
        }
    }

    /// The buttons with each one's state: enabled, or dimmed with the reason it shows.
    #[must_use]
    pub fn with_reasons(
        look: &'a Look,
        names: &'a EffectEditNames,
        states: [Result<(), Option<ScreenText>>; 3],
    ) -> Self {
        EffectTools {
            look,
            names,
            states,
        }
    }

    /// Draws the buttons right to left in the rest of the row; the one pressed.
    pub fn show(self, ui: &mut Ui) -> Option<EffectTool> {
        let mut pressed = None;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let n = self.names;
            // Drawn right to left: remove at the end, then later, then earlier.
            let order = [
                (EffectTool::Delete, Icon::Delete, &n.delete, &self.states[0]),
                (
                    EffectTool::Later,
                    Icon::ChevronDown,
                    &n.later,
                    &self.states[2],
                ),
                (
                    EffectTool::Earlier,
                    Icon::ChevronUp,
                    &n.earlier,
                    &self.states[1],
                ),
            ];
            for (tool, icon, name, state) in order {
                // The button draws itself dimmed when it cannot be pressed (its icon at 35 %);
                // the place it stands in reports it disabled and shows the reason on hover.
                let button =
                    ToolbarButton::icon_only(self.look, icon, name.clone()).enabled(state.is_ok());
                let response = ui.add_enabled(state.is_ok(), button);
                let response = match state {
                    Err(Some(why)) => response.on_disabled_hover_text(why.as_str()),
                    _ => response,
                };
                if response.clicked() {
                    pressed = Some(tool);
                }
            }
        });
        pressed
    }
}

/// The 「애니메이션 추가」 list (mockup `vaeAdd`): the effect components the selected shape can
/// take; the place of the one chosen.
#[derive(Debug)]
pub struct EffectAddList<'a> {
    look: &'a Look,
    name: &'a ScreenText,
    presets: &'a [ScreenText],
    enabled: bool,
}

impl<'a> EffectAddList<'a> {
    /// The list named `name` offering `presets`.
    #[must_use]
    pub fn new(look: &'a Look, name: &'a ScreenText, presets: &'a [ScreenText]) -> Self {
        EffectAddList {
            look,
            name,
            presets,
            enabled: true,
        }
    }

    /// Whether the list can be opened.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws the list across the row, as tall as a row of the effect list (mockup `.vae-add`);
    /// the place of the preset chosen.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let options: Vec<(usize, ScreenText)> = self.presets.iter().cloned().enumerate().collect();
        Dropdown::new(
            self.look,
            self.name.clone(),
            options,
            0,
            ui.available_width(),
        )
        .size(a::ROW_HEIGHT, dropdown::RADIUS)
        .shown(self.name.clone())
        .enabled(self.enabled)
        .show(ui)
    }
}

/// A change the effect settings ask for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectChange {
    Start(EffectStart),
    /// The side at this place of [`SIDES`].
    Side(usize),
    /// The delay in seconds.
    Delay(f64),
    /// The duration in seconds; none writes the effect's own default.
    Duration(Option<f64>),
    Repeat(EffectRepeat),
    /// Whether the shape goes back to its state before the effect once it has played.
    Rewind(bool),
    /// What starts it.
    Trigger(EffectStarter),
}

/// The folded sections of a selected effect (mockup `vaeFold`, `vaeField`): 「효과 옵션」 with
/// the direction list for an effect that takes a side, and 「타이밍」 with the start list, the
/// delay and duration fields, the repeat list and the rewind checkbox, and 「트리거」 with what
/// starts the effect. Each section stands [`a::SECTION_GAP`] below what is above it; a header's
/// chevron stands the fold's padding in from the space the sections are given.
#[derive(Debug)]
pub struct EffectSettings<'a> {
    look: &'a Look,
    names: &'a EffectEditNames,
    detail: &'a EffectDetail,
    triggers: Option<&'a EffectTriggers>,
    enabled: bool,
    /// The space between a section's body and the sides of the space the sections are given.
    body_inset: i8,
}

impl<'a> EffectSettings<'a> {
    /// The sections of the effect `detail` describes, enabled when `enabled`.
    #[must_use]
    pub fn new(
        look: &'a Look,
        names: &'a EffectEditNames,
        detail: &'a EffectDetail,
        enabled: bool,
    ) -> Self {
        EffectSettings {
            look,
            names,
            detail,
            triggers: None,
            enabled,
            body_inset: 0,
        }
    }

    /// The section of what starts the effect, offering `triggers`; none for no section.
    #[must_use]
    pub fn triggers(mut self, triggers: Option<&'a EffectTriggers>) -> Self {
        self.triggers = triggers;
        self
    }

    /// The sections given the pane's whole width, as the editor's pane places them (mockup
    /// `.ea-pane`): each body stands [`a::SECTION_BODY_INSET`] in from the pane's sides.
    #[must_use]
    pub fn across_pane(mut self) -> Self {
        self.body_inset = a::SECTION_BODY_INSET;
        self
    }

    /// Draws the sections; the change committed.
    pub fn show(self, ui: &mut Ui) -> Option<EffectChange> {
        let detail = self.detail;
        let n = self.names;
        let enabled = self.enabled;
        let mut answer = None;
        let inset = Margin::symmetric(self.body_inset, 0);
        ui.add_space(a::SECTION_GAP);
        // 「효과 옵션」 stands over 「타이밍」 for every effect, as PowerPoint 16.114's pane draws
        // it; it holds the direction list of an effect that takes a side.
        FoldSection::new(
            self.look,
            ui.scope_id().with("fx options"),
            n.options.clone(),
        )
        .show(ui, |ui| {
            Frame::new().inner_margin(inset).show(ui, |ui| {
                if detail.side.is_some() {
                    ui.add_enabled_ui(enabled, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        field_label(ui, &n.from);
                        let options: Vec<(usize, ScreenText)> =
                            n.sides.iter().cloned().enumerate().collect();
                        let chosen = detail.side.unwrap_or(2);
                        let dropdown = Dropdown::new(
                            self.look,
                            n.from.clone(),
                            options,
                            chosen,
                            ui.available_width(),
                        )
                        .size(a::FIELD_HEIGHT, a::FIELD_RADIUS);
                        if let Some(side) = dropdown.show(ui) {
                            answer = Some(EffectChange::Side(side));
                        }
                    });
                }
            });
        });
        ui.add_space(a::SECTION_GAP);
        FoldSection::new(self.look, ui.scope_id().with("fx timing"), n.timing.clone())
            .open_at_first(true)
            .show(ui, |ui| {
                Frame::new().inner_margin(inset).show(ui, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        // Each field stands under its label, the label 4 below what is above it
                        // and 2 above the field (mockup `.vae-body label`).
                        ui.spacing_mut().item_spacing.y = 0.0;
                        field_label(ui, &n.start);
                        let starts = [EffectStart::Click, EffectStart::With, EffectStart::After];
                        let options: Vec<(EffectStart, ScreenText)> = starts
                            .iter()
                            .copied()
                            .zip(n.starts.iter().cloned())
                            .collect();
                        let chosen = starts.iter().position(|s| *s == detail.start).unwrap_or(0);
                        let dropdown = Dropdown::new(
                            self.look,
                            n.start.clone(),
                            options,
                            chosen,
                            ui.available_width(),
                        )
                        .size(a::FIELD_HEIGHT, a::FIELD_RADIUS)
                        .enabled(enabled);
                        if let Some(start) = dropdown.show(ui) {
                            answer = Some(EffectChange::Start(start));
                        }
                        let delay = SecondsField::new(
                            self.look,
                            ui.scope_id().with(("fx delay", detail.index)),
                            &n.delay,
                            Some(detail.delay),
                        );
                        if let Some(v) = delay.show(ui) {
                            answer = Some(EffectChange::Delay(v.unwrap_or(0.0)));
                        }
                        let duration = SecondsField::new(
                            self.look,
                            ui.scope_id().with(("fx duration", detail.index)),
                            &n.duration,
                            detail.duration,
                        );
                        if let Some(v) = duration.show(ui) {
                            answer = Some(EffectChange::Duration(v));
                        }
                        field_label(ui, &n.repeat);
                        let chosen = detail
                            .repeat
                            .and_then(|held| n.repeats.iter().position(|(r, _)| *r == held));
                        let repeat = Dropdown::new(
                            self.look,
                            n.repeat.clone(),
                            n.repeats.clone(),
                            chosen.unwrap_or(0),
                            ui.available_width(),
                        )
                        .size(a::FIELD_HEIGHT, a::FIELD_RADIUS)
                        .enabled(enabled && chosen.is_some());
                        if let Some(repeat) = repeat.show(ui) {
                            answer = Some(EffectChange::Repeat(repeat));
                        }
                        ui.add_space(a::CHECK_ABOVE);
                        let mut rewind = detail.rewind.unwrap_or(false);
                        let check = Checkbox::new(self.look, &mut rewind, n.rewind.clone())
                            .enabled(enabled && detail.rewind.is_some());
                        if ui.add(check).changed() {
                            answer = Some(EffectChange::Rewind(rewind));
                        }
                    });
                });
            });
        if let Some(triggers) = self.triggers {
            ui.add_space(a::SECTION_GAP);
            FoldSection::new(
                self.look,
                ui.scope_id().with("fx trigger"),
                n.trigger.clone(),
            )
            .show(ui, |ui| {
                Frame::new().inner_margin(inset).show(ui, |ui| {
                    if let Some(starter) = self.starters(ui, triggers) {
                        answer = Some(EffectChange::Trigger(starter));
                    }
                });
            });
        }
        answer
    }

    /// The items of 「트리거」, the list of the slide's shapes under the one a click on a shape
    /// starts and the list of its bookmarks under the one a media starts, as PowerPoint 16.114's
    /// pane offers them: a list can be opened while its item is the one chosen, and an item with
    /// nothing in its list cannot be chosen. An item chosen takes what its list shows.
    fn starters(&self, ui: &mut Ui, triggers: &EffectTriggers) -> Option<EffectStarter> {
        let n = self.names;
        let enabled = self.enabled && triggers.now.is_some();
        let mut answer = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        field_label(ui, &n.starts_by);
        let width = ui.available_width();
        let group = ui.vertical(|ui| {
            let own = triggers.now == Some(EffectStarter::Own);
            let item = Radio::new(&n.starters[0], own, width).enabled(enabled);
            if ui.add(item).clicked() && !own {
                answer = Some(EffectStarter::Own);
            }
            let shape = match triggers.now {
                Some(EffectStarter::Shape(place)) => Some(place),
                _ => None,
            };
            let mark = match triggers.now {
                Some(EffectStarter::Bookmark(place)) => Some(place),
                _ => None,
            };
            let listed = [
                ListedStarter {
                    name: &n.starters[1],
                    offered: &triggers.shapes,
                    now: shape,
                    starter: EffectStarter::Shape,
                },
                ListedStarter {
                    name: &n.starters[2],
                    offered: &triggers.bookmarks,
                    now: mark,
                    starter: EffectStarter::Bookmark,
                },
            ];
            for ListedStarter {
                name,
                offered,
                now,
                starter,
            } in listed
            {
                ui.add_space(a::STARTER_GAP);
                let on = now.is_some();
                let item = Radio::new(name, on, width).enabled(enabled && !offered.is_empty());
                if ui.add(item).clicked() && !on {
                    answer = Some(starter(Some(0)));
                }
                ui.add_space(a::STARTER_GAP);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(radio::DOT + radio::GAP);
                    let options: Vec<(usize, ScreenText)> =
                        offered.iter().cloned().enumerate().collect();
                    let place = now.flatten();
                    let list = Dropdown::new(
                        self.look,
                        name.clone(),
                        options,
                        place.unwrap_or(0),
                        ui.available_width(),
                    )
                    .size(a::FIELD_HEIGHT, a::FIELD_RADIUS)
                    .cut()
                    .enabled(enabled && on && !offered.is_empty());
                    // A trigger the list does not hold has its name in the list of effects, over
                    // the effect; here none of the names is chosen.
                    let list = match on && place.is_none() {
                        true => list.unchosen(name.clone()),
                        false => list,
                    };
                    if let Some(place) = list.show(ui) {
                        answer = Some(starter(Some(place)));
                    }
                });
            }
        });
        let name = n.starts_by.as_str().to_owned();
        group
            .response
            .widget_info(move || WidgetInfo::labeled(Role::RadioGroup, true, name.clone()));
        answer
    }
}

/// An item of 「트리거」 with a list under it.
struct ListedStarter<'a> {
    name: &'a ScreenText,
    /// The names its list holds.
    offered: &'a [ScreenText],
    /// Where in the list what starts the effect now stands, `Some(None)` for one the list does not
    /// hold; `None` while another item is the one chosen.
    now: Option<Option<usize>>,
    /// The starter at a place of the list.
    starter: fn(Option<usize>) -> EffectStarter,
}

/// A section field's label: 4 below what stands above it and 2 above its field (mockup
/// `.vae-body label`).
fn field_label(ui: &mut Ui, name: &ScreenText) {
    ui.add_space(a::LABEL_ABOVE);
    ui.label(RichText::new(name.as_str()));
    ui.add_space(a::LABEL_BELOW);
}

/// A field of seconds under its label (mockup `vaeField`): the text being typed is kept in egui's
/// memory under the field's id until Enter or leaving the field commits it. It stands empty for
/// a time that no number of seconds states.
#[derive(Debug)]
pub struct SecondsField<'a> {
    look: &'a Look,
    id: Id,
    name: &'a ScreenText,
    value: Option<f64>,
}

impl<'a> SecondsField<'a> {
    /// The field `id` named `name`, holding `value` seconds or none.
    #[must_use]
    pub fn new(look: &'a Look, id: Id, name: &'a ScreenText, value: Option<f64>) -> Self {
        SecondsField {
            look,
            id,
            name,
            value,
        }
    }

    /// Draws the label and the field; the number committed (empty answers `Some(None)`), none
    /// while it is edited or unchanged.
    pub fn show(self, ui: &mut Ui) -> Option<Option<f64>> {
        let SecondsField {
            look,
            id: key,
            name,
            value,
        } = self;
        field_label(ui, name);
        let shown = value.map(|v| v.to_string()).unwrap_or_default();
        let mut text = ui
            .ctx()
            .data_mut(|d| d.get_temp::<String>(key))
            .unwrap_or_else(|| shown.clone());
        let width = ui.available_width();
        let response = ui
            .add(TextField::new(look, &mut text, name.clone(), width).box_height(a::FIELD_HEIGHT));
        let committed = response.lost_focus();
        if response.has_focus() || response.changed() {
            ui.ctx().data_mut(|d| d.insert_temp(key, text.clone()));
        }
        if !committed {
            return None;
        }
        ui.ctx().data_mut(|d| d.remove::<String>(key));
        match text.trim() {
            "" => value.is_some_and(|v| v != 0.0).then_some(None),
            t => t
                .parse::<f64>()
                .ok()
                .filter(|v| *v >= 0.0 && Some(*v) != value)
                .map(Some),
        }
    }
}
