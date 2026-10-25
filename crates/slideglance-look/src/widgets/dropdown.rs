//! The dropdown: a box showing the chosen value, with a list of the values under it while open.
//! A screen reader presses it, opens and closes its list (AccessKit Click, Expand, Collapse)
//! and picks from the list as a pointer does.

use egui::accesskit::Action;
use egui::{
    CornerRadius, FontFamily, Popup, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::line;
use super::menu::{MenuItem, MenuKind, menu_frame};
use crate::Look;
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
        }
    }

    /// Whether a value can be chosen.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws the box in `ui`; the value of the name pressed in the list, if one was.
    pub fn show(self, ui: &mut Ui) -> Option<T> {
        let shown = self.options.get(self.chosen).map(|(_, name)| name.clone());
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
        let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), sense);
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
            let radius = CornerRadius::same(RADIUS);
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
                    CornerRadius::same(RADIUS + 1),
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
        let value = shown.as_ref().map_or("", ScreenText::as_str);
        let label = format!("{}: {value}", self.name.as_str());
        response.widget_info(move || WidgetInfo::labeled(Role::ComboBox, true, label.clone()));
        let picked = pick(&self, &response, width);
        // Whether the list is open as this frame leaves it: a press this frame opened or
        // closed it.
        let open = Popup::is_id_open(ui.ctx(), list);
        let enabled = self.enabled;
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
    Popup::menu(response)
        .frame(menu_frame(MenuKind::Light, colors_of(&response.ctx)))
        .gap(LIST_GAP)
        .width(width)
        .show(|ui| {
            // Rows stand one under the next with no gap, as the mockup's `.vw-ddm` draws them.
            ui.spacing_mut().item_spacing.y = 0.0;
            // As wide as the box, less the list's border.
            ui.set_min_width(width - 2.0 * LINE_WIDTH);
            for (index, (value, name)) in dropdown.options.iter().enumerate() {
                let row = MenuItem::new(dropdown.look, MenuKind::Light, name.clone())
                    .checked(index == dropdown.chosen);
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
