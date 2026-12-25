//! The slide list (viewer.md 「창 구성」 슬라이드 목록, 「공용 패널」 패널과 답) and what it shares
//! with the sorter: a slide's preview parts from what the canvas answered, the sections folded as
//! the user left them, how a list of previews moved, and the slide menu built from the rows the
//! app gives.
//!
//! What one edit does through the list: the build that carries it has the canvas drop that one
//! slide ([`crate::DeckView::rebuilt`]); the next frame draws the previews on the screen from the
//! canvas, which draws the changed slide again and serves the others it keeps, and reads the
//! section runs the build made once ([`crate::SlidesShownOf::runs`]). A frame makes nothing from the whole
//! deck.
//!
//! Bound: the previews on the screen and a screenful past each end of them, drawn through the
//! window's canvas ([`typeslides_canvas::SlideCache`]).

use crate::FindPage;
use crate::tokens::touch;
use std::collections::BTreeSet;
use std::mem;
use std::ops::Range;

use crate::tokens::slides::LIST_HEADER_GAP;
use crate::tokens::window::SLIDE_LIST_WIDTH;
use egui::{CursorIcon, Modifiers, Rect, Response, TextureId, Ui, vec2};
use typecore_canvas::Ahead;
use typecore_canvas::CanvasError;
use typecore_canvas::Need;
use typecore_l10n::{Args, ScreenText};
use typecore_look::Look;
use typecore_look::tokens::find::{BADGE_HEIGHT, BADGE_INSET};
use typecore_look::tokens::list::SECTION_INSET;
use typecore_look::widgets::{
    ContextItem, ContextRow, ListDrag, ListPlace, ListResponse, ListSection, Renamed, SectionName,
    SectionedList, context_menu_items,
};
use typecore_panels::PanelEnv;
use typecore_panels::unshown::{unshown_mark, unshown_words};
use typecore_render::RenderError;
use typeslides_model::deck::Deck;
use typeslides_playback::has_motion;

use crate::SlidesShownOf;
use crate::keys::{
    VIEWER_SLIDES_STATE_CHANGED, VIEWER_SLIDES_STATE_FAILED, VIEWER_SLIDES_STATE_HIDDEN,
    VIEWER_SLIDES_STATE_HITS, VIEWER_SLIDES_STATE_MOTION, VIEWER_SLIDES_STATE_PENDING,
};
use crate::sections::SlideRun;
use crate::widgets::{NUMBER_COLUMN, NumberPlace, SlideTile, TileDot, thumbnail_height};
use crate::{DeckView, Panel};
use typecore_panels::shown::Shown;

/// How wide the slide list draws a slide, in screen points: the list's width (viewer.md 「창
/// 구성」 슬라이드 목록: 너비 252) less the number column and the margin right of the previews.
pub const THUMBNAIL_WIDTH: f32 = SLIDE_LIST_WIDTH - NUMBER_COLUMN - LIST_MARGIN;

/// The space the slide list keeps right of its previews.
const LIST_MARGIN: f32 = 39.0;

/// The space between two previews of the slide list.
pub const LIST_GAP: f32 = 18.0;

/// The space the slide list leaves above its first section or preview, and under each section
/// header (viewer.md 「치수」 슬라이드 목록 · 첫 미리 보기). A first section's header stands
/// [`SECTION_INSET`] below the list's top; a list with no header above its first preview leaves
/// the same two spaces, so the preview stands where it does under a header less the header's own
/// height.
#[must_use]
pub fn list_leading(first_is_named: bool) -> (f32, f32) {
    match first_is_named {
        true => (SECTION_INSET, LIST_HEADER_GAP),
        false => (SECTION_INSET + LIST_HEADER_GAP, LIST_HEADER_GAP),
    }
}

/// Whether the slide at `index` of `deck` takes part in a show: every slide but those the
/// deck hides (`p:sld` `show="0"`).
#[must_use]
pub fn shown_in_show(deck: &Deck, index: usize) -> bool {
    deck.slides
        .get(index)
        .is_some_and(|s| s.slide.show != Some(false))
}

/// What a slide's preview shows for what the canvas answered of it.
pub struct TileParts {
    pub picture: Option<TextureId>,
    /// Still being drawn, or waiting for faces on their way: hatched.
    pub pending: bool,
    /// Could not be drawn: `image_off`.
    pub failed: bool,
    /// Waits for a font group the user has to confirm: `text_font`.
    pub no_font: bool,
}

/// The parts of a preview for `ahead`; `waits` tells whether a slide waiting for groups waits
/// for one the user has to confirm, so its preview is marked with the fonts icon, while one
/// whose faces are on their way stays hatched (viewer.md 「글꼴」).
#[must_use]
pub fn tile_parts(ahead: Ahead, waits: impl Fn(&[String]) -> bool) -> TileParts {
    let (picture, pending, failed, no_font) = match ahead {
        Ahead::Drawn(t) | Ahead::Standing(t) => (Some(t), false, false, false),
        Ahead::Waiting => (None, true, false, false),
        Ahead::Failed(CanvasError::Render(RenderError::Waiting(groups))) => match waits(&groups) {
            true => (None, false, false, true),
            false => (None, true, false, false),
        },
        Ahead::Failed(_) => (None, false, true, false),
    };
    TileParts {
        picture,
        pending,
        failed,
        no_font,
    }
}

/// How a list of previews moved from one frame to the next: the rows it showed last, which
/// way it last scrolled, and whether the last frame showed other rows than the one before.
#[derive(Clone, Debug, Default)]
pub struct ListMotion {
    last: Range<usize>,
    down: bool,
    pub moved: bool,
    /// Whether the list's next frame scrolls it back to its start.
    from_top: bool,
}

impl ListMotion {
    /// Makes the list's next frame start from its top: another presentation opened over it.
    pub fn start_from_top(&mut self) {
        self.from_top = true;
    }

    /// Whether the list's frame now drawn starts from its top; asked once for each opening.
    pub fn take_top(&mut self) -> bool {
        mem::take(&mut self.from_top)
    }

    /// After a frame that showed the rows `shown` of `count`, `screenful` rows being one screen:
    /// the rows to draw next, a screenful past the end the list last scrolled toward, nearest
    /// first, then a screenful past the other end.
    pub fn ahead(&mut self, shown: &Range<usize>, screenful: usize, count: usize) -> Vec<usize> {
        self.moved = *shown != self.last;
        if shown.start != self.last.start {
            self.down = shown.start > self.last.start;
        }
        self.last = shown.clone();
        if shown.is_empty() {
            return Vec::new();
        }
        let after = shown.end..(shown.end + screenful).min(count);
        let before = shown.start.saturating_sub(screenful)..shown.start;
        match self.down {
            true => after.chain(before.rev()).collect(),
            false => before.rev().chain(after).collect(),
        }
    }
}

/// What is being dragged in the slide list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dragging {
    /// These slides, by their places in the deck.
    Slides(BTreeSet<usize>),
    /// This section, by its place among the deck's sections.
    Section(usize),
}

/// A section's name being edited in the slide list: the section, by its place among the deck's
/// sections, and the name typed so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionRename {
    pub section: usize,
    pub name: String,
}

/// What the slide list keeps between frames.
#[derive(Clone, Debug, Default)]
pub struct ListState {
    /// How its rows moved, which decides what is drawn ahead.
    pub motion: ListMotion,
    /// The slide the list was last scrolled to follow: a slide that is another one in the next
    /// frame scrolls the list to it.
    pub followed: Option<usize>,
    /// What is being dragged, from the press that started the drag until the pointer is let
    /// go.
    pub dragging: Option<Dragging>,
    /// The section whose name the list edits in place of its header, while the app has one
    /// renamed ([`crate::DeckView::rename_section`]).
    pub renaming: Option<SectionRename>,
}

/// What the sorter keeps between frames.
#[derive(Clone, Debug)]
pub struct SorterState {
    /// How its rows moved, which decides what is drawn ahead.
    pub motion: ListMotion,
    /// Its columns in its last frame, which its up and down keys step by.
    pub columns: usize,
    /// What is being dragged, from the press that started the drag until the pointer is let
    /// go.
    pub dragging: Option<Dragging>,
}

impl Default for SorterState {
    fn default() -> Self {
        SorterState {
            motion: ListMotion::default(),
            columns: 1,
            dragging: None,
        }
    }
}

/// The list sections of `runs`, each of `rows(run)` rows, `folded` naming the sections folded.
#[must_use]
pub fn list_sections(
    runs: &[SlideRun],
    folded: &[String],
    rows: impl Fn(&SlideRun) -> usize,
) -> Vec<ListSection> {
    runs.iter()
        .map(|run| match &run.name {
            Some(name) => ListSection::named(SectionName::Written(name.clone()), rows(run))
                .collapsed(folded.contains(name)),
            None => ListSection::rows(rows(run)),
        })
        .collect()
}

/// Folds or unfolds in `folded` the section of `runs` whose header `response` says was pressed.
pub fn toggle_fold(folded: &mut Vec<String>, runs: &[SlideRun], response: &ListResponse) {
    let Some(name) = response
        .toggled
        .and_then(|index| runs.get(index))
        .and_then(|run| run.name.clone())
    else {
        return;
    };
    match folded.iter().position(|n| *n == name) {
        Some(at) => {
            folded.remove(at);
        }
        None => folded.push(name),
    }
}

/// The slides a command of the slide menu acts on: `picked` when it holds any, else the slide
/// `shown`.
#[must_use]
pub fn targets_of(picked: &BTreeSet<usize>, shown: usize) -> BTreeSet<usize> {
    match picked.is_empty() {
        true => BTreeSet::from([shown]),
        false => picked.clone(),
    }
}

/// The slides a drag that started on `slide` carries: the slides the slide menu acts on
/// ([`targets_of`]) when `slide` is one of them, else `slide` alone.
pub(crate) fn dragged_slides(
    picked: &BTreeSet<usize>,
    shown: usize,
    slide: usize,
) -> BTreeSet<usize> {
    let targets = targets_of(picked, shown);
    match targets.contains(&slide) {
        true => targets,
        false => BTreeSet::from([slide]),
    }
}

/// The section a dragged section is dropped before when a list answers the place before its
/// run `run` of `runs`: the first named section from that run on, none for after the last.
pub(crate) fn section_before(runs: &[SlideRun], run: usize) -> Option<usize> {
    runs[run.min(runs.len())..]
        .iter()
        .find_map(|run| run.section)
}

/// One row of a menu the app gives a panel: the app's identifier for it and the row as the menu
/// draws it (its name, its shortcut, whether it runs). The answer hands the identifier back.
#[derive(Clone, Debug)]
pub struct MenuRow<R> {
    pub id: R,
    pub row: ContextRow,
}

impl<R> From<MenuRow<R>> for ContextItem<R> {
    fn from(r: MenuRow<R>) -> Self {
        ContextItem::row(r.id, r.row)
    }
}

/// The entries of the slide menu for the slides it acts on, as the app gives them: rows, the
/// lines between their groups and submenus.
pub type SlideMenu<'a, R> = &'a dyn Fn(&BTreeSet<usize>) -> Vec<ContextItem<R>>;

/// What an app draws over a slide's preview: called for each preview on the screen with the
/// slide's position and the part of the preview under the badges at its upper right corner.
pub type OverPreview<'a> = &'a dyn Fn(&Ui, usize, Rect);

/// What a secondary press on a slide of a list asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileMenu<R> {
    /// The slide pressed.
    pub slide: usize,
    /// The row chosen, once one is.
    pub row: Option<R>,
}

/// The slide menu of the slide `slide` of a list, opened on `response`: its rows, which `menu`
/// gives for the slides they act on, the picked slides when `slide` is one of them, else
/// `slide` alone.
pub fn tile_menu<R: Copy>(
    look: &Look,
    response: &Response,
    picked: &BTreeSet<usize>,
    shown: usize,
    slide: usize,
    menu: SlideMenu<'_, R>,
) -> Option<TileMenu<R>> {
    let targets = targets_of(picked, shown);
    let targets = match targets.contains(&slide) {
        true => targets,
        false => BTreeSet::from([slide]),
    };
    let chosen = context_menu_items(look, response, &menu(&targets));
    (response.secondary_clicked() || chosen.is_some()).then_some(TileMenu { slide, row: chosen })
}

/// Where dragged slides are dropped: before the slide at `before` in the deck's order (the
/// slide count: after the last), as slides of the section `section` (by its place among the
/// deck's sections; none for no section). At a section boundary the side of the header the
/// pointer stood on decides the section, so the place before a section's first slide and the
/// place after the section before's last slide are told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlidePlace {
    pub before: usize,
    pub section: Option<usize>,
}

/// What the slide list answers: a slide pressed, or its menu; with editing on, slides dragged
/// to another place and what was done to a section by its header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlideListAnswer<R> {
    /// The slide pressed with the modifiers held. A plain press goes to that slide.
    Pick { slide: usize, modifiers: Modifiers },
    /// A secondary press on the slide, with the row chosen once one is.
    Menu { slide: usize, row: Option<R> },
    /// The slides `slides` dragged and dropped at `to`.
    Reorder {
        slides: BTreeSet<usize>,
        to: SlidePlace,
    },
    /// A secondary press on the header of the section `section`, with the row chosen once one
    /// is.
    SectionMenu { section: usize, row: Option<R> },
    /// The section `section` dragged by its header and dropped before the section `before`
    /// (none: after the last).
    MoveSection {
        section: usize,
        before: Option<usize>,
    },
    /// The name of the section `section` edited to `name` (Return or a press outside the
    /// field); an edit given up with Escape answers nothing.
    RenameSection { section: usize, name: String },
}

/// What an app that edits gives the slide list: the rows of a section header's menu for the
/// section (by its place among the deck's sections) and the name screen readers read for the
/// field a section is renamed in. With it, slides and named sections can be dragged.
pub struct ListEditing<'a, R> {
    pub section_menu: &'a dyn Fn(usize) -> Vec<MenuRow<R>>,
    pub rename_label: ScreenText,
}

/// What the app tells the slide list besides the build and the view state.
pub struct SlideListOptions<'a, R> {
    /// The strip under the slide: the same previews side by side, 160 wide with their numbers
    /// under them (viewer.md 「터치 치수」 슬라이드 띠).
    pub across: bool,
    /// The rows of the slide menu.
    pub menu: SlideMenu<'a, R>,
    /// What the app draws over the previews.
    pub over: Option<OverPreview<'a>>,
    /// Editing: none for an app that only views (the viewer app), which drags nothing.
    pub editing: Option<ListEditing<'a, R>>,
    /// For a list slides are chosen from, beside the presentation shown: the title of the slide at
    /// an index, asked for the rows on the screen alone. It stands under the preview and is read
    /// after the number, and no slide is marked as the one shown.
    pub titles: Option<SlideTitles<'a>>,
    /// The colours the app marks a slide with, by the slide's place in the deck: asked for the
    /// previews on the screen alone. None for an app that marks none (the viewer app).
    pub dots: Option<&'a dyn Fn(usize) -> Vec<TileDot>>,
    /// Whether the slide at this place is drawn faint, for the others to stand out. None for an
    /// app that draws none so (the viewer app).
    pub faint: Option<&'a dyn Fn(usize) -> bool>,
}

/// The title of the slide at an index; none for a slide without one.
pub type SlideTitles<'a> = &'a dyn Fn(usize) -> Option<String>;

/// The slide list: the previews on the screen drawn ahead ([`Need::Shown`]), hatched until they
/// land, and a screenful past each end of them asked for next ([`Need::Ahead`]), the way it last
/// scrolled first. A section header pressed folds or unfolds it in the view state; a press on a
/// preview and its menu are answered.
pub fn slide_list<R: Copy>(
    ui: &mut Ui,
    shown: &Shown,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    options: &SlideListOptions<'_, R>,
) -> Vec<SlideListAnswer<R>> {
    let mut answers = Vec::new();
    let (Some(built), Some(Ok(_))) = (shown.built(), shown.deck_fonts()) else {
        return answers;
    };
    let deck = &built.deck;
    if deck.slides.is_empty() {
        return answers;
    }
    view.drew(Panel::SlideList, shown);
    let across = options.across;
    let (width, slide_height) = view.canvas.cache().size_ahead(deck, 0);
    let preview = match across {
        true => touch::STRIP_PREVIEW.x,
        false => THUMBNAIL_WIDTH,
    };
    let height = thumbnail_height(preview, width, slide_height);
    let size = vec2(preview, height);
    let titles = options.titles;
    let runs = shown.runs();
    let sections = list_sections(runs, &view.folded, |run| run.len);
    let scale = f64::from(preview * ui.ctx().pixels_per_point()) / width.max(1.0);
    let place = match across {
        true => NumberPlace::BelowCentred,
        false => NumberPlace::Beside,
    };
    let extent = match across {
        true => preview + touch::STRIP_GAP,
        false if titles.is_some() => SlideTile::titled_size(size, place).y + LIST_GAP,
        false => height + LIST_GAP,
    };
    let (look, l10n) = (env.look, env.l10n);
    let chosen = view.slide;
    // The list follows the slide shown: when it is another slide than the one the list was
    // last scrolled to, the list scrolls to it (a slide already in view moves nothing).
    let follow = (view.list.followed != Some(chosen)).then_some(chosen);
    view.list.followed = Some(chosen);
    let mut list = SectionedList::new(look, "slide list", &sections, extent)
        .scroll_to(follow)
        .from_top(view.list.motion.take_top());
    match across {
        true => list = list.across().inset(touch::STRIP_INSET),
        false => {
            let (top, gap) = list_leading(runs.first().is_some_and(|run| run.name.is_some()));
            list = list.top(top).header_gap(gap);
        }
    }
    let editing = options.editing.as_ref();
    let header_rows = |section: usize| -> Vec<ContextRow> {
        let Some(editing) = editing else {
            return Vec::new();
        };
        match runs.get(section).and_then(|run| run.section) {
            Some(section) => (editing.section_menu)(section)
                .into_iter()
                .map(|r| r.row)
                .collect(),
            None => Vec::new(),
        }
    };
    if editing.is_some() {
        list = list
            .header_menu(&header_rows)
            .headers_drag(true)
            .drop_offset(LIST_GAP / 2.0)
            .dragging(match &view.list.dragging {
                Some(Dragging::Slides(_)) => Some(ListDrag::Rows),
                Some(Dragging::Section(section)) => runs
                    .iter()
                    .position(|run| run.section == Some(*section))
                    .map(ListDrag::Section),
                None => None,
            });
    }
    let renamed_run = view
        .list
        .renaming
        .as_ref()
        .and_then(|r| runs.iter().position(|run| run.section == Some(r.section)));
    let mut rename = view.list.renaming.clone();
    if let (Some(editing), Some(run), Some(r)) = (editing, renamed_run, rename.as_mut()) {
        list = list.renaming(run, &mut r.name, editing.rename_label.clone());
    }
    let mut drag_started: Option<usize> = None;
    let (canvas, picked, changed, find) =
        (&mut view.canvas, &view.picked, &view.changed, &view.find);
    let unshown_words = unshown_words(l10n);
    let response = list.show(ui, |ui, row| {
        let index = row.index;
        let ahead =
            canvas
                .cache_mut()
                .picture_ahead(ui.ctx(), deck, index, scale, Need::Shown, false);
        let TileParts {
            picture,
            pending,
            failed,
            no_font,
        } = tile_parts(ahead, |groups| env.waits.waits_for_user(groups));
        let unshown = picture.map_or_else(Vec::new, |t| canvas.cache().unshown_by(t).to_vec());
        let hidden = !shown_in_show(deck, index);
        let motion = has_motion(deck, &deck.slides[index]);
        let hits = find.hits_on(&FindPage::Slide(index));
        let just_changed = changed.holds(&deck.slides[index].key);
        let mut states = Vec::new();
        if hidden {
            states.push(l10n.text(VIEWER_SLIDES_STATE_HIDDEN));
        }
        if motion {
            states.push(l10n.text(VIEWER_SLIDES_STATE_MOTION));
        }
        if pending {
            states.push(l10n.text(VIEWER_SLIDES_STATE_PENDING));
        }
        if failed {
            states.push(l10n.text(VIEWER_SLIDES_STATE_FAILED));
        }
        if hits > 0 {
            states.push(l10n.text_with(
                VIEWER_SLIDES_STATE_HITS,
                &Args::new().number("count", hits as f64),
            ));
        }
        if just_changed {
            states.push(l10n.text(VIEWER_SLIDES_STATE_CHANGED));
        }
        let tile = SlideTile::new(picture, size, l10n.number(index as f64 + 1.0, Some(0)))
            .look(look)
            .number_place(place)
            .pending(pending)
            .failed(failed.then_some(look))
            .no_font(no_font.then_some(look))
            .title(titles.and_then(|title| title(index)))
            .chosen((index == chosen && titles.is_none()) || picked.contains(&index))
            .hidden(hidden)
            .motion(motion.then_some(look))
            .hits((hits > 0).then(|| l10n.number(hits as f64, Some(0))))
            .changed(just_changed.then(|| l10n.text(VIEWER_SLIDES_STATE_CHANGED)))
            .dots(options.dots.map_or_else(Vec::new, |dots| dots(index)))
            .faint(options.faint.is_some_and(|faint| faint(index)))
            .states(states)
            .unshown(
                unshown,
                unshown_mark(look, ui.ctx(), unshown_words.as_str()),
            )
            .draggable(editing.is_some());
        let response = ui.add(tile);
        if let Some(over) = options.over {
            let picture = SlideTile::picture_in(response.rect, size, place);
            over(ui, index, under_badges(picture, hits > 0 || just_changed));
        }
        if response.drag_started() {
            drag_started = Some(index);
        }
        if response.clicked() {
            answers.push(SlideListAnswer::Pick {
                slide: index,
                modifiers: ui.input(|i| i.modifiers),
            });
        }
        if let Some(asked) = tile_menu(look, &response, picked, chosen, index, options.menu) {
            answers.push(SlideListAnswer::Menu {
                slide: asked.slide,
                row: asked.row,
            });
        }
    });
    let ctx = ui.ctx().clone();
    for index in view
        .list
        .motion
        .ahead(&response.shown, response.screenful, deck.slides.len())
    {
        let _ = view
            .canvas
            .cache_mut()
            .picture_ahead(&ctx, deck, index, scale, Need::Ahead, false);
    }
    toggle_fold(&mut view.folded, runs, &response);
    if editing.is_some() {
        let edits = Edits {
            runs,
            chosen,
            drag_started,
            rename,
            response: &response,
            escaped: ui.input(|i| i.key_pressed(egui::Key::Escape)),
        };
        edited(view, options, edits, &mut answers);
        if view.list.dragging.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
    }
    answers
}

/// The part of the preview `picture` under the badges at its upper right corner; all of it when
/// it has no badge.
fn under_badges(picture: Rect, badges: bool) -> Rect {
    match badges {
        true => picture.with_min_y(picture.top() + BADGE_INSET + BADGE_HEIGHT),
        false => picture,
    }
}

/// What the slide list's frame left for its editing parts to answer.
struct Edits<'r> {
    runs: &'r [SlideRun],
    chosen: usize,
    drag_started: Option<usize>,
    rename: Option<SectionRename>,
    response: &'r ListResponse,
    /// Escape was pressed this frame.
    escaped: bool,
}

/// What the editing parts of the slide list answered this frame, and the drag and the name
/// field they keep in `view` for the next: a drag of slides or of a section started, dropped or
/// let go outside the list, a section header's menu, and the name field ended.
fn edited<R: Copy>(
    view: &mut DeckView,
    options: &SlideListOptions<'_, R>,
    edits: Edits<'_>,
    answers: &mut Vec<SlideListAnswer<R>>,
) {
    let Edits {
        runs,
        chosen,
        drag_started,
        rename,
        response,
        escaped,
    } = edits;
    if let Some(slide) = drag_started {
        view.list.dragging = Some(Dragging::Slides(dragged_slides(
            &view.picked,
            chosen,
            slide,
        )));
    }
    if let Some(section) = response
        .header_drag
        .and_then(|run| runs.get(run))
        .and_then(|run| run.section)
    {
        view.list.dragging = Some(Dragging::Section(section));
    }
    // Escape gives the drag up: nothing moves.
    if escaped {
        view.list.dragging = None;
    }
    if response.released
        && let Some(dragging) = view.list.dragging.take()
    {
        match (dragging, response.drop) {
            (Dragging::Slides(slides), Some(ListPlace::Row { section, row })) => {
                if let Some(run) = runs.get(section) {
                    answers.push(SlideListAnswer::Reorder {
                        slides,
                        to: SlidePlace {
                            before: run.start + row.min(run.len),
                            section: run.section,
                        },
                    });
                }
            }
            (Dragging::Section(section), Some(ListPlace::Section(run))) => {
                answers.push(SlideListAnswer::MoveSection {
                    section,
                    before: section_before(runs, run),
                });
            }
            _ => {}
        }
    }
    if let Some(menu) = response.header_menu
        && let Some(section) = runs.get(menu.section).and_then(|run| run.section)
        && let Some(editing) = &options.editing
    {
        let row = menu
            .row
            .and_then(|i| (editing.section_menu)(section).get(i).map(|r| r.id));
        answers.push(SlideListAnswer::SectionMenu { section, row });
    }
    match (response.renamed, rename) {
        (Some(Renamed::Done), Some(r)) => {
            view.list.renaming = None;
            let old = runs
                .iter()
                .find(|run| run.section == Some(r.section))
                .and_then(|run| run.name.clone());
            if let Some(old) = old
                && old != r.name
            {
                if view.folded.contains(&old) {
                    view.folded.push(r.name.clone());
                }
                answers.push(SlideListAnswer::RenameSection {
                    section: r.section,
                    name: r.name,
                });
            }
        }
        (Some(Renamed::Cancelled), _) => view.list.renaming = None,
        (None, Some(r)) => view.list.renaming = Some(r),
        (_, None) => {}
    }
}
