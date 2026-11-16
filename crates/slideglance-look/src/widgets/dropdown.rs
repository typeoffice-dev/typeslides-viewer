//! The dropdown: a box showing the chosen value, with a list of the values under it while open.
//! A screen reader presses it, opens and closes its list (AccessKit Click, Expand, Collapse)
//! and picks from the list as a pointer does.

use egui::accesskit::Action;
use egui::{
    CornerRadius, FontFamily, Popup, PopupCloseBehavior, Response, Role, Sense, Stroke, StrokeKind,
    Ui, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::line;
use super::menu::{MenuItem, MenuKind, menu_frame, menu_heading};
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::{colors, colors_of};
use crate::tokens::dropdown::*;
use crate::tokens::field::RING;
use crate::tokens::{LINE_WIDTH, text};

/// A dropdown of `options`, each a value of `T` with its name; `chosen` is the index of the
/// one shown. The box is [`HEIGHT`] high and `width` wide; pressed, it opens the list of names
/// under it (the light menu, the chosen name in bold with a check mark), and the name pressed
/// is answered. Screen readers read the box as a button named `name` whose value is the name
/// shown.
#[derive(Debug)]
pub struct Dropdown<'a, T> {
    look: &'a Look,
    name: ScreenText,
    options: Vec<(T, ScreenText)>,
    chosen: usize,
    width: f32,
    enabled: bool,
    /// What the box shows in place of the chosen name (the variant bar's 「크기: 기본」).
    shown: Option<ScreenText>,
    /// Whether no option is chosen: the box shows `shown`, screen readers hear it, and the
    /// list marks no name.
    none: bool,
    height: f32,
    radius: u8,
    /// The names of groups of options, each standing over the option at its index.
    headings: Vec<(usize, ScreenText)>,
}

impl<'a, T: Clone> Dropdown<'a, T> {
    /// The dropdown named `name` (for screen readers) over `options`, showing the one at
    /// `chosen`, `width` points wide.
    #[must_use]
    pub fn new(
        look: &'a Look,
        name: ScreenText,
        options: Vec<(T, ScreenText)>,
        chosen: usize,
        width: f32,
    ) -> Self {
        Dropdown {
            look,
            name,
            options,
            chosen,
            width,
            enabled: true,
            shown: None,
            none: false,
            height: HEIGHT,
            radius: RADIUS,
            headings: Vec::new(),
        }
    }

    /// Shows `text` in the box in place of the chosen name; the list still names each value.
    #[must_use]
    pub fn shown(mut self, text: ScreenText) -> Self {
        self.shown = Some(text);
        self
    }

    /// Chooses none of the options and shows `text` (values that differ, a value the options
    /// do not hold); screen readers hear `text` and the list marks no name.
    #[must_use]
    pub fn unchosen(mut self, text: ScreenText) -> Self {
        self.shown = Some(text);
        self.none = true;
        self
    }

    /// Draws the box `height` points high with corners of `radius` (the variant bar's smaller
    /// box) in place of [`HEIGHT`] and [`RADIUS`].
    #[must_use]
    pub fn size(mut self, height: f32, radius: u8) -> Self {
        self.height = height;
        self.radius = radius;
        self
    }

    /// Names groups of the options in the list: each heading stands over the option at its
    /// index, is not chosen nor reached by the keyboard, and screen readers read it as a
    /// heading.
    #[must_use]
    pub fn headings(mut self, headings: Vec<(usize, ScreenText)>) -> Self {
        self.headings = headings;
        self
    }

    /// Whether a value can be chosen.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws the box in `ui`; the value of the name pressed in the list, if one was.
    pub fn show(self, ui: &mut Ui) -> Option<T> {
        let shown = self
            .shown
            .clone()
            .or_else(|| self.options.get(self.chosen).map(|(_, name)| name.clone()));
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let ink = if self.enabled {
            colors(ui).ink
        } else {
            colors(ui).ink_3
        };
        let galley = shown
            .as_ref()
            .map(|name| line(ui, name, text::BODY, FontFamily::Proportional, ink));
        // The box is as wide as it was asked for, or as wide as its value needs: a widget does
        // not cut the app's text.
        let arrow = f32::from(IconSize::S12.points());
        let needed = galley.as_ref().map_or(0.0, |g| g.size().x) + PADDING * 2.0 + GAP + arrow;
        let width = self.width.max(needed);
        let height = self.height.max(Metrics::of(ui).min_target);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let list = Popup::default_response_id(&response);
        // A screen reader opens and closes the list by AccessKit's Expand and Collapse; its
        // Click is the press egui answers as a pointer's.
        let (expand, collapse) = ui.input(|i| {
            (
                i.has_accesskit_action_request(response.id, Action::Expand),
                i.has_accesskit_action_request(response.id, Action::Collapse),
            )
        });
        if self.enabled && expand {
            Popup::open_id(ui.ctx(), list);
        } else if collapse {
            Popup::close_id(ui.ctx(), list);
        }
        let open = Popup::is_id_open(ui.ctx(), list);
        if ui.is_rect_visible(rect) {
            let radius = CornerRadius::same(self.radius);
            ui.painter().rect_filled(rect, radius, colors(ui).panel);
            let border = if open {
                colors(ui).accent
            } else {
                colors(ui).field_border
            };
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(LINE_WIDTH, border),
                StrokeKind::Inside,
            );
            if open {
                ui.painter().rect_stroke(
                    rect.expand(RING / 2.0),
                    CornerRadius::same(self.radius + 1),
                    Stroke::new(RING, colors(ui).accent_soft),
                    StrokeKind::Middle,
                );
            }
            let arrow_at = pos2(
                rect.right() - PADDING - arrow,
                rect.center().y - arrow / 2.0,
            );
            self.look.paint_icon(
                ui,
                Icon::ChevronDown,
                IconSize::S12,
                arrow_at,
                ink,
                self.enabled,
            );
            if let Some(galley) = galley {
                ui.painter().galley(
                    pos2(
                        rect.left() + PADDING,
                        rect.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    ink,
                );
            }
        }
        // A screen reader hears the name and the chosen name, whatever the box shows; with none
        // chosen, what the box shows.
        let value = match (self.none, &self.shown) {
            (true, Some(text)) => text.as_str(),
            _ => self
                .options
                .get(self.chosen)
                .map_or("", |(_, name)| name.as_str()),
        };
        let label = format!("{}: {value}", self.name.as_str());
        let enabled = self.enabled;
        response.widget_info(move || WidgetInfo::labeled(Role::ComboBox, enabled, label.clone()));
        let picked = pick(&self, &response, width);
        // Whether the list is open as this frame leaves it: a press this frame opened or
        // closed it.
        let open = Popup::is_id_open(ui.ctx(), list);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_expanded(open);
            if enabled {
                node.add_action(Action::Expand);
                node.add_action(Action::Collapse);
            }
        });
        picked
    }
}

/// The list under `response` while it is open, and the value pressed in it.
fn pick<T: Clone>(dropdown: &Dropdown<'_, T>, response: &Response, width: f32) -> Option<T> {
    let mut picked = None;
    // A press in the list closes it only on an option (each pick closes it): a heading pressed
    // leaves it open.
    Popup::menu(response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(menu_frame(MenuKind::Light, colors_of(&response.ctx)))
        .gap(LIST_GAP)
        .width(width)
        .show(|ui| {
            // Rows stand one under the next with no gap, as the mockup's `.vw-ddm` draws them.
            ui.spacing_mut().item_spacing.y = 0.0;
            // As wide as the box, less the list's border.
            ui.set_min_width(width - 2.0 * LINE_WIDTH);
            for (index, (value, name)) in dropdown.options.iter().enumerate() {
                for (_, heading) in dropdown.headings.iter().filter(|(at, _)| *at == index) {
                    menu_heading(ui, MenuKind::Light, heading);
                }
                let row = MenuItem::new(dropdown.look, MenuKind::Light, name.clone())
                    .checked(!dropdown.none && index == dropdown.chosen);
                if ui.add(row).clicked() {
                    picked = Some(value.clone());
                    // A pick closes the list however it was made: a screen reader's press is
                    // not a pointer click the list closes on by itself.
                    ui.close();
                }
            }
        });
    picked
}
