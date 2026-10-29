//! A row of colour swatches to choose one from (mockup `vwSwatches`, `.vw-sw`): the pen's ink
//! colours and the laser pointer's in the settings and the pen menu.

use egui::{Color32, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};
use slideglance_l10n::ScreenText;

use crate::palette::colors;
use crate::tokens::swatch::{BORDER, BORDER_WIDTH, GAP, RING, RING_GAP, RING_WIDTH, SIDE};

/// The colours `swatches`, each named for a screen reader, `chosen` ringed in the selection
/// colour; a press chooses one.
#[derive(Debug)]
pub struct Swatches<'a> {
    swatches: &'a [(Color32, ScreenText)],
    chosen: Option<usize>,
}

impl<'a> Swatches<'a> {
    #[must_use]
    pub fn new(swatches: &'a [(Color32, ScreenText)], chosen: Option<usize>) -> Self {
        Swatches { swatches, chosen }
    }

    /// Draws the row; the swatch pressed this frame.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let mut picked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (i, (color, name)) in self.swatches.iter().enumerate() {
                if swatch(ui, *color, name, self.chosen == Some(i)).clicked() {
                    picked = Some(i);
                }
            }
        });
        picked
    }
}

/// One swatch: a disc `SIDE` across with a faint border; chosen, a white ring and a ring of the
/// selection colour around it.
fn swatch(ui: &mut Ui, color: Color32, name: &ScreenText, chosen: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
    let painter = ui.painter();
    let center = rect.center();
    let radius = SIDE / 2.0;
    painter.circle_filled(center, radius, color);
    painter.circle_stroke(center, radius, Stroke::new(BORDER_WIDTH, BORDER));
    if chosen {
        painter.circle_stroke(center, radius + RING_GAP / 2.0, Stroke::new(RING_GAP, RING));
        painter.circle_stroke(
            center,
            radius + RING_GAP + RING_WIDTH / 2.0,
            Stroke::new(RING_WIDTH, colors(ui).select),
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            Rect::from_center_size(center, vec2(SIDE, SIDE)).expand(RING_GAP + RING_WIDTH + 1.0),
            2.0,
            Stroke::new(BORDER_WIDTH, colors(ui).accent),
            StrokeKind::Outside,
        );
    }
    let name = name.as_str().to_owned();
    response
        .widget_info(move || WidgetInfo::selected(Role::RadioButton, true, chosen, name.clone()));
    response
}
