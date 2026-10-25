//! The information page: the start page, settings, about, the open-source licences and the
//! keyboard shortcuts take the whole window body and lay their content out in the widths of
//! viewer.md 「정보 쪽」.

use egui::{Frame, Rect, Ui, UiBuilder, pos2, vec2};

use crate::palette::colors;
pub use crate::tokens::page::PAGE_MARGIN;
use crate::tokens::{CONTENT_WIDTH, NOTICE_WIDTH, PROSE_WIDTH, SIDE_GAP, SIDE_WIDTH};

/// Where the columns of an information page stand in its area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    /// The content column: at most [`CONTENT_WIDTH`], centred in the area with the side column.
    pub content: Rect,
    /// The side column right of it, when the page has one: at most [`SIDE_WIDTH`], [`SIDE_GAP`]
    /// after the content column.
    pub side: Option<Rect>,
}

/// The columns of a page whose area is `area`, with a side column when `side`. A window
/// narrower than the columns shrinks them in proportion; a page with no side column centres
/// its content column.
#[must_use]
pub fn columns(area: Rect, side: bool) -> Columns {
    if !side {
        let width = area.width().min(CONTENT_WIDTH);
        let left = area.center().x - width / 2.0;
        return Columns {
            content: Rect::from_min_size(pos2(left, area.top()), vec2(width, area.height())),
            side: None,
        };
    }
    let full = CONTENT_WIDTH + SIDE_GAP + SIDE_WIDTH;
    let k = (area.width() / full).min(1.0);
    let (content, gap, side) = (CONTENT_WIDTH * k, SIDE_GAP * k, SIDE_WIDTH * k);
    let left = area.center().x - (content + gap + side) / 2.0;
    Columns {
        content: Rect::from_min_size(pos2(left, area.top()), vec2(content, area.height())),
        side: Some(Rect::from_min_size(
            pos2(left + content + gap, area.top()),
            vec2(side, area.height()),
        )),
    }
}

/// How wide a paragraph inside a content column `content` points wide is drawn.
#[must_use]
pub fn prose_width(content: f32) -> f32 {
    content.min(PROSE_WIDTH)
}

/// How wide an empty-state or error notice is drawn in an area `area` points wide.
#[must_use]
pub fn notice_width(area: f32) -> f32 {
    area.min(NOTICE_WIDTH)
}

/// Draws an information page over the whole of `ui`: white, with [`PAGE_MARGIN`] around a
/// content column `add` draws into.
pub fn info_page<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(colors(ui).panel)
        .inner_margin(PAGE_MARGIN)
        .show(ui, |ui| {
            let area = ui.available_rect_before_wrap();
            ui.set_min_size(area.size());
            let column = columns(area, false).content;
            let mut child = ui.new_child(UiBuilder::new().max_rect(column));
            // The page's parts stand apart by their own gaps alone (viewer.md 「치수」 정보 쪽),
            // as the mockup's blocks do, not by egui's spacing between items as well.
            child.spacing_mut().item_spacing.y = 0.0;
            add(&mut child)
        })
        .inner
}

/// Draws an information page with a side column over the whole of `ui`: white, with
/// [`PAGE_MARGIN`] around the content column `add` draws into and the summary or preview column
/// `side` draws into, the two centred together ([`columns`]).
pub fn info_page_with_side<R, S>(
    ui: &mut Ui,
    add: impl FnOnce(&mut Ui) -> R,
    side: impl FnOnce(&mut Ui) -> S,
) -> (R, S) {
    Frame::new()
        .fill(colors(ui).panel)
        .inner_margin(PAGE_MARGIN)
        .show(ui, |ui| {
            let area = ui.available_rect_before_wrap();
            ui.set_min_size(area.size());
            let parts = columns(area, true);
            let mut content = ui.new_child(UiBuilder::new().max_rect(parts.content));
            content.spacing_mut().item_spacing.y = 0.0;
            let inner = add(&mut content);
            let side_rect = parts.side.unwrap_or(parts.content);
            let mut aside = ui.new_child(UiBuilder::new().max_rect(side_rect));
            (inner, side(&mut aside))
        })
        .inner
}
