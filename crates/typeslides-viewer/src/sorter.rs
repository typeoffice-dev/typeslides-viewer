//! The slide sorter: every slide as a picture in a grid, the slide shown marked. A press
//! picks a slide, a double press or Enter opens it in the normal view (the command
//! 「기본」), and the arrow keys step across the grid. Only the rows on screen are shown, their
//! pictures drawn ahead by the canvas's threads with a screenful of rows past each end.
//! The grid stands as viewer.md 「치수」 여러 슬라이드 gives it: previews 200 wide at any window
//! width, the first row 40 from the workspace's top and 159 from one row's top to the next for
//! a 16:9 slide (the space under a row's previews kept for a slide of another shape), as many in
//! a row as leave at least 19 between them and at the ends, the width left over shared alike by
//! the margins and the gaps so the grid stands centred and a short last row keeps the columns.

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

use egui::{Key, Ui, vec2};
use typecore_canvas::Need;
use typecore_l10n::Args;
use typecore_look::Icon;
use typecore_look::tokens::list::{SECTION_HEIGHT, SECTION_INSET};
use typecore_look::widgets::{Notice, SectionedList, Surface, WindowLayout};
use typecore_panels::FontWaits;
use typecore_panels::shown::Shown;
use typecore_panels::unshown::{unshown_mark, unshown_words};
use typeslides_panels::SlidesShownOf;
use typeslides_panels::keys::VIEWER_SLIDES_STATE_PENDING;
use typeslides_panels::tokens::slides::{SORTER_ROW_GAP, SORTER_TOP, SORTER_WIDTH, sorter_row};
use typeslides_panels::{Panel, TileParts, list_sections, tile_menu, tile_parts, toggle_fold};

use crate::commands::ViewerCommand;
use crate::commands::{Command, Notation};
use crate::components::NumberPlace;
use crate::components::SlideTile;
use crate::components::thumbnail_height;
use crate::hiding::slide_menu_rows;
use crate::keys::{
    VIEWER_SLIDE_HIDDEN, VIEWER_SLIDES_EMPTY_TITLE, VIEWER_SLIDES_EMPTY_TITLE__HINT,
};
use crate::{Viewer, shown_in_show};
use typecore_app::dispatch::DispatchCore;
use typecore_app::hosts::HostsCore;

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

    /// The grid alone, in a frameless viewer: every slide as a picture on the workspace surface,
    /// with no toolbar, status bar or message bar around it.
    pub(crate) fn frameless_sorter(&mut self, ui: &mut Ui) {
        self.sorter_keys(ui);
        WindowLayout::new(ui, "sorter").body(Surface::Workspace, |ui| self.grid(ui));
    }

    fn sorter_keys(&mut self, ui: &Ui) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let columns = self.slides.deck_view.sorter.columns.max(1);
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
            self.go_to(self.slides.deck_view.slide + 1);
        } else if left {
            self.go_to(self.slides.deck_view.slide.saturating_sub(1));
        } else if down {
            self.go_to(self.slides.deck_view.slide + columns);
        } else if up && self.slides.deck_view.slide >= columns {
            self.go_to(self.slides.deck_view.slide - columns);
        } else if open {
            self.run(ui.ctx(), Command::Product(ViewerCommand::Normal));
        }
    }

    fn grid(&mut self, ui: &mut Ui) {
        let (Some(session), Some(Ok(_))) = (
            &self.app.shown(),
            self.app.shown().and_then(Shown::deck_fonts),
        ) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        let deck = &built.deck;
        self.slides.deck_view.drew(Panel::Sorter, session);
        if deck.slides.is_empty() {
            let empty = Notice::new(self.app.l10n().text(VIEWER_SLIDES_EMPTY_TITLE))
                .icon(self.app.look(), Icon::SlideText)
                .hint(self.app.l10n().text(VIEWER_SLIDES_EMPTY_TITLE__HINT));
            ui.add(empty);
            return;
        }
        let (width, slide_height) = self.slides.deck_view.canvas.cache().size_ahead(deck, 0);
        let height = thumbnail_height(SORTER_WIDTH, width, slide_height);
        let size = vec2(SORTER_WIDTH, height);
        let (columns, space) = sorter_row(ui.available_width());
        self.slides.deck_view.sorter.columns = columns;
        // Each section starts a row of its own; its rows keep the grid's columns.
        let runs = Arc::clone(session.runs());
        // The slides of each list row, counted across the sections as the list counts its rows.
        let row_slides: Vec<Range<usize>> = runs
            .iter()
            .flat_map(|run| {
                (0..run.len.div_ceil(columns)).map(move |r| {
                    let first = run.start + r * columns;
                    first..(first + columns).min(run.start + run.len)
                })
            })
            .collect();
        let scale = f64::from(SORTER_WIDTH * ui.ctx().pixels_per_point()) / width.max(1.0);
        let sections = list_sections(&runs, &self.slides.deck_view.folded, |run| {
            run.len.div_ceil(columns)
        });
        let copy = self.enabled(Command::Product(ViewerCommand::CopySlideLocation));
        let downloads = self.app.font_downloads();
        let waits = |groups: &[String]| downloads.waits_for_user(groups);
        let unshown_words = unshown_words(self.app.l10n());
        let form = self.form();
        let (canvas, l10n, chosen) = (
            &mut self.slides.deck_view.canvas,
            &self.app.l10n(),
            self.slides.deck_view.slide,
        );
        let (look, chosen_set) = (&self.app.look(), &self.slides.deck_view.picked);
        let notation = Notation::of(ui.ctx());
        let menu_l10n = &self.app.l10n();
        let menu_rows =
            |targets: &BTreeSet<usize>| slide_menu_rows(menu_l10n, notation, deck, targets, copy);
        let (mut picked, mut opened, mut menu) = (None, None, None);
        // A touch screen opens the slide pressed: choosing a slide to open with Return is a
        // keyboard's step (viewer.md 「너비 등급과 터치 배치」 여러 슬라이드).
        let opens_on_press = form.touch();
        // A first section's header stands 6 below the workspace's top and its previews keep
        // their 40 (viewer.md 「치수」 여러 슬라이드 · 섹션 머리글, 미리 보기).
        let top = match runs.first().is_some_and(|run| run.name.is_some()) {
            true => SECTION_INSET,
            false => SORTER_TOP,
        };
        let list = SectionedList::new(look, "sorter", &sections, height + SORTER_ROW_GAP)
            .top(top)
            .header_gap(SORTER_TOP - SECTION_INSET - SECTION_HEIGHT)
            .from_top(self.slides.deck_view.sorter.motion.take_top());
        let response = list.show(ui, |ui, row| {
            let Some(slides) = row_slides.get(row.index).cloned() else {
                return;
            };
            ui.horizontal(|ui| {
                ui.add_space(space);
                ui.spacing_mut().item_spacing = vec2(space, 0.0);
                for index in slides {
                    let ahead = canvas.cache_mut().picture_ahead(
                        ui.ctx(),
                        deck,
                        index,
                        scale,
                        Need::Shown,
                        false,
                    );
                    let TileParts {
                        picture,
                        pending,
                        failed,
                        no_font,
                    } = tile_parts(ahead, waits);
                    let unshown =
                        picture.map_or_else(Vec::new, |t| canvas.cache().unshown_by(t).to_vec());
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
                            .pending(pending)
                            .failed(failed.then_some(look))
                            .no_font(no_font.then_some(look))
                            .chosen(index == chosen || chosen_set.contains(&index))
                            .hidden(hidden)
                            .unshown(
                                unshown,
                                unshown_mark(look, ui.ctx(), unshown_words.as_str()),
                            )
                            .states(
                                pending
                                    .then(|| l10n.text(VIEWER_SLIDES_STATE_PENDING))
                                    .into_iter()
                                    .collect(),
                            ),
                    );
                    if response.double_clicked() || (opens_on_press && response.clicked()) {
                        opened = Some(index);
                    } else if response.clicked() {
                        picked = Some((index, ui.input(|i| i.modifiers)));
                    }
                    if let Some(asked) =
                        tile_menu(look, &response, chosen_set, chosen, index, &menu_rows)
                    {
                        menu = Some(asked);
                    }
                }
            });
        });
        // The rows a screenful past each end are drawn next, slide by slide.
        let ctx = ui.ctx().clone();
        for row in self.slides.deck_view.sorter.motion.ahead(
            &response.shown,
            response.screenful,
            row_slides.len(),
        ) {
            for index in row_slides[row].clone() {
                let _ = self.slides.deck_view.canvas.cache_mut().picture_ahead(
                    &ctx,
                    deck,
                    index,
                    scale,
                    Need::Ahead,
                    false,
                );
            }
        }
        toggle_fold(&mut self.slides.deck_view.folded, &runs, &response);
        if let Some(index) = opened {
            self.slides.deck_view.picked.clear();
            self.go_to(index);
            self.run(ui.ctx(), Command::Product(ViewerCommand::Normal));
        } else if let Some((index, modifiers)) = picked {
            self.pick_slide(index, modifiers);
        }
        if let Some(menu) = menu {
            self.tile_menu_pressed(&ctx, menu.slide, menu.row);
        }
    }
}
