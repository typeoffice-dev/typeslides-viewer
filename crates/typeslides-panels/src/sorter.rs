//! The slide sorter (viewer.md 「여러 슬라이드」): every slide as a picture in a grid, the slide
//! shown and the slides picked marked. A press picks a slide, a double press opens it (on a touch
//! screen a press does), its secondary press opens the slide menu the app gives, and the arrow
//! keys step across the grid while Return opens the slide shown; each is answered for the app to
//! apply. With editing on, slides dragged between two pictures and a section dragged by its
//! header are answered where they are dropped. Only the rows on screen are shown, their pictures drawn ahead by the canvas's threads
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

use std::collections::BTreeSet;
use std::ops::Range;

use egui::{CursorIcon, InputState, Key, Modifiers, Pos2, Rect, Ui, pos2, vec2};
use typecore_canvas::Need;
use typecore_l10n::Args;
use typecore_look::tokens::list::{
    DRAG_SCROLL_EDGE, DRAG_SCROLL_STEP, DROP_LINE, SECTION_HEIGHT, SECTION_INSET,
};
use typecore_look::widgets::{ListDrag, ListPlace, ListResponse, SectionedList};
use typecore_panels::PanelEnv;
use typecore_panels::shown::Shown;
use typecore_panels::unshown::{unshown_mark, unshown_words};
use typeslides_playback::{advances_after, has_motion};

use crate::keys::{
    VIEWER_SLIDE_HIDDEN, VIEWER_SLIDES_STATE_ADVANCES, VIEWER_SLIDES_STATE_MOTION,
    VIEWER_SLIDES_STATE_PENDING,
};
use crate::list::{
    Dragging, SlideMenu, SlidePlace, TileParts, dragged_slides, list_sections, section_before,
    shown_in_show, tile_menu, tile_parts, toggle_fold,
};
use crate::sections::SlideRun;
use crate::show::clock;
use crate::tokens::slides::{SORTER_ROW_GAP, SORTER_TOP, SORTER_WIDTH, sorter_row};
use crate::widgets::{DropMark, NumberPlace, SlideTile, thumbnail_height};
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
    /// The slides `slides` dragged and dropped at `to`.
    Reorder {
        slides: BTreeSet<usize>,
        to: SlidePlace,
    },
    /// The section `section` dragged by its header and dropped before the section `before`
    /// (none: after the last).
    MoveSection {
        section: usize,
        before: Option<usize>,
    },
}

/// What the app gives the sorter: the slide menu, and whether slides and sections can be
/// dragged (none for an app that only views).
pub struct SorterOptions<'a, R> {
    pub menu: SlideMenu<'a, R>,
    pub editing: bool,
}

/// What a key of the sorter asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SorterKey {
    /// Go to this slide: the arrow keys step across the grid. The app keeps it within the deck.
    Go(usize),
    /// Return: open the slide shown in the normal view.
    Open,
}

/// The key of this frame the sorter reads ([`sorter_step`]), while no field holds the keyboard.
#[must_use]
pub fn sorter_key(ui: &Ui, view: &DeckView) -> Option<SorterKey> {
    let field = ui.ctx().memory(|m| m.focused().is_some());
    (!field).then(|| ui.input(|i| sorter_step(i, view)))?
}

/// What the keys of `input` ask of the sorter: → and ← step one slide, ↓ and ↑ a row of the grid
/// as it last stood, Return opens the slide shown.
#[must_use]
pub fn sorter_step(input: &InputState, view: &DeckView) -> Option<SorterKey> {
    let columns = view.sorter.columns.max(1);
    let slide = view.slide;
    if input.key_pressed(Key::ArrowRight) {
        Some(SorterKey::Go(slide + 1))
    } else if input.key_pressed(Key::ArrowLeft) {
        Some(SorterKey::Go(slide.saturating_sub(1)))
    } else if input.key_pressed(Key::ArrowDown) {
        Some(SorterKey::Go(slide + columns))
    } else if input.key_pressed(Key::ArrowUp) && slide >= columns {
        Some(SorterKey::Go(slide - columns))
    } else if input.key_pressed(Key::Enter) {
        Some(SorterKey::Open)
    } else {
        None
    }
}

/// The sorter's grid on the workspace: the pictures on the screen drawn ahead
/// ([`Need::Shown`]), hatched until they land, and a screenful of rows past each end asked for
/// next ([`Need::Ahead`]). A section header pressed folds or unfolds it in the view state; a
/// press on a picture, a double press and the slide menu are answered, and with editing on a
/// drop of the slides or the section dragged. A deck with no slide draws nothing: the app says so
/// in its own words.
///
/// Slides dragged drop between two pictures of the row under the pointer, the place marked by a
/// line as tall as a picture in the middle of the space between them, or after a row's last
/// picture; the grid scrolls while the pointer is near its top or bottom edge. A section dragged
/// by its header drops before the section under the pointer, marked at that header's top.
/// Escape gives a drag up, and a drop outside the grid moves nothing.
pub fn slide_sorter<R: Copy>(
    ui: &mut Ui,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    options: &SorterOptions<'_, R>,
) -> Vec<SorterAnswer<R>> {
    let menu = options.menu;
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
    let mut list = SectionedList::new(look, "sorter", &sections, height + SORTER_ROW_GAP)
        .top(top)
        .header_gap(SORTER_TOP - SECTION_INSET - SECTION_HEIGHT)
        .from_top(view.sorter.motion.take_top());
    if options.editing {
        list = list
            .headers_drag(true)
            .dragging(match &view.sorter.dragging {
                Some(Dragging::Section(section)) => runs
                    .iter()
                    .position(|run| run.section == Some(*section))
                    .map(ListDrag::Section),
                Some(Dragging::Slides(_)) | None => None,
            });
    }
    let chosen = view.slide;
    let dragging_slides = matches!(view.sorter.dragging, Some(Dragging::Slides(_)));
    let mut drag_started: Option<usize> = None;
    let mut drawn: Vec<DrawnTile> = Vec::new();
    let mut grid_clip: Option<Rect> = None;
    let (canvas, picked) = (&mut view.canvas, &view.picked);
    let response = list.show(ui, |ui, row| {
        let Some(slides) = row_slides.get(row.index).cloned() else {
            return;
        };
        if dragging_slides && grid_clip.is_none() {
            let clip = ui.clip_rect();
            grid_clip = Some(clip);
            scroll_near_edge(ui, clip);
        }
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
                let slide = &deck.slides[index];
                let motion = has_motion(deck, slide);
                let advances = advances_after(&slide.slide).map(|ms| clock(f64::from(ms) / 1000.0));
                let mut states = Vec::new();
                if motion {
                    states.push(l10n.text(VIEWER_SLIDES_STATE_MOTION));
                }
                if let Some(after) = &advances {
                    let args = Args::new().text("time", after.as_str());
                    states.push(l10n.text_with(VIEWER_SLIDES_STATE_ADVANCES, &args));
                }
                if pending {
                    states.push(l10n.text(VIEWER_SLIDES_STATE_PENDING));
                }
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
                        .motion(motion.then_some(look))
                        .advances(advances)
                        .states(states)
                        .draggable(options.editing),
                );
                if response.drag_started() {
                    drag_started = Some(index);
                }
                drawn.push(DrawnTile {
                    row: row.index,
                    slide: index,
                    rect: response.rect,
                });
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
    if options.editing {
        let drop = match (
            &view.sorter.dragging,
            grid_clip,
            ui.input(|i| i.pointer.latest_pos()),
        ) {
            (Some(Dragging::Slides(_)), Some(clip), Some(pointer)) if clip.contains(pointer) => {
                slide_drop(&drawn, runs, pointer, size.y, space)
            }
            _ => None,
        };
        if let (Some(drop), Some(clip)) = (&drop, grid_clip) {
            DropMark {
                rect: drop.mark,
                clip,
            }
            .paint(ui);
        }
        let dragged = Dragged {
            drag_started,
            drop: drop.map(|d| d.place),
            escaped: ui.input(|i| i.key_pressed(Key::Escape)),
        };
        dragged.answer(view, runs, &response, &mut answers);
        if view.sorter.dragging.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
    }
    answers
}

/// A picture the grid drew this frame: its list row, its slide and its box on the screen
/// (the picture and its number below).
struct DrawnTile {
    row: usize,
    slide: usize,
    rect: Rect,
}

/// Where slides dragged over the grid would drop, and the line that marks it.
struct SlideDrop {
    place: SlidePlace,
    mark: Rect,
}

/// The drop of slides dragged to `pointer` among the pictures `drawn`, each `height` tall with
/// `space` between two of a row: the row whose band (a picture and half the row gap above and
/// below it) holds the pointer, before the first of its pictures whose middle stands right of
/// the pointer, or after its last one. None when the pointer stands in no row's band: over a
/// section header or past the last row.
fn slide_drop(
    drawn: &[DrawnTile],
    runs: &[SlideRun],
    pointer: Pos2,
    height: f32,
    space: f32,
) -> Option<SlideDrop> {
    let half_gap = SORTER_ROW_GAP / 2.0;
    let row = drawn
        .iter()
        .find(|t| {
            t.rect.top() - half_gap <= pointer.y && pointer.y < t.rect.top() + height + half_gap
        })?
        .row;
    let tiles: Vec<&DrawnTile> = drawn.iter().filter(|t| t.row == row).collect();
    let last = tiles.last()?;
    let (before, x) = match tiles.iter().find(|t| t.rect.center().x > pointer.x) {
        Some(t) => (t.slide, t.rect.left() - space / 2.0),
        None => (last.slide + 1, last.rect.right() + space / 2.0),
    };
    let top = last.rect.top();
    let run = runs
        .iter()
        .find(|run| run.start <= last.slide && last.slide < run.start + run.len)?;
    Some(SlideDrop {
        place: SlidePlace {
            before,
            section: run.section,
        },
        mark: Rect::from_min_max(
            pos2(x - DROP_LINE / 2.0, top),
            pos2(x + DROP_LINE / 2.0, top + height),
        ),
    })
}

/// Scrolls the grid while the pointer is within [`DRAG_SCROLL_EDGE`] of the top or the bottom of
/// `view` (the grid's visible part, on the screen), toward that edge.
fn scroll_near_edge(ui: &mut Ui, view: Rect) {
    let Some(at) = ui.input(|i| i.pointer.latest_pos()).map(|p| p.y) else {
        return;
    };
    let step = if at < view.top() + DRAG_SCROLL_EDGE && at >= view.top() - DRAG_SCROLL_EDGE {
        DRAG_SCROLL_STEP
    } else if at > view.bottom() - DRAG_SCROLL_EDGE && at <= view.bottom() + DRAG_SCROLL_EDGE {
        -DRAG_SCROLL_STEP
    } else {
        return;
    };
    ui.scroll_with_delta(vec2(0.0, step));
    ui.ctx().request_repaint();
}

/// What the grid's drags did this frame: a drag of slides started on a picture, the place the
/// slides dragged stand over, and Escape pressed.
struct Dragged {
    drag_started: Option<usize>,
    drop: Option<SlidePlace>,
    escaped: bool,
}

impl Dragged {
    /// Starts, gives up or ends the drag `view` keeps, answering a drop of slides or of a
    /// section.
    fn answer<R>(
        self,
        view: &mut DeckView,
        runs: &[SlideRun],
        response: &ListResponse,
        answers: &mut Vec<SorterAnswer<R>>,
    ) {
        if let Some(slide) = self.drag_started {
            view.sorter.dragging = Some(Dragging::Slides(dragged_slides(
                &view.picked,
                view.slide,
                slide,
            )));
        }
        if let Some(section) = response
            .header_drag
            .and_then(|run| runs.get(run))
            .and_then(|run| run.section)
        {
            view.sorter.dragging = Some(Dragging::Section(section));
        }
        if self.escaped {
            view.sorter.dragging = None;
        }
        if !response.released {
            return;
        }
        match (view.sorter.dragging.take(), self.drop, response.drop) {
            (Some(Dragging::Slides(slides)), Some(to), _) => {
                answers.push(SorterAnswer::Reorder { slides, to });
            }
            (Some(Dragging::Section(section)), _, Some(ListPlace::Section(run))) => {
                answers.push(SorterAnswer::MoveSection {
                    section,
                    before: section_before(runs, run),
                });
            }
            _ => {}
        }
    }
}
