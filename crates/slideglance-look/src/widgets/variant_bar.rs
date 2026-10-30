//! The document variant bar under the toolbar (viewer.md 「문서 변형」, mockup `vwVariantBar`):
//! its name, one dropdown per axis showing 「<axis>: <option>」 and listing the axis's options,
//! and a note at its right end. What is picked changes what the window shows, nothing else.

use egui::{Align, Layout, Role, Sense, Ui};
use slideglance_l10n::ScreenText;

use super::{Dropdown, Label, Tone, line_within, name};
use crate::Look;
use crate::palette::colors;
use crate::tokens::text;
use crate::tokens::variants::{DROPDOWN_HEIGHT, DROPDOWN_RADIUS, DROPDOWN_WIDTH, GAP};

/// One axis of the bar: its name (for screen readers), what its box shows, its options as a
/// value and a name each, and the index of the one viewed.
#[derive(Debug)]
pub struct VariantAxis<T> {
    pub name: ScreenText,
    pub shown: ScreenText,
    pub options: Vec<(T, ScreenText)>,
    pub chosen: usize,
}

/// The bar's content: its name, its axes left to right and its note at the right end.
#[derive(Debug)]
pub struct VariantBar<'a, T> {
    look: &'a Look,
    name: ScreenText,
    axes: Vec<VariantAxis<T>>,
    note: ScreenText,
}

impl<'a, T: Clone> VariantBar<'a, T> {
    #[must_use]
    pub fn new(
        look: &'a Look,
        name: ScreenText,
        axes: Vec<VariantAxis<T>>,
        note: ScreenText,
    ) -> Self {
        VariantBar {
            look,
            name,
            axes,
            note,
        }
    }

    /// Draws the bar's content in `ui`, a row [`crate::tokens::variants::HEIGHT`] high; the
    /// axis whose option was picked, by its index, and the option's value.
    pub fn show(self, ui: &mut Ui) -> Option<(usize, T)> {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.add(Label::new(self.name).tone(Tone::Secondary));
        let mut picked = None;
        for (index, axis) in self.axes.into_iter().enumerate() {
            let answer = Dropdown::new(
                self.look,
                axis.name,
                axis.options,
                axis.chosen,
                DROPDOWN_WIDTH,
            )
            .shown(axis.shown)
            .size(DROPDOWN_HEIGHT, DROPDOWN_RADIUS)
            .show(ui);
            if let Some(value) = answer {
                picked = Some((index, value));
            }
        }
        // The note takes what the axes leave at the right end, cut with an ellipsis (its whole
        // text the tooltip) when that is too little.
        let ink = colors(ui).ink_3;
        let galley = line_within(
            ui,
            self.note.as_str(),
            text::BODY,
            ink,
            ui.available_width(),
        );
        let cut = galley.elided;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (rect, mut response) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(rect.min, galley, ink);
            if cut {
                response = response.on_hover_text(self.note.as_str());
            }
            name(&response, Role::Label, true, &self.note);
        });
        picked
    }
}
