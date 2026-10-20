//! The slide sorter: every slide as a picture in a grid, the slide shown marked. A press
//! picks a slide, a double press or Enter opens it in the normal view, and the arrow keys
//! step across the grid. Only the rows on screen are drawn, through the canvas's pictures.

use egui::{CentralPanel, Color32, Key, ScrollArea, Sense, StrokeKind, Ui, pos2, vec2};

use slideglance_l10n::Args;

use crate::keys::{
    VIEWER_SLIDE_HIDDEN, VIEWER_SLIDES_EMPTY_TITLE, VIEWER_SLIDES_EMPTY_TITLE__HINT,
};
use crate::normal::HIDDEN_VEIL;
use crate::{View, Viewer, shown_in_show};

/// How wide the sorter draws a slide, in screen points.
pub const SORTER_WIDTH: f32 = 220.0;

/// The space between two slides of the grid, in screen points.
const GAP: f32 = 16.0;

/// The height of the line under a slide that carries its number.
const LABEL_HEIGHT: f32 = 20.0;

impl Viewer {
    /// The slide sorter.
    pub(crate) fn sorter(&mut self, ui: &mut Ui) {
        self.sorter_keys(ui);
        self.top_bar(ui);
        CentralPanel::default().show(ui, |ui| self.grid(ui));
    }

    fn sorter_keys(&mut self, ui: &Ui) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let columns = self.sorter_columns.max(1);
        let (right, left, down, up, open) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::Enter),
            )
        });
        if right {
            self.go_to(self.slide + 1);
        } else if left {
            self.go_to(self.slide.saturating_sub(1));
        } else if down {
            self.go_to(self.slide + columns);
        } else if up && self.slide >= columns {
            self.go_to(self.slide - columns);
        } else if open {
            self.set_view(View::Normal);
        }
    }

    fn grid(&mut self, ui: &mut Ui) {
        let (Some(session), Some(Ok(fonts))) = (&self.session, &self.fonts) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let deck = &built.deck;
        let options = fonts.options();
        let Ok((width, slide_height)) = self.canvas.cache_mut().size(deck, 0, &options) else {
            return;
        };
        let height = match width > 0.0 {
            true => SORTER_WIDTH * (slide_height / width) as f32,
            false => SORTER_WIDTH * 0.75,
        };
        let columns = ((ui.available_width() + GAP) / (SORTER_WIDTH + GAP)).floor() as usize;
        let columns = columns.max(1);
        self.sorter_columns = columns;
        let n = deck.slides.len();
        let rows = n.div_ceil(columns);
        let scale = f64::from(SORTER_WIDTH * ui.ctx().pixels_per_point()) / width.max(1.0);
        let (mut picked, mut opened) = (None, None);
        ScrollArea::vertical().show_rows(ui, height + LABEL_HEIGHT + GAP, rows, |ui, shown| {
            for row in shown {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(GAP, 0.0);
                    for index in (row * columns..(row + 1) * columns).take_while(|i| *i < n) {
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(SORTER_WIDTH, height + LABEL_HEIGHT),
                            Sense::click(),
                        );
                        let picture =
                            egui::Rect::from_min_size(rect.min, vec2(SORTER_WIDTH, height));
                        if let Ok((texture, _)) =
                            self.canvas
                                .cache_mut()
                                .picture(ui.ctx(), deck, index, &options, scale)
                        {
                            let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                            ui.painter().image(texture, picture, uv, Color32::WHITE);
                        }
                        let hidden = !shown_in_show(deck, index);
                        if hidden {
                            ui.painter().rect_filled(picture, 0.0, HIDDEN_VEIL);
                        }
                        let stroke = match index == self.slide {
                            true => ui.visuals().selection.stroke,
                            false => ui.visuals().widgets.noninteractive.bg_stroke,
                        };
                        ui.painter()
                            .rect_stroke(picture, 0.0, stroke, StrokeKind::Outside);
                        let number = index as f64 + 1.0;
                        let label = match hidden {
                            true => self.l10n.text_with(
                                VIEWER_SLIDE_HIDDEN,
                                &Args::new().number("number", number),
                            ),
                            false => self.l10n.number(number, Some(0)),
                        };
                        ui.painter().text(
                            pos2(picture.left(), picture.bottom() + 3.0),
                            egui::Align2::LEFT_TOP,
                            label,
                            egui::FontId::proportional(12.0),
                            ui.visuals().text_color(),
                        );
                        if response.double_clicked() {
                            opened = Some(index);
                        } else if response.clicked() {
                            picked = Some(index);
                        }
                    }
                });
                ui.add_space(GAP);
            }
        });
        if n == 0 {
            self.empty_state(
                ui,
                VIEWER_SLIDES_EMPTY_TITLE,
                Some(VIEWER_SLIDES_EMPTY_TITLE__HINT),
            );
        }
        if let Some(index) = opened {
            self.go_to(index);
            self.set_view(View::Normal);
        } else if let Some(index) = picked {
            self.go_to(index);
        }
    }
}
