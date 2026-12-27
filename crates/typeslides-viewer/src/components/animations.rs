//! The viewer's animation pane (viewer.md 「보기」 애니메이션 표시, 「애니메이션 창」): its header
//! with 「모두 재생」 and the close button, the effect rows and, in edit mode, the edit controls.
//! The rows, the order tags and the controls are the shared panels' widgets; this pane composes
//! them and answers what was pressed.

use egui::{Align, Frame, Label as EguiLabel, Layout, Margin, RichText, ScrollArea, Ui};
use typecore_l10n::ScreenText;
use typecore_look::fonts::bold;
use typecore_look::palette::colors;
use typecore_look::widgets::{Button, ContextRow, ToolbarButton, context_menu};
use typecore_look::{Icon, Look};
use typeslides_model::effects::EffectStart;
use typeslides_panels::widgets::{
    EffectAddList, EffectChange, EffectDetail, EffectEditNames, EffectGroupHead, EffectItem,
    EffectItemRow, EffectRepeat, EffectSettings, EffectStarter, EffectTool, EffectTools,
    EffectTriggers,
};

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
    /// The side at this place of [`typeslides_panels::widgets::SIDES`].
    From(usize, usize),
    /// The delay in seconds.
    Delay(usize, f64),
    /// The duration in seconds; none writes the effect's own default.
    Duration(usize, Option<f64>),
    Repeat(usize, EffectRepeat),
    /// Whether the effect's shape goes back to its state before it.
    Rewind(usize, bool),
    /// What starts the effect, by its place in [`EditPane::triggers`].
    Trigger(usize, EffectStarter),
}

/// The edit controls of the pane: what its header adds, and the sections of the selected
/// effect. Present only while edit mode is on.
#[derive(Debug)]
pub struct EditPane {
    pub names: EffectEditNames,
    /// The effect components the shape selected can take, with their names.
    pub presets: Vec<ScreenText>,
    /// Whether a shape is selected that an effect can be added for.
    pub can_add: bool,
    /// The selected effect's values, when one is selected.
    pub detail: Option<EffectDetail>,
    /// What can start the selected effect, when one is selected.
    pub triggers: Option<EffectTriggers>,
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
/// shape's name, the effects a click on a shape starts under a heading that names the shape.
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
                    let at = selected.filter(|_| !self.names.playing);
                    // An effect stays in its sequence: a heading above a row starts another.
                    let goes_on = |i: usize| self.items.get(i).is_some_and(|e| e.head.is_none());
                    let tools = EffectTools::new(
                        self.look,
                        &edit.names,
                        at.is_some(),
                        at.is_some_and(|i| i > 0 && goes_on(i)),
                        at.is_some_and(|i| goes_on(i + 1)),
                    );
                    if let (Some(tool), Some(i)) = (tools.show(ui), at) {
                        answer = Some(AnimationsAnswer::Edit(match tool {
                            EffectTool::Delete => PaneEdit::Delete(i),
                            EffectTool::Earlier => PaneEdit::Earlier(i),
                            EffectTool::Later => PaneEdit::Later(i),
                        }));
                    }
                }
            });
            if let Some(edit) = &self.edit {
                ui.add_space(6.0);
                let add = EffectAddList::new(self.look, &edit.names.add, &edit.presets)
                    .enabled(edit.can_add && !self.names.playing);
                if let Some(preset) = add.show(ui) {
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
                .id_salt("typeslides-viewer animations")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, item) in self.items.iter().enumerate() {
                        if let Some(head) = &item.head {
                            ui.add(EffectGroupHead::new(head));
                        }
                        let response =
                            ui.add(EffectItemRow::new(self.look, item).hint(&self.names.left_out));
                        if response.clicked() {
                            answer = Some(AnimationsAnswer::Row(i));
                        }
                        // A press with the other button on a row opens its menu: 「재생 시작」,
                        // and in edit mode 「삭제」.
                        let mut rows = vec![ContextRow {
                            text: self.names.play_from.clone(),
                            shortcut: None,
                            enabled: !self.names.playing,
                            reason: None,
                        }];
                        if let Some(edit) = &self.edit {
                            rows.push(ContextRow {
                                text: edit.names.delete.clone(),
                                shortcut: None,
                                enabled: !self.names.playing,
                                reason: None,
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

    /// The folded sections of the selected effect: 「효과 옵션」 (the side), 「타이밍」 (start,
    /// delay and duration) and 「트리거」 (what starts it).
    fn sections(&self, ui: &mut Ui, edit: &EditPane) -> Option<AnimationsAnswer> {
        let detail = edit.detail.as_ref()?;
        let enabled = detail.editable && !self.names.playing;
        let change = EffectSettings::new(self.look, &edit.names, detail, enabled)
            .triggers(edit.triggers.as_ref())
            .show(ui)?;
        let index = detail.index;
        Some(AnimationsAnswer::Edit(match change {
            EffectChange::Start(start) => PaneEdit::Start(index, start),
            EffectChange::Side(side) => PaneEdit::From(index, side),
            EffectChange::Delay(seconds) => PaneEdit::Delay(index, seconds),
            EffectChange::Duration(seconds) => PaneEdit::Duration(index, seconds),
            EffectChange::Repeat(repeat) => PaneEdit::Repeat(index, repeat),
            EffectChange::Rewind(on) => PaneEdit::Rewind(index, on),
            EffectChange::Trigger(starter) => PaneEdit::Trigger(index, starter),
        }))
    }
}
