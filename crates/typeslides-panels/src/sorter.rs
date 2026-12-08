//! The slide sorter (viewer.md 「여러 슬라이드」): every slide as a picture in a grid, the slide
//! shown and the slides picked marked. A press picks a slide, a double press opens it (on a touch
//! screen a press does), its secondary press opens the slide menu the app gives, and the arrow
//! keys step across the grid while Return opens the slide shown; each is answered for the app to
//! apply. Only the rows on screen are shown, their pictures drawn ahead by the canvas's threads
//! with a screenful of rows past each end.
//!
//! The grid stands as viewer.md 「치수」 여러 슬라이드 gives it: previews 200 wide at any window
//! width, the first row 40 from the workspace's top and 159 from one row's top to the next for
//! a 16:9 slide (the space under a row's previews kept for a slide of another shape), as many in
//! a row as leave at least 19 between them and at the ends, the width left over shared alike by
//! the margins and the gaps so the grid stands centred and a short last row keeps the columns.
//!
//! What one edit does through the sorter: the build that carries it has the canvas drop that one
//! slide ([`crate::DeckView::rebuilt`]); the next frame draws the pictures on the screen from the
//! canvas, which draws the changed slide again and serves the others it keeps, and reads the
//! section runs the build made once. A frame makes nothing from the whole deck.

use std::ops::Range;

use egui::{Key, Modifiers, Ui, vec2};
use typecore_canvas::Need;
use typecore_l10n::Args;
use typecore_look::tokens::list::{SECTION_HEIGHT, SECTION_INSET};
use typecore_look::widgets::SectionedList;
use typecore_panels::PanelEnv;
use typecore_panels::shown::Shown;
use typecore_panels::unshown::{unshown_mark, unshown_words};

use crate::keys::{VIEWER_SLIDE_HIDDEN, VIEWER_SLIDES_STATE_PENDING};
use crate::list::toggle_fold;
use crate::list::{SlideMenu, TileParts, list_sections, shown_in_show, tile_menu, tile_parts};
use crate::tokens::slides::{SORTER_ROW_GAP, SORTER_TOP, SORTER_WIDTH, sorter_row};
use crate::widgets::{NumberPlace, SlideTile, thumbnail_height};
use crate::{DeckView, Panel, SlidesShownOf};

/// What the sorter answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SorterAnswer<R> {
    /// The slide pressed with the modifiers held. A plain press goes to that slide.
    Pick { slide: usize, modifiers: Modifiers },
    /// The slide opened: a double press, or a press on a touch screen. The app shows it in the
    /// normal view.
    Open(usize),
    /// A secondary press on the slide, with the row chosen once one is.
    Menu { slide: usize, row: Option<R> },
}

/// What a key of the sorter asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SorterKey {
    /// Go to this slide: the arrow keys step across the grid. The app keeps it within the deck.
    Go(usize),
    /// Return: open the slide shown in the normal view.
    Open,
}

/// The key of this frame the sorter reads, while no field holds the keyboard: → and ← step one
/// slide, ↓ and ↑ a row of the grid as it last stood, Return opens the slide shown.
#[must_use]
pub fn sorter_key(ui: &Ui, view: &DeckView) -> Option<SorterKey> {
    if ui.ctx().memory(|m| m.focused().is_some()) {
        return None;
    }
    let columns = view.sorter.columns.max(1);
    let slide = view.slide;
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
        Some(SorterKey::Go(slide + 1))
    } else if left {
        Some(SorterKey::Go(slide.saturating_sub(1)))
    } else if down {
        Some(SorterKey::Go(slide + columns))
    } else if up && slide >= columns {
        Some(SorterKey::Go(slide - columns))
    } else if open {
        Some(SorterKey::Open)
    } else {
        None
    }
}

/// The sorter's grid on the workspace: the pictures on the screen drawn ahead
/// ([`Need::Shown`]), hatched until they land, and a screenful of rows past each end asked for
/// next ([`Need::Ahead`]). A section header pressed folds or unfolds it in the view state; a
/// press on a picture, a double press and the slide menu are answered. A deck with no slide draws
/// nothing: the app says so in its own words.
pub fn slide_sorter<R: Copy>(
    ui: &mut Ui,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    menu: SlideMenu<'_, R>,
) -> Vec<SorterAnswer<R>> {
    let mut answers = Vec::new();
    let (Some(built), Some(Ok(_))) = (shown.built(), shown.deck_fonts()) else {
        return answers;
    };
    let deck = &built.deck;
    if deck.slides.is_empty() {
        return answers;
    }
    view.drew(Panel::Sorter, shown);
    let (width, slide_height) = view.canvas.cache().size_ahead(deck, 0);
    let height = thumbnail_height(SORTER_WIDTH, width, slide_height);
    let size = vec2(SORTER_WIDTH, height);
    let (columns, space) = sorter_row(ui.available_width());
    view.sorter.columns = columns;
    // Each section starts a row of its own; its rows keep the grid's columns.
    let runs = shown.runs();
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
    let sections = list_sections(runs, &view.folded, |run| run.len.div_ceil(columns));
    let (look, l10n) = (env.look, env.l10n);
    let unshown_words = unshown_words(l10n);
    // A touch screen opens the slide pressed: choosing a slide to open with Return is a
    // keyboard's step (viewer.md 「너비 등급과 터치 배치」 여러 슬라이드).
    let opens_on_press = env.form.touch();
    // A first section's header stands 6 below the workspace's top and its pictures keep their
    // 40 (viewer.md 「치수」 여러 슬라이드 · 섹션 머리글, 미리 보기).
    let top = match runs.first().is_some_and(|run| run.name.is_some()) {
        true => SECTION_INSET,
        false => SORTER_TOP,
    };
    let list = SectionedList::new(look, "sorter", &sections, height + SORTER_ROW_GAP)
        .top(top)
        .header_gap(SORTER_TOP - SECTION_INSET - SECTION_HEIGHT)
        .from_top(view.sorter.motion.take_top());
    let chosen = view.slide;
    let (canvas, picked) = (&mut view.canvas, &view.picked);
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
                } = tile_parts(ahead, |groups| env.waits.waits_for_user(groups));
                let unshown =
                    picture.map_or_else(Vec::new, |t| canvas.cache().unshown_by(t).to_vec());
                let hidden = !shown_in_show(deck, index);
                let number = index as f64 + 1.0;
                let label = match hidden {
                    true => {
                        l10n.text_with(VIEWER_SLIDE_HIDDEN, &Args::new().number("number", number))
                    }
                    false => l10n.number(number, Some(0)),
                };
                let response = ui.add(
                    SlideTile::new(picture, size, label)
                        .number_place(NumberPlace::Below)
                        .pending(pending)
                        .failed(failed.then_some(look))
                        .no_font(no_font.then_some(look))
                        .chosen(index == chosen || picked.contains(&index))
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
                    answers.push(SorterAnswer::Open(index));
                } else if response.clicked() {
                    answers.push(SorterAnswer::Pick {
                        slide: index,
                        modifiers: ui.input(|i| i.modifiers),
                    });
                }
                if let Some(asked) = tile_menu(look, &response, picked, chosen, index, menu) {
                    answers.push(SorterAnswer::Menu {
                        slide: asked.slide,
                        row: asked.row,
                    });
                }
            }
        });
    });
    // The rows a screenful past each end are drawn next, slide by slide.
    let ctx = ui.ctx().clone();
    for row in view
        .sorter
        .motion
        .ahead(&response.shown, response.screenful, row_slides.len())
    {
        for index in row_slides[row].clone() {
            let _ =
                view.canvas
                    .cache_mut()
                    .picture_ahead(&ctx, deck, index, scale, Need::Ahead, false);
        }
    }
    toggle_fold(&mut view.folded, runs, &response);
    answers
}
