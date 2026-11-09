//! The animation display's widgets: the order tag a shape with an animation carries on the
//! slide and the animation pane's rows (viewer.md 「보기」 애니메이션 표시). Each is drawn from
//! the effects the session's slide holds and keeps no copy of them.

use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Label as EguiLabel, Layout, Margin,
    Pos2, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, Ui, Widget, WidgetInfo, pos2,
    vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::fonts::bold;
use slideglance_look::palette::colors;
use slideglance_look::tokens::animations as a;
use slideglance_look::tokens::{DISABLED_OPACITY, LINE_WIDTH};
use slideglance_look::widgets::{
    Button, ContextRow, Dropdown, FoldSection, TextField, ToolbarButton, context_menu,
};
use slideglance_look::{Icon, IconSize, Look};
use slideglance_model::effects::{EffectClass, EffectStart};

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

/// The small boxed number a shape with an animation carries at its top left: the click step its
/// effect belongs to, 0 for an effect that starts with the slide.
#[derive(Debug)]
pub struct AnimationTag {
    step: u32,
    name: ScreenText,
    lit: bool,
}

impl AnimationTag {
    /// The tag of click step `step`, named `name` to a screen reader.
    #[must_use]
    pub fn new(step: u32, name: ScreenText) -> Self {
        AnimationTag {
            step,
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

    /// The width a tag of click step `step` takes.
    #[must_use]
    pub fn width(step: u32) -> f32 {
        let digits = step.to_string().len() as f32;
        a::TAG_MIN_WIDTH + (digits - 1.0) * a::TAG_DIGIT
    }
}

impl Widget for AnimationTag {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = colors(ui);
        let size = vec2(Self::width(self.step), a::TAG_HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let (fill, edge, ink) = match self.lit {
            true => (a::TAG_FILL, p.accent, a::TAG_INK),
            false => (a::TAG_FILL, a::TAG_EDGE, a::TAG_INK),
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(a::TAG_RADIUS),
            fill,
            Stroke::new(LINE_WIDTH, edge),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            self.step.to_string(),
            FontId::new(a::TAG_TEXT, FontFamily::Proportional),
            ink,
        );
        let name = self.name.as_str().to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, name.clone()));
        response
    }
}

/// One effect of the pane's list.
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
    /// Whether the effect's shape is selected on the slide.
    pub selected: bool,
    /// Whether the viewer cannot draw the effect: its row is lowered.
    pub lowered: bool,
}

/// What the pane's user pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimationsAnswer {
    Close,
    /// The row at this place.
    Row(usize),
    PlayAll,
    /// 「재생 시작」 on the row at this place: the play from its effect.
    PlayFrom(usize),
    /// A change of the effects, which only edit mode's pane offers.
    Edit(PaneEdit),
}

/// What edit mode's pane asks for. The numbers are the effect's place in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaneEdit {
    Delete(usize),
    Earlier(usize),
    Later(usize),
    /// The effect component at this place of [`EditPane::presets`], for the selected shape.
    Add(usize),
    Start(usize, EffectStart),
    /// The side at this place of [`SIDES`].
    From(usize, usize),
    /// The delay in seconds.
    Delay(usize, f64),
    /// The duration in seconds; none writes the effect's own default.
    Duration(usize, Option<f64>),
}

/// The sides an effect that takes a `from` offers, in the order the dropdown lists them.
pub const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// What the selected effect writes, for the pane's sections.
#[derive(Clone, Debug)]
pub struct EffectDetail {
    /// The effect's place in the list.
    pub index: usize,
    pub start: EffectStart,
    /// The delay in seconds as written.
    pub delay: f64,
    /// The duration in seconds as written, none for the effect's own default.
    pub duration: Option<f64>,
    /// The place of the side in [`SIDES`] for an effect that takes one.
    pub side: Option<usize>,
    /// Whether the effect starts the slide's animation: it cannot start with or after another.
    pub first: bool,
    /// Whether the effect is written where it can be edited.
    pub editable: bool,
}

/// The texts of the edit controls.
#[derive(Debug)]
pub struct EditNames {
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
    pub from: ScreenText,
    pub sides: [ScreenText; 4],
}

/// The edit controls of the pane: what its header adds, and the sections of the selected
/// effect. Present only while edit mode is on.
#[derive(Debug)]
pub struct EditPane {
    pub names: EditNames,
    /// The effect components the shape selected can take, with their names.
    pub presets: Vec<ScreenText>,
    /// Whether a shape is selected that an effect can be added for.
    pub can_add: bool,
    /// The selected effect's values, when one is selected.
    pub detail: Option<EffectDetail>,
    /// Whether the selected effect takes a side.
    pub directional: bool,
}

/// The texts of the animation pane: its title, the close button's name, the button that plays or
/// stops (and whether it plays), the empty slide's line and the lowered row's hint.
#[derive(Debug)]
pub struct AnimationNames {
    pub title: ScreenText,
    pub close: ScreenText,
    pub play: ScreenText,
    pub playing: bool,
    /// 「재생 시작」, the play from the selected effect.
    pub play_from: ScreenText,
    pub left_out: ScreenText,
    pub empty: ScreenText,
}

/// The animation pane's content: its header with 「모두 재생」 and the close button, and a row
/// for each effect in order, each with its click step, how it starts, its class icon and its
/// shape's name.
#[derive(Debug)]
pub struct AnimationList<'a> {
    look: &'a Look,
    names: AnimationNames,
    items: &'a [EffectItem],
    edit: Option<EditPane>,
}

impl<'a> AnimationList<'a> {
    /// The pane with `names`, holding `items`.
    #[must_use]
    pub fn new(look: &'a Look, names: AnimationNames, items: &'a [EffectItem]) -> Self {
        AnimationList {
            look,
            names,
            items,
            edit: None,
        }
    }

    /// The pane with edit mode's controls.
    #[must_use]
    pub fn editing(mut self, edit: EditPane) -> Self {
        self.edit = Some(edit);
        self
    }

    /// Draws the pane's content; what was pressed.
    pub fn show(self, ui: &mut Ui) -> Option<AnimationsAnswer> {
        let p = colors(ui);
        let mut answer = None;
        Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let title = RichText::new(self.names.title.as_str())
                    .size(14.0)
                    .family(bold())
                    .color(p.ink);
                ui.add(EguiLabel::new(title).selectable(false));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = ToolbarButton::icon_only(
                        self.look,
                        Icon::Dismiss,
                        self.names.close.clone(),
                    );
                    if ui.add(close).clicked() {
                        answer = Some(AnimationsAnswer::Close);
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let icon = match self.names.playing {
                    true => Icon::Pause,
                    false => Icon::Play,
                };
                let play = Button::secondary(self.look, self.names.play.clone()).icon(icon);
                if ui
                    .add_enabled(self.names.playing || !self.items.is_empty(), play)
                    .clicked()
                {
                    answer = Some(AnimationsAnswer::PlayAll);
                }
                if let Some(edit) = &self.edit {
                    let selected = self.items.iter().position(|i| i.selected);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let n = &edit.names;
                        let at = selected.filter(|_| !self.names.playing);
                        let button = |icon, name: &ScreenText| {
                            ToolbarButton::icon_only(self.look, icon, name.clone())
                        };
                        let last = self.items.len().saturating_sub(1);
                        let delete = ui.add_enabled(at.is_some(), button(Icon::Delete, &n.delete));
                        if let (true, Some(i)) = (delete.clicked(), at) {
                            answer = Some(AnimationsAnswer::Edit(PaneEdit::Delete(i)));
                        }
                        let later = ui.add_enabled(
                            at.is_some_and(|i| i < last),
                            button(Icon::ChevronDown, &n.later),
                        );
                        if let (true, Some(i)) = (later.clicked(), at) {
                            answer = Some(AnimationsAnswer::Edit(PaneEdit::Later(i)));
                        }
                        let earlier = ui.add_enabled(
                            at.is_some_and(|i| i > 0),
                            button(Icon::ChevronUp, &n.earlier),
                        );
                        if let (true, Some(i)) = (earlier.clicked(), at) {
                            answer = Some(AnimationsAnswer::Edit(PaneEdit::Earlier(i)));
                        }
                    });
                }
            });
            if let Some(edit) = &self.edit {
                ui.add_space(6.0);
                let options: Vec<(usize, ScreenText)> =
                    edit.presets.iter().cloned().enumerate().collect();
                let shown = edit.names.add.clone();
                let dropdown = Dropdown::new(
                    self.look,
                    edit.names.add.clone(),
                    options,
                    0,
                    ui.available_width(),
                )
                .shown(shown)
                .enabled(edit.can_add && !self.names.playing);
                if let Some(preset) = dropdown.show(ui) {
                    answer = Some(AnimationsAnswer::Edit(PaneEdit::Add(preset)));
                }
            }
            ui.add_space(8.0);
            if self.items.is_empty() {
                ui.add(EguiLabel::new(
                    RichText::new(self.names.empty.as_str()).color(p.ink_3),
                ));
                return;
            }
            ScrollArea::vertical()
                .id_salt("slideglance-viewer animations")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, item) in self.items.iter().enumerate() {
                        let response = self.row(ui, item);
                        if response.clicked() {
                            answer = Some(AnimationsAnswer::Row(i));
                        }
                        // A press with the other button on a row opens its menu: 「재생 시작」,
                        // and in edit mode 「삭제」.
                        let mut rows = vec![ContextRow {
                            text: self.names.play_from.clone(),
                            shortcut: None,
                            enabled: !self.names.playing,
                        }];
                        if let Some(edit) = &self.edit {
                            rows.push(ContextRow {
                                text: edit.names.delete.clone(),
                                shortcut: None,
                                enabled: !self.names.playing,
                            });
                        }
                        match context_menu(self.look, &response, &rows) {
                            Some(0) => answer = Some(AnimationsAnswer::PlayFrom(i)),
                            Some(_) => {
                                answer = Some(AnimationsAnswer::Edit(PaneEdit::Delete(i)));
                            }
                            None => {}
                        }
                    }
                    if let Some(edit) = &self.edit
                        && let Some(a) = self.sections(ui, edit)
                    {
                        answer = Some(a);
                    }
                });
        });
        answer
    }

    /// The folded sections of the selected effect: 「효과 옵션」 (the side) and 「타이밍」
    /// (start, delay and duration).
    fn sections(&self, ui: &mut Ui, edit: &EditPane) -> Option<AnimationsAnswer> {
        let detail = edit.detail.as_ref()?;
        let n = &edit.names;
        let mut answer = None;
        let enabled = detail.editable && !self.names.playing;
        ui.add_space(8.0);
        if edit.directional {
            FoldSection::new(
                self.look,
                ui.scope_id().with("fx options"),
                n.options.clone(),
            )
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.label(RichText::new(n.from.as_str()));
                    let options: Vec<(usize, ScreenText)> =
                        n.sides.iter().cloned().enumerate().collect();
                    let chosen = detail.side.unwrap_or(2);
                    let dropdown = Dropdown::new(
                        self.look,
                        n.from.clone(),
                        options,
                        chosen,
                        ui.available_width(),
                    );
                    if let Some(side) = dropdown.show(ui) {
                        answer = Some(AnimationsAnswer::Edit(PaneEdit::From(detail.index, side)));
                    }
                });
            });
        }
        FoldSection::new(self.look, ui.scope_id().with("fx timing"), n.timing.clone())
            .open_at_first(true)
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.label(RichText::new(n.start.as_str()));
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
                    .enabled(enabled && !detail.first);
                    if let Some(start) = dropdown.show(ui) {
                        answer = Some(AnimationsAnswer::Edit(PaneEdit::Start(detail.index, start)));
                    }
                    ui.add_space(4.0);
                    if let Some(v) = self.seconds_field(
                        ui,
                        ui.scope_id().with(("fx delay", detail.index)),
                        &n.delay,
                        detail.delay,
                    ) {
                        answer = Some(AnimationsAnswer::Edit(PaneEdit::Delay(
                            detail.index,
                            v.unwrap_or(0.0),
                        )));
                    }
                    ui.add_space(4.0);
                    let shown = detail.duration.unwrap_or(0.0);
                    if let Some(v) = self.seconds_field(
                        ui,
                        ui.scope_id().with(("fx duration", detail.index)),
                        &n.duration,
                        shown,
                    ) {
                        answer = Some(AnimationsAnswer::Edit(PaneEdit::Duration(detail.index, v)));
                    }
                });
            });
        answer
    }

    /// A field of seconds under its label: the number the field holds once Enter or leaving
    /// the field commits it (empty answers `Some(None)`), none while it is edited or unchanged.
    fn seconds_field(
        &self,
        ui: &mut Ui,
        id: egui::Id,
        name: &ScreenText,
        value: f64,
    ) -> Option<Option<f64>> {
        ui.label(RichText::new(name.as_str()));
        let key = id;
        let shown = format!("{value}");
        let mut text = ui
            .ctx()
            .data_mut(|d| d.get_temp::<String>(key))
            .unwrap_or_else(|| shown.clone());
        let width = ui.available_width();
        let response = ui.add(TextField::new(self.look, &mut text, name.clone(), width));
        let committed = response.lost_focus();
        if response.has_focus() || response.changed() {
            ui.ctx().data_mut(|d| d.insert_temp(key, text.clone()));
        }
        if !committed {
            return None;
        }
        ui.ctx().data_mut(|d| d.remove::<String>(key));
        match text.trim() {
            "" => (value != 0.0).then_some(None),
            t => t
                .parse::<f64>()
                .ok()
                .filter(|v| *v >= 0.0 && *v != value)
                .map(Some),
        }
    }

    fn row(&self, ui: &mut Ui, item: &EffectItem) -> Response {
        let p = colors(ui);
        let fade = |c: Color32| match item.lowered {
            true => c.gamma_multiply(DISABLED_OPACITY),
            false => c,
        };
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), a::ROW_HEIGHT), Sense::click());
        if item.selected || response.hovered() {
            let fill = match item.selected {
                true => p.accent_soft,
                false => p.hover,
            };
            ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
        }
        let painter = ui.painter();
        let mid = rect.center().y;
        painter.text(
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
        self.look.paint_icon(
            ui,
            class_icon(item.class),
            IconSize::S16,
            pos2(x, mid - side / 2.0),
            fade(class_color(item.class)),
            true,
        );
        x += side + a::ROW_GAP;
        let galley = ui.painter().layout_no_wrap(
            item.text.clone(),
            FontId::new(a::ROW_TEXT, FontFamily::Proportional),
            fade(p.ink),
        );
        ui.painter().galley(
            Pos2::new(x, mid - galley.size().y / 2.0),
            galley,
            fade(p.ink),
        );
        let response = match item.lowered {
            true => response.on_hover_text(self.names.left_out.as_str()),
            false => response,
        };
        let name = item.name.as_str().to_owned();
        let selected = item.selected;
        response.widget_info(move || {
            WidgetInfo::selected(Role::ListItem, true, selected, name.clone())
        });
        response
    }
}

/// The places of the tags of one shape whose top left is `corner`: they stand one under another,
/// right-aligned `TAG_OFFSET` left of the shape, the first at its top.
#[must_use]
pub fn tag_places(corner: Pos2, steps: &[u32]) -> Vec<Rect> {
    let right = corner.x - a::TAG_OFFSET;
    steps
        .iter()
        .enumerate()
        .map(|(i, step)| {
            let w = AnimationTag::width(*step);
            let top = corner.y + i as f32 * (a::TAG_HEIGHT + a::TAG_GAP);
            Rect::from_min_size(pos2(right - w, top), vec2(w, a::TAG_HEIGHT))
        })
        .collect()
}
