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
use slideglance_look::widgets::{Button, ContextRow, ToolbarButton, context_menu};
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationsAnswer {
    Close,
    /// The row at this place.
    Row(usize),
    PlayAll,
    /// 「재생 시작」 on the row at this place: the play from its effect.
    PlayFrom(usize),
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
}

impl<'a> AnimationList<'a> {
    /// The pane with `names`, holding `items`.
    #[must_use]
    pub fn new(look: &'a Look, names: AnimationNames, items: &'a [EffectItem]) -> Self {
        AnimationList { look, names, items }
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
            });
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
                        // A press with the other button on a row opens its menu: 「재생 시작」.
                        // 「삭제」, 「효과 옵션」, 「타이밍」 and 「트리거」 change the effect and
                        // are edit mode's.
                        let rows = [ContextRow {
                            text: self.names.play_from.clone(),
                            shortcut: None,
                            enabled: !self.names.playing,
                        }];
                        if context_menu(self.look, &response, &rows).is_some() {
                            answer = Some(AnimationsAnswer::PlayFrom(i));
                        }
                    }
                });
        });
        answer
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
