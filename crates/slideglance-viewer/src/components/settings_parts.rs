//! The parts of the settings and about pages that only the viewer draws: the page's title, a
//! group of settings under its title, the breadcrumb above the license list and the about card.

use egui::{
    Align, FontFamily, FontId, Label as EguiLabel, Layout, Rect, Response, RichText, Role, Sense,
    Ui, Widget, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::fonts::bold;
use slideglance_look::form::Form;
use slideglance_look::palette::colors;
use slideglance_look::tokens::{about, page, settings, text};
use slideglance_look::widgets::Logo;
use slideglance_look::{Icon, IconSize, Look};

/// The title of an information page: 24 points, bold, with the space the page keeps under it
/// (viewer.md 「정보 쪽」, mockup `.bs-page h3`).
#[derive(Debug)]
pub(crate) struct PageTitle(pub ScreenText);

impl Widget for PageTitle {
    fn ui(self, ui: &mut Ui) -> Response {
        let rich = RichText::new(self.0.as_str())
            .size(text::PAGE_TITLE)
            .family(bold())
            .color(colors(ui).ink);
        let response = ui.add(EguiLabel::new(rich).selectable(false).extend());
        ui.add_space(page::TITLE_GAP);
        response
    }
}

/// A group of settings: its title, bold, with the rows it holds drawn by the caller, and the
/// space that keeps it from the next group (mockup `.vw-sg`).
#[derive(Debug)]
pub(crate) struct SettingGroup {
    title: Option<ScreenText>,
}

impl SettingGroup {
    /// A group with no title.
    pub(crate) fn untitled() -> Self {
        SettingGroup { title: None }
    }

    /// A group titled `title`.
    pub(crate) fn titled(title: ScreenText) -> Self {
        SettingGroup { title: Some(title) }
    }

    /// Draws the group, its rows drawn by `rows`.
    pub(crate) fn show<R>(self, ui: &mut Ui, rows: impl FnOnce(&mut Ui) -> R) -> R {
        if let Some(title) = &self.title {
            let rich = RichText::new(title.as_str())
                .size(settings::GROUP_TITLE)
                .family(bold())
                .color(colors(ui).ink);
            ui.add(EguiLabel::new(rich).selectable(false).extend());
            ui.add_space(settings::GROUP_TITLE_GAP);
        }
        let inner = rows(ui);
        ui.add_space(settings::GROUP_GAP);
        inner
    }
}

/// The path above a page one level down: the parent's name as a link, an arrow and the page's
/// own name (mockup `.vw-crumb`). Says whether the parent was pressed.
#[derive(Debug)]
pub(crate) struct Crumb<'a> {
    look: &'a Look,
    parent: ScreenText,
    current: ScreenText,
}

impl<'a> Crumb<'a> {
    pub(crate) fn new(look: &'a Look, parent: ScreenText, current: ScreenText) -> Self {
        Crumb {
            look,
            parent,
            current,
        }
    }

    /// Draws the path; whether the parent's name was pressed.
    pub(crate) fn show(self, ui: &mut Ui) -> bool {
        let font = |ui: &Ui, text: &ScreenText, color| {
            ui.painter().layout_no_wrap(
                text.as_str().to_owned(),
                FontId::new(text::LARGE, FontFamily::Proportional),
                color,
            )
        };
        let parent = font(ui, &self.parent, colors(ui).link);
        let current = font(ui, &self.current, colors(ui).ink_2);
        let arrow = f32::from(IconSize::S12.points());
        let height = parent.size().y.max(arrow);
        let width = parent.size().x + about::CRUMB_GAP * 2.0 + arrow + current.size().x;
        // Only the parent's name takes a press; the path itself is not a control.
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let parent_rect = Rect::from_min_size(rect.min, parent.size());
        let parent_response = ui.interact(parent_rect, response.id.with("parent"), Sense::click());
        let mut x = rect.left();
        ui.painter().galley(
            pos2(x, rect.center().y - parent.size().y / 2.0),
            parent,
            colors(ui).link,
        );
        x += parent_rect.width() + about::CRUMB_GAP;
        self.look.paint_icon(
            ui,
            Icon::ChevronRight,
            IconSize::S12,
            pos2(x, rect.center().y - arrow / 2.0),
            colors(ui).ink_2,
            true,
        );
        x += arrow + about::CRUMB_GAP;
        ui.painter().galley(
            pos2(x, rect.center().y - current.size().y / 2.0),
            current,
            colors(ui).ink_2,
        );
        ui.add_space(about::CRUMB_BELOW);
        // The page's own name is read out after its parent, as the path shows it.
        let current_rect = Rect::from_min_max(pos2(x, rect.top()), rect.max);
        let current_name = self.current.as_str().to_owned();
        ui.interact(current_rect, response.id.with("current"), Sense::hover())
            .widget_info(move || WidgetInfo::labeled(Role::Label, true, current_name.clone()));
        let name = self.parent.as_str().to_owned();
        parent_response.widget_info(move || WidgetInfo::labeled(Role::Link, true, name.clone()));
        parent_response.clicked()
    }
}

/// The about card: the logo, the app's name, its version, a list of facts and the buttons
/// below them, laid out as the mockup's `.vw-about` (viewer.md 「정보 쪽」).
#[derive(Debug)]
pub(crate) struct AboutCard {
    logo: Logo,
    name: &'static str,
    version: ScreenText,
    facts: Vec<(ScreenText, ScreenText)>,
}

impl AboutCard {
    /// The card of the app called `name` (the product's name, which is not translated) with
    /// its `logo`, its `version` line and the `facts` as label and value.
    pub(crate) fn new(
        logo: Logo,
        name: &'static str,
        version: ScreenText,
        facts: Vec<(ScreenText, ScreenText)>,
    ) -> Self {
        AboutCard {
            logo,
            name,
            version,
            facts,
        }
    }

    /// Draws the card, the buttons under the facts drawn by `actions`.
    /// On a phone the logo stands above the text (viewer.md 「휴대폰 등급」 설정).
    pub(crate) fn show<R>(self, ui: &mut Ui, actions: impl FnOnce(&mut Ui) -> R) -> R {
        let layout = match Form::get(ui.ctx()).phone {
            true => Layout::top_down(Align::Min),
            false => Layout::left_to_right(Align::Min),
        };
        ui.with_layout(layout, |ui| {
            ui.spacing_mut().item_spacing = vec2(about::GAP, about::GAP);
            ui.add(self.logo);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let name = RichText::new(self.name)
                    .size(about::NAME)
                    .family(bold())
                    .color(colors(ui).ink);
                ui.add_space(about::NAME_ABOVE);
                ui.add(EguiLabel::new(name).selectable(false).extend());
                ui.add_space(about::NAME_BELOW);
                let version = RichText::new(self.version.as_str())
                    .size(text::LARGE)
                    .family(FontFamily::Proportional)
                    .color(colors(ui).ink_2);
                ui.add(EguiLabel::new(version).selectable(false).wrap());
                ui.add_space(about::FACTS_TOP);
                // The labels share a column as wide as the widest of them (at least
                // `FACT_LABEL`); the values wrap in what is left, so no text is cut.
                let label_width = self
                    .facts
                    .iter()
                    .map(|(label, _)| {
                        ui.painter()
                            .layout_no_wrap(
                                label.as_str().to_owned(),
                                FontId::new(text::LARGE, FontFamily::Proportional),
                                colors(ui).ink_2,
                            )
                            .size()
                            .x
                    })
                    .fold(about::FACT_LABEL, f32::max);
                for (index, (label, value)) in self.facts.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = about::FACT_GAP.0;
                        ui.allocate_ui(vec2(label_width, 0.0), |ui| {
                            ui.set_min_width(label_width);
                            let label = RichText::new(label.as_str())
                                .size(text::LARGE)
                                .family(FontFamily::Proportional)
                                .color(colors(ui).ink_2);
                            ui.add(EguiLabel::new(label).selectable(false).extend());
                        });
                        let value = RichText::new(value.as_str())
                            .size(text::LARGE)
                            .family(FontFamily::Proportional)
                            .color(colors(ui).ink);
                        ui.add(EguiLabel::new(value).selectable(false).wrap());
                    });
                    // The gap stands between facts, not after the last (mockup `dl` row gap).
                    if index + 1 < self.facts.len() {
                        ui.add_space(about::FACT_GAP.1);
                    }
                }
                ui.add_space(about::ACTIONS_TOP);
                actions(ui)
            })
            .inner
        })
        .inner
    }
}
