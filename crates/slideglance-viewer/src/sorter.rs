//! The slide sorter: every slide as a picture in a grid, the slide shown marked. A press
//! picks a slide, a double press or Enter opens it in the normal view (the command
//! 「기본」), and the arrow keys step across the grid. Only the rows on screen are drawn, through the canvas's pictures.
//! The grid stands as viewer.md 「치수」 여러 슬라이드 measures it: previews 200 wide, the first
//! 35 from the workspace's left and 40 from its top, 19 apart in a row and 159 from one row's
//! top to the next for a 16:9 slide (the space under a row's previews kept for a slide of
//! another shape), as many in a row as leave a right margin no narrower than the left.

use egui::{Key, Ui, vec2};
use slideglance_l10n::Args;
use slideglance_look::tokens::slides::{
    SORTER_GAP, SORTER_LEFT, SORTER_ROW_GAP, SORTER_TOP, SORTER_WIDTH,
};
use slideglance_look::widgets::{ListSection, Notice, SectionedList, Surface, WindowLayout};

use crate::commands::Command;
use crate::components::{NumberPlace, SlideTile};
use crate::keys::{
    VIEWER_SLIDE_HIDDEN, VIEWER_SLIDES_EMPTY_TITLE, VIEWER_SLIDES_EMPTY_TITLE__HINT,
};
use crate::{Viewer, shown_in_show};

impl Viewer {
    /// The slide sorter.
    pub(crate) fn sorter(&mut self, ui: &mut Ui) {
        self.sorter_keys(ui);
        let ctx = ui.ctx().clone();
        let mut layout = WindowLayout::new(ui, "sorter");
        self.top_bar(&ctx, &mut layout);
        layout.body(Surface::Workspace, |ui| {
            self.grid(ui);
            self.show_bar(ui);
        });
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
            self.run(ui.ctx(), Command::Normal);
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
        let size = vec2(SORTER_WIDTH, height);
        let room = ui.available_width() - 2.0 * SORTER_LEFT + SORTER_GAP;
        let columns = ((room / (SORTER_WIDTH + SORTER_GAP)).floor() as usize).max(1);
        self.sorter_columns = columns;
        let n = deck.slides.len();
        if n == 0 {
            let empty = Notice::new(self.l10n.text(VIEWER_SLIDES_EMPTY_TITLE))
                .hint(self.l10n.text(VIEWER_SLIDES_EMPTY_TITLE__HINT));
            ui.add(empty);
            return;
        }
        let rows = n.div_ceil(columns);
        let scale = f64::from(SORTER_WIDTH * ui.ctx().pixels_per_point()) / width.max(1.0);
        let sections = [ListSection::rows(rows)];
        let (canvas, l10n, chosen) = (&mut self.canvas, &self.l10n, self.slide);
        let (mut picked, mut opened) = (None, None);
        let list = SectionedList::new(&self.look, "sorter", &sections, height + SORTER_ROW_GAP)
            .top(SORTER_TOP);
        list.show(ui, |ui, row| {
            ui.horizontal(|ui| {
                ui.add_space(SORTER_LEFT);
                ui.spacing_mut().item_spacing = vec2(SORTER_GAP, 0.0);
                let first = row.index * columns;
                for index in (first..first + columns).take_while(|i| *i < n) {
                    let picture = canvas
                        .cache_mut()
                        .picture(ui.ctx(), deck, index, &options, scale)
                        .ok()
                        .map(|(texture, _)| texture);
                    let hidden = !shown_in_show(deck, index);
                    let number = index as f64 + 1.0;
                    let label = match hidden {
                        true => l10n
                            .text_with(VIEWER_SLIDE_HIDDEN, &Args::new().number("number", number)),
                        false => l10n.number(number, Some(0)),
                    };
                    let response = ui.add(
                        SlideTile::new(picture, size, label)
                            .number_place(NumberPlace::Below)
                            .chosen(index == chosen)
                            .hidden(hidden),
                    );
                    if response.double_clicked() {
                        opened = Some(index);
                    } else if response.clicked() {
                        picked = Some(index);
                    }
                }
            });
        });
        if let Some(index) = opened {
            self.go_to(index);
            self.run(ui.ctx(), Command::Normal);
        } else if let Some(index) = picked {
            self.go_to(index);
        }
    }
}
