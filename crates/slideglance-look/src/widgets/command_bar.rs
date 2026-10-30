//! The toolbar row as the window lays it out (viewer.md 「창 구성」 「좁은 창」): its buttons, the
//! separators between their groups and the find field, fitted to the window's width by the
//! row itself, the find field and the buttons after it at the row's right end. When the row
//! does not fit it hides the names of the buttons group by group from the right group on (icon
//! only, the name as the tooltip), then narrows the find field to [`FIND_NARROW`] (its hint
//! without the key), then turns it into the 「슬라이드에서 찾기」 icon button, then shows the
//! buttons that still do not fit, from the end, as items of a 「더 보기」 menu. A pinned button
//! (「열기」, 「설정」) stays in the row. No name is cut.
//!
//! The row decides from the widths of its items each frame and keeps nothing between frames
//! beyond the open state of its two popups, which egui keeps.

use egui::{Id, Key, Popup, PopupCloseBehavior, Rect, Response, Ui};
use slideglance_l10n::{Localizer, ScreenText};

use super::field::{TextField, shortcut_galley};
use super::menu::{MenuItem, MenuKind, menu_frame, menu_separator};
use super::text::Label;
use super::toolbar::{ToolbarButton, toolbar_separator};
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::keys;
use crate::palette::colors;
use crate::tokens::field::{FIND_NARROW, FIND_WIDTH, GAP as FIELD_GAP, PADDING as FIELD_PADDING};
use crate::tokens::toolbar::SEPARATOR_MARGIN;

/// A button of the toolbar: its icon and name, what pressing it means to the app, and its
/// state.
#[derive(Clone, Debug)]
pub struct ToolbarCommand<A> {
    pub(super) icon: Option<Icon>,
    pub(super) text: ScreenText,
    pub(super) action: A,
    on: bool,
    pub(super) enabled: bool,
    pinned: bool,
    icon_only: bool,
    in_menu: bool,
    at_end: bool,
}

impl<A> ToolbarCommand<A> {
    /// The button `icon` named `text`, meaning `action`.
    #[must_use]
    pub fn new(icon: Icon, text: ScreenText, action: A) -> Self {
        ToolbarCommand {
            icon: Some(icon),
            text,
            action,
            on: false,
            enabled: true,
            pinned: false,
            icon_only: false,
            in_menu: false,
            at_end: false,
        }
    }

    /// The button named `text` with no icon, which always shows its name (the phone's
    /// 「슬라이드 n/N」).
    #[must_use]
    pub fn text(text: ScreenText, action: A) -> Self {
        ToolbarCommand {
            icon: None,
            ..ToolbarCommand::new(Icon::MoreHorizontal, text, action)
        }
    }

    /// Stands it in the row's right group, before the find field.
    #[must_use]
    pub fn at_end(mut self) -> Self {
        self.at_end = true;
        self
    }

    /// Puts it in 「더 보기」 however wide the window is, as the phone's toolbar keeps its view
    /// buttons there (viewer.md 「휴대폰 등급」 도구 막대).
    #[must_use]
    pub fn in_menu(mut self) -> Self {
        self.in_menu = true;
        self
    }

    /// Whether it is on, as the button of the view shown is.
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Whether it can be pressed.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Keeps it in the row however narrow the window is (「열기」, 「설정」).
    #[must_use]
    pub fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }

    /// Shows its icon alone however wide the window is (「설정」); its name stays the
    /// tooltip and the accessible name.
    #[must_use]
    pub fn icon_only(mut self) -> Self {
        self.icon_only = true;
        self
    }
}

/// The toolbar's find field: the query it edits, its name and hint, the labels after it
/// (the result count) and whether a command asks it to take the keyboard this frame.
#[derive(Debug)]
pub struct FindField<'a> {
    query: &'a mut String,
    name: ScreenText,
    shortcut: Option<ScreenText>,
    after: Vec<Label>,
    steps: Option<FindSteps>,
    /// What the row keeps room for while no search shows its count: a count and the result
    /// buttons, at the touch sizes (viewer.md 「너비 등급과 터치 배치」 도구 막대).
    reserve: Option<Label>,
    stretch: bool,
    focus: bool,
    enabled: bool,
}

/// The previous and next result buttons after the find field's labels: their names (with
/// their keys, the buttons' tooltips) and whether there is a result to step to.
#[derive(Clone, Debug)]
pub struct FindSteps {
    /// The previous result button's name.
    pub previous: ScreenText,
    /// The next result button's name.
    pub next: ScreenText,
    /// Whether there is a result to step to.
    pub enabled: bool,
}

/// A step through the find's results, pressed after the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindStep {
    /// 「이전 결과」.
    Previous,
    /// 「다음 결과」.
    Next,
}

impl<'a> FindField<'a> {
    /// The field named `name` (its hint, its tooltip as an icon button) editing `query`.
    #[must_use]
    pub fn new(query: &'a mut String, name: ScreenText) -> Self {
        FindField {
            query,
            name,
            shortcut: None,
            after: Vec::new(),
            steps: None,
            reserve: None,
            stretch: false,
            focus: false,
            enabled: true,
        }
    }

    /// Draws the field as wide as the row leaves, as the phone's find bar does (viewer.md
    /// 「휴대폰 등급」 찾기).
    #[must_use]
    pub fn stretch(mut self) -> Self {
        self.stretch = true;
        self
    }

    /// Keeps room in the row for `count` and the result buttons whether or not a search shows
    /// them, so opening the find changes no step of the row.
    #[must_use]
    pub fn reserve(mut self, count: Label) -> Self {
        self.reserve = Some(count);
        self
    }

    /// Draws the previous and next result buttons after the labels.
    #[must_use]
    pub fn steps(mut self, steps: FindSteps) -> Self {
        self.steps = Some(steps);
        self
    }

    /// Shows `shortcut`, the command's key in the platform's notation, at the field's end while
    /// it is empty (「⌘F」).
    #[must_use]
    pub fn shortcut(mut self, shortcut: ScreenText) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Shows `label` after the field, as the result count is.
    #[must_use]
    pub fn after(mut self, label: Label) -> Self {
        self.after.push(label);
        self
    }

    /// Whether it can be edited; with no presentation open it cannot.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Gives the field the keyboard this frame (「슬라이드에서 찾기」, ⌘F); a field shown as an
    /// icon button opens under it first.
    #[must_use]
    pub fn focus(mut self, focus: bool) -> Self {
        self.focus = focus;
        self
    }
}

/// One item of the toolbar row.
#[derive(Debug)]
pub enum ToolbarItem<'a, A> {
    /// A button.
    Button(ToolbarCommand<A>),
    /// The line between two groups of buttons.
    Separator,
    /// The find field.
    Find(FindField<'a>),
}

/// What the toolbar's user did this frame.
#[derive(Debug)]
pub struct ToolbarResponse<A> {
    /// The action of the button pressed, in the row or in 「더 보기」.
    pub pressed: Option<A>,
    /// The find field, where it is drawn this frame.
    pub find: Option<Response>,
    /// The result step pressed after the field.
    pub step: Option<FindStep>,
    /// The find field's popup, where it stands while the row shows the field as its button,
    /// for the app to put the results list under it.
    pub find_popup: Option<Rect>,
}

impl<A> Default for ToolbarResponse<A> {
    fn default() -> Self {
        ToolbarResponse {
            pressed: None,
            find: None,
            step: None,
            find_popup: None,
        }
    }
}

/// How one item stands in the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// With its name, or the find field at its width.
    Full,
    /// As its icon alone.
    Icon,
    /// In 「더 보기」.
    Menu,
}

/// How the row is laid out: each item's place and the find field's width.
#[derive(Clone, Debug, PartialEq)]
struct Plan {
    shown: Vec<Shown>,
    find_width: f32,
}

/// The widths the plan is chosen from.
struct Widths {
    full: Vec<f32>,
    icon: f32,
    separator: f32,
    /// The find field's labels after it, with their gaps, or the room kept for them.
    after: f32,
    /// What of `after` is drawn this frame.
    after_drawn: f32,
    /// The find field's full width: [`FIND_WIDTH`], or wider when its hint and its key need
    /// more, since a widget never cuts the app's words.
    find_full: f32,
    /// The narrowest the find field is drawn before it becomes an icon: [`FIND_NARROW`] when its
    /// hint fits there without the key, else its full width.
    find_narrow: f32,
    /// The space between items.
    gap: f32,
}

/// The toolbar row: its items fitted to the width it is drawn in.
#[derive(Debug)]
pub struct Toolbar<'a, A> {
    look: &'a Look,
    l10n: &'a Localizer,
    items: Vec<ToolbarItem<'a, A>>,
    find_first: bool,
    find_button: bool,
}

impl<'a, A: Clone> Toolbar<'a, A> {
    /// The row of `items`, its own words (「더 보기」) in `l10n`'s language.
    #[must_use]
    pub fn new(look: &'a Look, l10n: &'a Localizer, items: Vec<ToolbarItem<'a, A>>) -> Self {
        Toolbar {
            look,
            l10n,
            items,
            find_first: false,
            find_button: false,
        }
    }

    /// Turns the find field into its button before the names of the pinned buttons are hidden,
    /// as the touch screens' steps do: 「열기」 keeps its name down to the narrow class
    /// (viewer.md 「너비 등급과 터치 배치」 도구 막대).
    #[must_use]
    pub fn find_first(mut self) -> Self {
        self.find_first = true;
        self
    }

    /// Shows the find field as its button whatever the width, its field in the button's popup:
    /// the touch screens' medium and narrow classes (viewer.md 「너비 등급과 터치 배치」 도구 막대).
    #[must_use]
    pub fn find_button(mut self, button: bool) -> Self {
        self.find_button = button;
        self
    }

    fn widths(&self, ui: &Ui) -> Widths {
        let icon = ToolbarButton::icon_width(ui);
        let gap = Metrics::of(ui).toolbar_gap;
        let mut after = 0.0;
        let mut after_drawn = 0.0;
        let mut find_full = FIND_WIDTH;
        let mut find_narrow = FIND_WIDTH;
        let full = self
            .items
            .iter()
            .map(|item| match item {
                ToolbarItem::Button(c) if c.icon_only => icon,
                ToolbarItem::Button(c) => button(self.look, c).width(ui),
                ToolbarItem::Separator => separator_width(),
                ToolbarItem::Find(f) => {
                    after = f.after.iter().map(|l| gap + l.measure(ui)).sum::<f32>()
                        + f.steps.as_ref().map_or(0.0, |_| 2.0 * (gap + icon));
                    after_drawn = after;
                    if let Some(count) = &f.reserve {
                        after = after.max(gap + count.measure(ui) + 2.0 * (gap + icon));
                    }
                    let hint = Label::new(f.name.clone()).measure(ui);
                    let key = f
                        .shortcut
                        .as_ref()
                        .map_or(0.0, |k| FIELD_GAP + shortcut_galley(ui, k).size().x);
                    // The text edit keeps room for its cursor after the text.
                    let cursor = ui.visuals().text_cursor.stroke.width;
                    let needs = FIELD_PADDING * 2.0
                        + f32::from(IconSize::S14.points())
                        + FIELD_GAP
                        + hint
                        + cursor
                        + key;
                    find_full = needs.max(FIND_WIDTH);
                    // Narrowed, the field shows its hint without the key, which stays in the
                    // command's tooltip and menu row.
                    find_narrow = match needs - key <= FIND_NARROW {
                        true => FIND_NARROW,
                        false => find_full,
                    };
                    find_full
                }
            })
            .collect();
        Widths {
            full,
            icon,
            separator: separator_width(),
            after,
            find_full,
            find_narrow,
            gap,
            after_drawn,
        }
    }

    fn width_of(&self, plan: &Plan, w: &Widths) -> f32 {
        let gap = w.gap;
        let mut total = 0.0;
        let mut count: usize = 0;
        let separators = self.visible_separators(plan);
        for (i, item) in self.items.iter().enumerate() {
            let width = match (item, plan.shown[i]) {
                (_, Shown::Menu) => continue,
                (ToolbarItem::Separator, _) if !separators[i] => continue,
                (ToolbarItem::Separator, _) => w.separator,
                (ToolbarItem::Button(_), Shown::Full) => w.full[i],
                (ToolbarItem::Find(_), Shown::Full) => plan.find_width + w.after,
                (_, Shown::Icon) => w.icon,
            };
            total += width;
            count += 1;
        }
        if plan.shown.contains(&Shown::Menu) {
            total += w.icon;
            count += 1;
        }
        total + gap * count.saturating_sub(1) as f32
    }

    /// Which separators stand in the row: those with a shown item on both sides, unless a
    /// neighbour is a button kept in 「더 보기」 however wide the window is.
    fn visible_separators(&self, plan: &Plan) -> Vec<bool> {
        let shown: Vec<bool> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                !matches!(item, ToolbarItem::Separator) && plan.shown[i] != Shown::Menu
            })
            .collect();
        let kept = |j: usize| matches!(&self.items[j], ToolbarItem::Button(c) if c.in_menu);
        (0..self.items.len())
            .map(|i| {
                matches!(self.items[i], ToolbarItem::Separator)
                    && shown[..i].iter().any(|s| *s)
                    && shown[i + 1..]
                        .iter()
                        .zip(&self.items[i + 1..])
                        .take_while(|(_, item)| !matches!(item, ToolbarItem::Separator))
                        .any(|(s, _)| *s)
                    && !(i > 0 && kept(i - 1))
                    && !(i + 1 < self.items.len() && kept(i + 1))
            })
            .collect()
    }

    /// Which separators stand in 「더 보기」: those between two buttons kept there however
    /// wide the window is (the phone's view buttons │ 「메모」 │ 「PDF로 내보내기」).
    fn menu_separators(&self, plan: &Plan) -> Vec<bool> {
        let item = |i: usize| !matches!(self.items[i], ToolbarItem::Separator);
        let in_menu = |j: usize| {
            plan.shown[j] == Shown::Menu
                && matches!(&self.items[j], ToolbarItem::Button(c) if c.in_menu)
        };
        (0..self.items.len())
            .map(|i| {
                !item(i)
                    && (0..i).rev().find(|j| item(*j)).is_some_and(in_menu)
                    && (i + 1..self.items.len())
                        .find(|j| item(*j))
                        .is_some_and(in_menu)
            })
            .collect()
    }

    /// The first plan of the narrow-window steps that fits `available`, or the last one.
    fn plan(&self, available: f32, w: &Widths) -> Plan {
        let n = self.items.len();
        let shown = self
            .items
            .iter()
            .map(|item| match item {
                ToolbarItem::Button(c) if c.in_menu => Shown::Menu,
                ToolbarItem::Find(_) if self.find_button => Shown::Icon,
                _ => Shown::Full,
            })
            .collect();
        let mut plan = Plan {
            shown,
            find_width: w.find_full,
        };
        let stretch = self
            .items
            .iter()
            .any(|item| matches!(item, ToolbarItem::Find(f) if f.stretch));
        // A stretched field takes what the row leaves, whatever that is.
        if stretch {
            let rest = self.width_of(&plan, w) - plan.find_width - (w.after - w.after_drawn);
            plan.find_width = (available - rest).floor().max(FIND_NARROW);
            return plan;
        }
        if self.width_of(&plan, w) <= available {
            return plan;
        }
        // Names hidden group by group, the right group first.
        let mut groups: Vec<Vec<usize>> = vec![Vec::new()];
        for (i, item) in self.items.iter().enumerate() {
            match item {
                ToolbarItem::Separator => groups.push(Vec::new()),
                ToolbarItem::Button(c) if c.icon.is_some() && !c.in_menu => {
                    if let Some(g) = groups.last_mut() {
                        g.push(i);
                    }
                }
                ToolbarItem::Button(_) => {}
                ToolbarItem::Find(_) => {}
            }
        }
        // A group holding a pinned button keeps its names until the find field is a button,
        // when the steps say so.
        let pinned_group = |group: &Vec<usize>| {
            group
                .iter()
                .any(|i| matches!(&self.items[*i], ToolbarItem::Button(c) if c.pinned))
        };
        let (late, early): (Vec<&Vec<usize>>, Vec<&Vec<usize>>) = groups
            .iter()
            .partition(|g| self.find_first && pinned_group(g));
        for group in early.iter().rev() {
            for i in *group {
                plan.shown[*i] = Shown::Icon;
            }
            if self.width_of(&plan, w) <= available {
                return plan;
            }
        }
        // The find field narrowed, then an icon button.
        if let Some(find) = self
            .items
            .iter()
            .position(|item| matches!(item, ToolbarItem::Find(_)))
        {
            if w.find_narrow < plan.find_width {
                plan.find_width = w.find_narrow;
                if self.width_of(&plan, w) <= available {
                    return plan;
                }
            }
            plan.shown[find] = Shown::Icon;
            if self.width_of(&plan, w) <= available {
                return plan;
            }
        }
        for group in late.iter().rev() {
            for i in *group {
                plan.shown[*i] = Shown::Icon;
            }
            if self.width_of(&plan, w) <= available {
                return plan;
            }
        }
        // The buttons that still do not fit, from the end, into 「더 보기」.
        for i in (0..n).rev() {
            let movable = match &self.items[i] {
                ToolbarItem::Button(c) => !c.pinned,
                ToolbarItem::Find(_) => true,
                ToolbarItem::Separator => false,
            };
            if movable {
                plan.shown[i] = Shown::Menu;
                if self.width_of(&plan, w) <= available {
                    return plan;
                }
            }
        }
        plan
    }

    /// Draws the row in `ui`'s width; what was pressed and where the find field is.
    pub fn show(self, ui: &mut Ui) -> ToolbarResponse<A> {
        let widths = self.widths(ui);
        let plan = self.plan(ui.available_width(), &widths);
        let separators = self.visible_separators(&plan);
        let menu_separators = self.menu_separators(&plan);
        // The find field and what follows it (「설정」) stand at the row's right end (viewer.md
        // 「창 구성」 도구 막대): the width the row leaves goes before the first of them shown.
        // The room kept for the find's count and result buttons, not drawn yet, goes before the
        // right group with the rest.
        let kept = match plan
            .shown
            .iter()
            .zip(&self.items)
            .any(|(s, i)| *s == Shown::Full && matches!(i, ToolbarItem::Find(_)))
        {
            true => widths.after - widths.after_drawn,
            false => 0.0,
        };
        let slack = (ui.available_width() - self.width_of(&plan, &widths) + kept).max(0.0);
        let right_from = self
            .items
            .iter()
            .position(|item| match item {
                ToolbarItem::Find(_) => true,
                ToolbarItem::Button(c) => c.at_end,
                ToolbarItem::Separator => false,
            })
            .and_then(|find| (find..plan.shown.len()).find(|i| plan.shown[*i] != Shown::Menu));
        let id = ui.make_persistent_id("slideglance-look toolbar");
        let find_open_id = id.with("find open");
        let mut answer = ToolbarResponse::default();
        let mut menu = Vec::new();
        let mut more: Option<Response> = None;
        let mut find_anchor: Option<Response> = None;
        let mut find_field = None;
        let look = self.look;
        // 「더 보기」 stands at the right end, first of the right group (mockup 「뷰어 · 좁은 창 ·
        // 더 보기」), wherever the items it holds stood in the row.
        let has_menu = plan.shown.contains(&Shown::Menu);
        let more_late = right_from
            .is_some_and(|r| matches!(&self.items[r], ToolbarItem::Button(c) if c.at_end));
        let last_shown = (0..plan.shown.len()).rev().find(|i| {
            plan.shown[*i] != Shown::Menu && !matches!(self.items[*i], ToolbarItem::Separator)
        });
        let more_name = self.l10n.text(keys::LOOK_TOOLBAR_MORE);
        let more_button = |ui: &mut Ui| {
            ui.add(ToolbarButton::icon_only(
                look,
                Icon::MoreHorizontal,
                more_name.clone(),
            ))
        };
        for (i, item) in self.items.into_iter().enumerate() {
            let shown = plan.shown[i];
            // 「더 보기」 stands first in the right group, or, where that group starts with a
            // button kept at the end (the phone's find), just before its last button (「설정」),
            // as the phone's toolbar has it (mockup 「뷰어 휴대폰 · 기본 · 세로」).
            if Some(i) == right_from {
                ui.add_space(slack);
                if has_menu && !more_late {
                    more = Some(more_button(ui));
                }
            }
            if has_menu && more_late && more.is_none() && Some(i) == last_shown {
                more = Some(more_button(ui));
            }
            if shown == Shown::Menu {
                menu.push(item);
                continue;
            }
            match item {
                ToolbarItem::Separator => {
                    if separators[i] {
                        toolbar_separator(ui);
                    } else if menu_separators[i] {
                        menu.push(ToolbarItem::Separator);
                    }
                }
                ToolbarItem::Button(c) => {
                    let button = match (shown, c.icon) {
                        (Shown::Full, _) | (_, None) if !c.icon_only => button(look, &c),
                        (_, Some(icon)) => ToolbarButton::icon_only(look, icon, c.text.clone()),
                        (_, None) => button(look, &c),
                    }
                    .on(c.on)
                    .enabled(c.enabled);
                    if ui.add(button).clicked() {
                        answer.pressed = Some(c.action);
                    }
                }
                ToolbarItem::Find(f) if shown == Shown::Full => {
                    let FindField {
                        query,
                        name,
                        shortcut,
                        after,
                        steps,
                        reserve: _,
                        stretch: _,
                        focus,
                        enabled,
                    } = f;
                    let mut field = TextField::new(look, query, name.clone(), plan.find_width)
                        .icon(Icon::Search)
                        .hint(name)
                        .enabled(enabled);
                    if let Some(shortcut) = shortcut
                        && plan.find_width >= widths.find_full
                    {
                        field = field.shortcut(shortcut);
                    }
                    let field = ui.add(field);
                    if focus {
                        field.request_focus();
                    }
                    for label in after {
                        ui.add(label);
                    }
                    if let Some(steps) = steps {
                        answer.step = step_buttons(ui, look, steps);
                    }
                    answer.find = Some(field);
                }
                ToolbarItem::Find(f) => {
                    // On while its popup is open (mockup 「뷰어 태블릿 · 찾기 · 화상 키보드」).
                    let open = f.focus
                        || ui
                            .data(|d| d.get_temp::<bool>(find_open_id))
                            .unwrap_or(false);
                    let button = ui
                        .add(ToolbarButton::icon_only(look, Icon::Search, f.name.clone()).on(open));
                    if button.clicked() {
                        toggle(ui, find_open_id);
                    }
                    find_anchor = Some(button);
                    find_field = Some(f);
                }
            }
        }
        if has_menu && more.is_none() {
            ui.add_space(slack);
            more = Some(more_button(ui));
        }
        if let Some(more) = &more {
            let popup = Popup::menu(more).frame(menu_frame(MenuKind::Light, colors(ui)));
            popup.show(|ui| {
                // Rows stand one under the next with no gap, as the mockup's menus draw them.
                ui.spacing_mut().item_spacing.y = 0.0;
                for item in menu {
                    match item {
                        ToolbarItem::Button(c) => {
                            let mut row =
                                MenuItem::new(look, MenuKind::Light, c.text).enabled(c.enabled);
                            if let Some(icon) = c.icon {
                                row = row.icon(icon);
                            }
                            if ui.add(row).clicked() {
                                answer.pressed = Some(c.action);
                            }
                        }
                        ToolbarItem::Find(f) => {
                            let row = MenuItem::new(look, MenuKind::Light, f.name.clone())
                                .icon(Icon::Search);
                            if ui.add(row).clicked() {
                                set_open(ui, find_open_id, true);
                            }
                            find_field = Some(f);
                        }
                        ToolbarItem::Separator => {
                            menu_separator(ui, MenuKind::Light);
                        }
                    }
                }
            });
            if find_anchor.is_none() {
                find_anchor = Some(more.clone());
            }
        }
        if let (Some(anchor), Some(f)) = (find_anchor, find_field)
            && let Some((field, step, popup)) = find_popup(ui, look, find_open_id, &anchor, f)
        {
            answer.find = Some(field);
            answer.step = answer.step.or(step);
            answer.find_popup = Some(popup);
        }
        answer
    }
}

/// The find field shown under `anchor` while the row has no room for it, open while `open_id`
/// says so or a command asks the field to take the keyboard; a click outside it or Escape closes
/// it.
fn find_popup(
    ui: &Ui,
    look: &Look,
    open_id: Id,
    anchor: &Response,
    f: FindField<'_>,
) -> Option<(Response, Option<FindStep>, Rect)> {
    if f.focus {
        set_open(ui, open_id, true);
    }
    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let FindField {
        query,
        name,
        shortcut,
        after,
        steps,
        reserve: _,
        stretch: _,
        focus,
        enabled: _,
    } = f;
    let shown = Popup::from_response(anchor)
        .id(open_id.with("popup"))
        .open(open)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(menu_frame(MenuKind::Light, colors(ui)))
        .show(|ui| {
            ui.horizontal(|ui| {
                let mut field = TextField::new(look, query, name.clone(), FIND_WIDTH)
                    .icon(Icon::Search)
                    .hint(name);
                if let Some(shortcut) = shortcut {
                    field = field.shortcut(shortcut);
                }
                let field = ui.add(field);
                if focus {
                    field.request_focus();
                }
                for label in after {
                    ui.add(label);
                }
                let step = steps.and_then(|steps| step_buttons(ui, look, steps));
                (field, step)
            })
            .inner
        })?;
    // A click outside or Escape closes it; Escape also takes the keyboard from the field.
    let escaped = ui.input(|i| i.key_pressed(Key::Escape));
    if (shown.response.clicked_elsewhere() && !anchor.clicked()) || escaped {
        set_open(ui, open_id, false);
    }
    let (field, step) = shown.inner;
    Some((field, step, shown.response.rect))
}

/// The previous and next result buttons; the one pressed.
fn step_buttons(ui: &mut Ui, look: &Look, steps: FindSteps) -> Option<FindStep> {
    let previous =
        ToolbarButton::icon_only(look, Icon::ChevronUp, steps.previous).enabled(steps.enabled);
    let next = ToolbarButton::icon_only(look, Icon::ChevronDown, steps.next).enabled(steps.enabled);
    let mut step = None;
    if ui.add(previous).clicked() {
        step = Some(FindStep::Previous);
    }
    if ui.add(next).clicked() {
        step = Some(FindStep::Next);
    }
    step
}

fn toggle(ui: &Ui, id: Id) {
    let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    set_open(ui, id, !open);
}

fn set_open(ui: &Ui, id: Id, open: bool) {
    ui.data_mut(|d| d.insert_temp(id, open));
}

/// The button of `c` with its name shown.
fn button<'a, A>(look: &'a Look, c: &ToolbarCommand<A>) -> ToolbarButton<'a> {
    match c.icon {
        Some(icon) => ToolbarButton::new(look, icon, c.text.clone()),
        None => ToolbarButton::text(look, c.text.clone()),
    }
}

/// A separator's width with its margins.
fn separator_width() -> f32 {
    1.0 + SEPARATOR_MARGIN * 2.0
}
