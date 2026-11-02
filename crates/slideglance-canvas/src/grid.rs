//! The slides of a deck as a grid of previews, scrolled in the space a screen gives it: the
//! slide sorter of an app that draws its own interface. Each preview is the slide's picture from
//! the same [`SlideCache`] that draws the slide itself, so a preview is the slide rastered at the
//! preview's size and nothing else draws it. Only the rows on screen are asked for, drawn with a
//! screenful of rows past each end (`crate::motion::RowMotion`) when nothing on the screen waits.
//!
//! The grid stands as the viewer's 「여러 슬라이드」 does (viewer.md 「치수」): previews 200
//! wide at the medium size, the first row 40 from the top, as many in a row as leave at least 19
//! between them and at the ends, the width left over shared alike by the margins and the gaps so
//! the grid stands centred and a short last row keeps the columns. The widget draws no text of
//! its own: numbers are off unless asked for, and the names assistive technology reads come from
//! the app ([`Grid::labels`]).

use std::ops::Range;

use egui::scroll_area::{DragScroll, ScrollSource};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Event, FontId, Key, Pos2, Rect, Role, Sense,
    Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use slideglance_model::deck::Deck;
use slideglance_render::RenderOptions;

use crate::ahead::Need;
use crate::canvas::CanvasState;
use crate::drawn::Ahead;
use crate::motion::RowMotion;

/// Where the first row stands, below the top of the grid (viewer.md 「치수」 여러 슬라이드 ·
/// 미리 보기: 40).
pub const GRID_TOP: f32 = 40.0;
/// The least space a row leaves between two previews and at its ends, and between one row's
/// previews and the next row's when no numbers are drawn (viewer.md: 19).
pub const GRID_GAP: f32 = 19.0;
/// What a row holds below its previews when numbers are drawn: the viewer's distance from the
/// top of one row's previews to the next's (159) less a 16:9 preview 200 wide (112.5).
pub const GRID_NUMBER_BAND: f32 = 159.0 - 200.0 * 9.0 / 16.0;
/// The accent border outside the preview shown (viewer.md: 3).
pub const GRID_CHOSEN_WIDTH: f32 = 3.0;
/// The border outside the preview under the pointer.
pub const GRID_HOVER_WIDTH: f32 = 2.0;
/// A preview's number: its text size and the space above it (viewer.md: 13, half of 12).
pub const GRID_NUMBER_TEXT: f32 = 13.0;
pub const GRID_NUMBER_GAP: f32 = 6.0;
/// How long nothing on the screen moves before a page without drawing threads (the web) draws a
/// preview in a frame: longer than the gap between two events of a scroll in progress.
pub const GRID_STILL_AFTER: f64 = 0.25;

/// The tallest and the widest a slide is against its width: `p:sldSz` holds each side between
/// 914400 and 51206400 EMU (ECMA-376 `ST_SlideSizeCoordinate`).
const SLIDE_ASPECT: (f64, f64) = (914_400.0 / 51_206_400.0, 51_206_400.0 / 914_400.0);

/// How wide a preview is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridSize {
    /// 120 points.
    Small,
    /// 200 points, the viewer's.
    Medium,
    /// 320 points.
    Large,
    /// A width in points, held between 64 and 1024.
    Width(f32),
}

impl GridSize {
    /// The width of a preview in points.
    #[must_use]
    pub fn width(self) -> f32 {
        match self {
            GridSize::Small => 120.0,
            GridSize::Medium => 200.0,
            GridSize::Large => 320.0,
            GridSize::Width(w) if w.is_finite() => w.clamp(64.0, 1024.0),
            GridSize::Width(_) => 200.0,
        }
    }

    /// The size of a preview of a slide `slide_width` by `slide_height`: its width and the
    /// slide's aspect within `p:sldSz`'s, or 3:4 when the size gives none.
    #[must_use]
    pub fn preview(self, slide_width: f64, slide_height: f64) -> Vec2 {
        let aspect = slide_height / slide_width;
        let aspect = match aspect.is_finite() && aspect > 0.0 {
            true => aspect.clamp(SLIDE_ASPECT.0, SLIDE_ASPECT.1),
            false => 0.75,
        };
        vec2(self.width(), self.width() * aspect as f32)
    }
}

/// The colours a grid is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridStyle {
    /// Behind the previews: the workspace's.
    pub background: Color32,
    /// Around a preview, 1 point inside it.
    pub border: Color32,
    /// Outside the preview shown.
    pub accent: Color32,
    /// Outside the preview under the pointer.
    pub hover: Color32,
    /// In place of a preview whose picture is not drawn yet.
    pub pending: Color32,
    /// A preview's number.
    pub number: Color32,
}

impl GridStyle {
    /// The viewer's light colours (viewer.md 「색」: 작업 영역, 강조색, 미리 보기, 슬라이드 번호).
    #[must_use]
    pub fn light() -> Self {
        let accent = Color32::from_rgb(0xB0, 0x40, 0x24);
        GridStyle {
            background: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            border: Color32::from_rgb(0xD0, 0xD0, 0xD0),
            accent,
            hover: accent.gamma_multiply(0.5),
            pending: Color32::from_rgb(0xF2, 0xF2, 0xF2),
            number: Color32::from_rgb(0x21, 0x21, 0x21),
        }
    }

    /// The viewer's dark colours.
    #[must_use]
    pub fn dark() -> Self {
        let accent = Color32::from_rgb(0xD8, 0x74, 0x5F);
        GridStyle {
            background: Color32::from_rgb(0x2D, 0x2D, 0x2D),
            border: Color32::from_rgb(0x4A, 0x4A, 0x4A),
            accent,
            hover: accent.gamma_multiply(0.5),
            pending: Color32::from_rgb(0x3A, 0x3A, 0x3A),
            number: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        }
    }
}

impl Default for GridStyle {
    fn default() -> Self {
        GridStyle::light()
    }
}

/// A key that moves the preview shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridMove {
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
}

impl GridMove {
    /// The move a key makes, if it makes one.
    #[must_use]
    pub fn of(key: Key) -> Option<GridMove> {
        match key {
            Key::ArrowLeft => Some(GridMove::Left),
            Key::ArrowRight => Some(GridMove::Right),
            Key::ArrowUp => Some(GridMove::Up),
            Key::ArrowDown => Some(GridMove::Down),
            Key::PageUp => Some(GridMove::PageUp),
            Key::PageDown => Some(GridMove::PageDown),
            Key::Home => Some(GridMove::Home),
            Key::End => Some(GridMove::End),
            _ => None,
        }
    }
}

/// Where the previews of a grid stand: pure geometry, in points from the top left of the
/// grid's content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLayout {
    /// How many previews a row holds.
    pub columns: usize,
    /// The space at each end of a row and between two previews.
    pub space: f32,
    /// A preview's size.
    pub preview: Vec2,
    /// The distance from the top of one row's previews to the next's.
    pub pitch: f32,
    /// How many previews the grid holds.
    pub count: usize,
}

impl GridLayout {
    /// The grid of `count` previews `preview` large in a row `width` wide: as many in a row as
    /// leave at least [`GRID_GAP`] between them and at the ends, the width left over shared by
    /// the margins and the gaps alike. A row leaves [`GRID_NUMBER_BAND`] under its previews for
    /// their numbers, else [`GRID_GAP`].
    #[must_use]
    pub fn new(width: f32, preview: Vec2, count: usize, numbers: bool) -> Self {
        let fit = ((width - GRID_GAP) / (preview.x + GRID_GAP)).floor();
        let columns = if fit >= 1.0 { fit as usize } else { 1 };
        let space = (width - columns as f32 * preview.x) / (columns as f32 + 1.0);
        let below = match numbers {
            true => GRID_NUMBER_BAND,
            false => GRID_GAP,
        };
        GridLayout {
            columns,
            space: space.max(0.0),
            preview,
            pitch: preview.y + below,
            count,
        }
    }

    /// How many rows the previews fill.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.count.div_ceil(self.columns)
    }

    /// How tall the grid is: the first row's distance from the top and the rows.
    #[must_use]
    pub fn height(&self) -> f32 {
        GRID_TOP + self.rows() as f32 * self.pitch
    }

    /// The rectangle of the preview of the slide at `index`.
    #[must_use]
    pub fn cell(&self, index: usize) -> Rect {
        let (row, column) = (index / self.columns, index % self.columns);
        let min = pos2(
            self.space + column as f32 * (self.preview.x + self.space),
            GRID_TOP + row as f32 * self.pitch,
        );
        Rect::from_min_size(min, self.preview)
    }

    /// The rows that reach into the span `top` to `bottom` of the content.
    #[must_use]
    pub fn rows_in(&self, top: f32, bottom: f32) -> Range<usize> {
        let first = ((top - GRID_TOP) / self.pitch).floor().max(0.0) as usize;
        let end = ((bottom - GRID_TOP) / self.pitch).ceil().max(0.0) as usize;
        first.min(self.rows())..end.min(self.rows())
    }

    /// The slides in the rows `rows`.
    #[must_use]
    pub fn slides_in(&self, rows: &Range<usize>) -> Range<usize> {
        (rows.start * self.columns).min(self.count)..(rows.end * self.columns).min(self.count)
    }

    /// The slide a move from `from` reaches, `screen_rows` being how many rows one screen holds
    /// ([`GridMove::from`]).
    #[must_use]
    pub fn step(&self, from: usize, to: GridMove, screen_rows: usize) -> usize {
        to.from(from, self.columns, screen_rows, self.count)
    }
}

impl GridMove {
    /// The slide this move reaches from the slide `from` of `count` in a grid of `columns`
    /// columns, `screen_rows` being how many rows one screen holds: an arrow one preview or one
    /// row, Page Up and Page Down a screen of rows with the column kept, Home and End the first
    /// and the last. The slide stays within the grid.
    #[must_use]
    pub fn from(self, from: usize, columns: usize, screen_rows: usize, count: usize) -> usize {
        let last = count.saturating_sub(1);
        let page = screen_rows.max(1) * columns;
        let moved = match self {
            GridMove::Left => from.saturating_sub(1),
            GridMove::Right => from.saturating_add(1),
            GridMove::Up => from.saturating_sub(columns),
            GridMove::Down => from.saturating_add(columns),
            GridMove::PageUp => from.saturating_sub(page),
            GridMove::PageDown => from.saturating_add(page),
            GridMove::Home => 0,
            GridMove::End => last,
        };
        moved.min(last)
    }
}

/// A preview that is on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridCell {
    /// The slide's index in the deck.
    pub index: usize,
    /// The preview's rectangle on the screen.
    pub rect: Rect,
}

/// What a grid keeps between frames: where it scrolled, what it was asked to scroll to, and
/// how it moved.
#[derive(Clone, Debug)]
pub struct GridState {
    /// A slide to bring into view in the coming frame, and whether to centre it.
    reveal: Option<(usize, bool)>,
    motion: RowMotion,
    /// When the grid last moved: its rows, a scroll, a press or a finger.
    moved_at: f64,
    /// How many previews a row held and how many rows one screen held in the last frame.
    columns: usize,
    screen_rows: usize,
    /// Whether the grid has yet to show a frame since it was opened: its first rows are not a
    /// move.
    fresh: bool,
}

impl Default for GridState {
    fn default() -> Self {
        GridState {
            reveal: None,
            motion: RowMotion::default(),
            // A grid that has not moved yet is still: its first previews are drawn at once.
            moved_at: f64::NEG_INFINITY,
            columns: 0,
            screen_rows: 0,
            fresh: true,
        }
    }
}

impl GridState {
    /// Scrolls the grid, in its next frame, no farther than it takes to show the preview of the
    /// slide at `index`.
    pub fn reveal(&mut self, index: usize) {
        self.reveal = Some((index, false));
    }

    /// Scrolls the grid, in its next frame, to put the preview of the slide at `index` in the
    /// middle of the screen, or at its edge where the grid ends first.
    pub fn centre_on(&mut self, index: usize) {
        self.reveal = Some((index, true));
    }

    /// Forgets how the grid moved, as a grid opened again does: its first rows are drawn at
    /// once, not after the grid has been still.
    pub fn restart(&mut self) {
        self.motion = RowMotion::default();
        self.moved_at = f64::NEG_INFINITY;
        self.fresh = true;
    }

    /// How many previews a row held in the last frame; 0 before one.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.columns
    }
}

/// What one frame of the grid did.
#[derive(Clone, Debug, Default)]
pub struct GridOutput {
    /// The slide whose preview was pressed or tapped, or that Return or Space picked.
    pub picked: Option<usize>,
    /// The slide a key moved to; it becomes the slide shown.
    pub marked: Option<usize>,
    /// The slide whose preview is under the pointer.
    pub hovered: Option<usize>,
    /// The previews on the screen.
    pub cells: Vec<GridCell>,
    /// How many of them have no picture yet.
    pub waiting: usize,
}

/// The slides of a deck as a grid of previews.
pub struct Grid<'a> {
    deck: &'a Deck,
    options: &'a RenderOptions<'a>,
    shown: usize,
    size: GridSize,
    style: GridStyle,
    labels: &'a [String],
    numbers: bool,
}

impl<'a> Grid<'a> {
    /// The grid of `deck`'s slides, drawn with `options`, marking the slide at `shown`.
    #[must_use]
    pub fn new(deck: &'a Deck, shown: usize, options: &'a RenderOptions<'a>) -> Self {
        Grid {
            deck,
            options,
            shown,
            size: GridSize::Medium,
            style: GridStyle::default(),
            labels: &[],
            numbers: false,
        }
    }

    /// How wide the previews are.
    #[must_use]
    pub fn size(mut self, size: GridSize) -> Self {
        self.size = size;
        self
    }

    /// The colours.
    #[must_use]
    pub fn style(mut self, style: GridStyle) -> Self {
        self.style = style;
        self
    }

    /// The names assistive technology reads for the previews, by slide; a slide without one is
    /// read by its number.
    #[must_use]
    pub fn labels(mut self, labels: &'a [String]) -> Self {
        self.labels = labels;
        self
    }

    /// Whether the previews carry their numbers, from 1.
    #[must_use]
    pub fn numbers(mut self, numbers: bool) -> Self {
        self.numbers = numbers;
        self
    }

    /// Draws the grid in all the space `ui` has left and takes this frame's input. The grid's
    /// pictures come from the cache of `canvas`, which this pumps once ([`crate::SlideCache::pump`]).
    pub fn show(self, ui: &mut Ui, canvas: &mut CanvasState, state: &mut GridState) -> GridOutput {
        let ctx = ui.ctx().clone();
        let area = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(area, CornerRadius::ZERO, self.style.background);
        let count = self.deck.slides.len();
        let mut out = GridOutput::default();
        if count == 0 {
            return out;
        }
        let (slide_width, slide_height) = canvas.cache().size_ahead(self.deck, 0);
        let preview = self.size.preview(slide_width, slide_height);
        let scale = f64::from(preview.x * ctx.pixels_per_point()) / slide_width.max(1.0);
        let shown = self.shown.min(count - 1);
        let (marked_by_key, picked_by_key) = self.keys(ui, state, shown, count);
        out.marked = marked_by_key;
        out.picked = picked_by_key;
        let marked = out.marked.unwrap_or(shown);
        let mut shown_rows = 0..0;
        let mut screenful = 1;
        let mut layout = None;
        // A finger or a pointer dragging the previews scrolls the grid. egui turns this on only
        // after it has seen a touch, which is after the first drag on a touch screen has begun.
        let scroll_source = ScrollSource {
            drag: DragScroll::Always,
            ..ScrollSource::default()
        };
        egui::ScrollArea::vertical()
            .id_salt("slideglance grid")
            .auto_shrink([false, false])
            .scroll_source(scroll_source)
            .show_viewport(ui, |ui, viewport| {
                let grid = GridLayout::new(ui.available_width(), preview, count, self.numbers);
                ui.set_width(ui.available_width());
                ui.set_height(grid.height());
                let origin = ui.min_rect().min;
                shown_rows = grid.rows_in(viewport.min.y, viewport.max.y);
                screenful = (viewport.height() / grid.pitch).ceil().max(1.0) as usize;
                for index in grid.slides_in(&shown_rows) {
                    let rect = grid.cell(index).translate(origin.to_vec2());
                    let id = ui.scope_id().with(("cell", index));
                    // Not focusable: the grid takes its keys itself, and a focused preview would hold them back.
                    let response = ui.interact(rect, id, Sense::CLICK);
                    let ahead = canvas.cache_mut().picture_ahead(
                        &ctx,
                        self.deck,
                        index,
                        scale,
                        Need::Shown,
                        false,
                    );
                    if matches!(ahead, Ahead::Waiting | Ahead::Standing(_)) {
                        out.waiting += 1;
                    }
                    self.paint(ui, rect, &ahead, index, marked, response.hovered());
                    if response.hovered() {
                        out.hovered = Some(index);
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if response.clicked() {
                        out.picked = Some(index);
                    }
                    let label = self.labels.get(index).cloned();
                    let selected = index == marked;
                    response.widget_info(move || {
                        let name = label.clone().unwrap_or_else(|| (index + 1).to_string());
                        WidgetInfo::selected(Role::ListItem, true, selected, name)
                    });
                    out.cells.push(GridCell { index, rect });
                }
                if let Some((index, centre)) = state.reveal.take()
                    && index < count
                {
                    let cell = grid.cell(index).translate(origin.to_vec2());
                    let seen = shown_rows.contains(&(index / grid.columns));
                    let align = (centre && !seen).then_some(Align::Center);
                    ui.scroll_to_rect(cell.expand(GRID_GAP), align);
                }
                layout = Some(grid);
            });
        if let Some(grid) = layout {
            state.columns = grid.columns;
            state.screen_rows = screenful;
            let rows = grid.rows();
            // The rows a screenful past each end are asked for next, nearest first.
            for row in state.motion.ahead(&shown_rows, screenful, rows) {
                for index in grid.slides_in(&(row..row + 1)) {
                    let _ = canvas.cache_mut().picture_ahead(
                        &ctx,
                        self.deck,
                        index,
                        scale,
                        Need::Ahead,
                        false,
                    );
                }
            }
        }
        let (now, moving) = ctx.input(|i| {
            let moving =
                i.smooth_scroll_delta != Vec2::ZERO || i.pointer.any_down() || i.any_touches();
            (i.time, moving)
        });
        let first_frame = std::mem::take(&mut state.fresh);
        let moved = !first_frame && state.motion.moved;
        if moved || moving {
            state.moved_at = now;
        }
        let still = now - state.moved_at >= GRID_STILL_AFTER;
        canvas
            .cache_mut()
            .pump(&ctx, self.deck, self.options, still);
        out
    }

    /// The slide this frame's keys move the mark to, if they move it, and the slide they pick:
    /// Return and Space pick the slide marked. Keys act only while the screen has the focus and
    /// no widget of it has.
    fn keys(
        &self,
        ui: &Ui,
        state: &mut GridState,
        shown: usize,
        count: usize,
    ) -> (Option<usize>, Option<usize>) {
        let ctx = ui.ctx();
        if !ctx.input(|i| i.focused) || ctx.memory(|m| m.focused().is_some()) {
            return (None, None);
        }
        let keys: Vec<Key> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if !modifiers.command && !modifiers.alt => Some(*key),
                    _ => None,
                })
                .collect()
        });
        let mut at = shown;
        let mut picked = None;
        for key in keys {
            if let Some(to) = GridMove::of(key) {
                at = to.from(at, state.columns.max(1), state.screen_rows, count);
            } else if matches!(key, Key::Enter | Key::Space) {
                picked = Some(at);
            }
        }
        let marked = (at != shown).then_some(at);
        if marked.is_some() {
            state.reveal(at);
        }
        (marked, picked)
    }

    /// One preview: its place, picture, border and number.
    fn paint(
        &self,
        ui: &Ui,
        rect: Rect,
        ahead: &Ahead,
        index: usize,
        marked: usize,
        hovered: bool,
    ) {
        let painter = ui.painter();
        match ahead {
            Ahead::Drawn(texture) | Ahead::Standing(texture) => {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.rect_filled(rect, CornerRadius::ZERO, self.style.pending);
                painter.image(*texture, rect, uv, Color32::WHITE);
            }
            Ahead::Waiting | Ahead::Failed(_) => {
                painter.rect_filled(rect, CornerRadius::ZERO, self.style.pending);
            }
        }
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, self.style.border),
            StrokeKind::Inside,
        );
        if index == marked {
            painter.rect_stroke(
                rect,
                CornerRadius::ZERO,
                Stroke::new(GRID_CHOSEN_WIDTH, self.style.accent),
                StrokeKind::Outside,
            );
        } else if hovered {
            painter.rect_stroke(
                rect,
                CornerRadius::ZERO,
                Stroke::new(GRID_HOVER_WIDTH, self.style.hover),
                StrokeKind::Outside,
            );
        }
        if self.numbers {
            painter.text(
                Pos2::new(rect.left(), rect.bottom() + GRID_NUMBER_GAP),
                Align2::LEFT_TOP,
                (index + 1).to_string(),
                FontId::proportional(GRID_NUMBER_TEXT),
                self.style.number,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::{GRID_GAP, GRID_NUMBER_BAND, GRID_TOP, GridLayout, GridMove, GridSize};

    const SIXTEEN_BY_NINE: (f64, f64) = (1280.0, 720.0);

    fn layout(width: f32, count: usize) -> GridLayout {
        let preview = GridSize::Medium.preview(SIXTEEN_BY_NINE.0, SIXTEEN_BY_NINE.1);
        GridLayout::new(width, preview, count, true)
    }

    #[test]
    fn the_medium_grid_stands_as_the_viewers_sorter_does() {
        // viewer.md 「치수」 여러 슬라이드: at 1600 wide 7 previews and 25 between them, at 834
        // wide 3 and 58.5; a 16:9 preview is 112.5 tall and a row 159 from the next.
        let wide = layout(1600.0, 20);
        assert_eq!((wide.columns, wide.space), (7, 25.0));
        let narrow = layout(834.0, 20);
        assert_eq!((narrow.columns, narrow.space), (3, 58.5));
        assert_eq!(wide.preview, vec2(200.0, 112.5));
        assert_eq!(wide.pitch, 159.0);
        assert_eq!(GRID_NUMBER_BAND, 46.5);
        assert_eq!(wide.cell(0).min, egui::pos2(25.0, GRID_TOP));
    }

    #[test]
    fn a_row_too_narrow_for_two_holds_one_centred() {
        let one = layout(230.0, 3);
        assert_eq!((one.columns, one.space), (1, 15.0));
        let tiny = layout(100.0, 3);
        assert_eq!(tiny.columns, 1);
        assert_eq!(tiny.space, 0.0);
    }

    #[test]
    fn a_short_last_row_keeps_the_columns_above_it() {
        let grid = layout(1600.0, 9);
        assert_eq!(grid.rows(), 2);
        assert_eq!(grid.cell(7).min.x, grid.cell(0).min.x);
        assert_eq!(grid.cell(8).min.x, grid.cell(1).min.x);
        assert_eq!(grid.cell(7).min.y, GRID_TOP + grid.pitch);
    }

    #[test]
    fn rows_without_numbers_leave_the_gap() {
        let preview = GridSize::Small.preview(SIXTEEN_BY_NINE.0, SIXTEEN_BY_NINE.1);
        let grid = GridLayout::new(600.0, preview, 5, false);
        assert_eq!(grid.pitch, preview.y + GRID_GAP);
    }

    #[test]
    fn only_the_rows_in_the_span_are_visible() {
        let grid = layout(1600.0, 70);
        assert_eq!(grid.rows(), 10);
        assert_eq!(grid.rows_in(0.0, 300.0), 0..2);
        // The first row ends 40 + 112.5 down, the second starts 199 down.
        assert_eq!(grid.rows_in(160.0, 190.0), 0..1);
        assert_eq!(grid.rows_in(160.0, 200.0), 0..2);
        assert_eq!(grid.rows_in(5000.0, 6000.0), 10..10);
        assert_eq!(grid.slides_in(&(2..4)), 14..28);
        assert_eq!(grid.slides_in(&(9..10)), 63..70);
    }

    #[test]
    fn keys_move_by_a_preview_a_row_a_screen_and_to_the_ends() {
        let grid = layout(1600.0, 30);
        assert_eq!(grid.columns, 7);
        assert_eq!(grid.step(10, GridMove::Right, 3), 11);
        assert_eq!(grid.step(10, GridMove::Left, 3), 9);
        assert_eq!(grid.step(10, GridMove::Down, 3), 17);
        assert_eq!(grid.step(10, GridMove::Up, 3), 3);
        assert_eq!(grid.step(10, GridMove::PageDown, 2), 24);
        assert_eq!(grid.step(10, GridMove::PageUp, 2), 0);
        assert_eq!(grid.step(10, GridMove::Home, 2), 0);
        assert_eq!(grid.step(10, GridMove::End, 2), 29);
        assert_eq!(grid.step(29, GridMove::Right, 2), 29);
        assert_eq!(grid.step(27, GridMove::Down, 2), 29);
        assert_eq!(grid.step(0, GridMove::Left, 2), 0);
    }

    #[test]
    fn a_preview_keeps_the_slides_aspect_within_the_sizes_pptx_allows() {
        assert_eq!(GridSize::Small.preview(1280.0, 720.0).x, 120.0);
        assert_eq!(GridSize::Width(1.0).width(), 64.0);
        assert_eq!(GridSize::Width(5000.0).width(), 1024.0);
        assert_eq!(GridSize::Width(f32::NAN).width(), 200.0);
        assert_eq!(GridSize::Medium.preview(0.0, 0.0).y, 150.0);
        let tall = GridSize::Medium.preview(1.0, 1000.0);
        assert!(tall.y <= 200.0 * 56.0 + 1.0);
    }
}
