//! The embedded grid (`slideglance_canvas::Grid`) takes its sizes and colours from constants of the
//! canvas, since the embedding may not depend on the look. They stay the values of viewer.md 「치수」
//! 여러 슬라이드 and 「색」, which the look's tokens and `sorter_row` hold for the viewer's own sorter.

use egui::vec2;
use slideglance_canvas::{
    GRID_CHOSEN_WIDTH, GRID_GAP, GRID_NUMBER_BAND, GRID_NUMBER_GAP, GRID_NUMBER_TEXT, GRID_TOP,
    GridLayout, GridSize, GridStyle,
};
use slideglance_look::palette::{DARK, LIGHT};
use slideglance_look::tokens::slides::{
    CHOSEN_WIDTH, NUMBER_GAP, NUMBER_TEXT, SORTER_GAP, SORTER_ROW_GAP, SORTER_TOP, SORTER_WIDTH,
    sorter_row,
};

#[test]
fn the_grids_sizes_are_the_sorters() {
    assert_eq!(GRID_TOP, SORTER_TOP);
    assert_eq!(GRID_GAP, SORTER_GAP);
    assert_eq!(GRID_NUMBER_BAND, SORTER_ROW_GAP);
    assert_eq!(GRID_CHOSEN_WIDTH, CHOSEN_WIDTH);
    assert_eq!(GRID_NUMBER_TEXT, NUMBER_TEXT);
    // The sorter puts a number half the number gap below the preview.
    assert_eq!(GRID_NUMBER_GAP, NUMBER_GAP / 2.0);
    assert_eq!(GridSize::Medium.width(), SORTER_WIDTH);
}

#[test]
fn the_grids_rows_stand_where_the_sorters_do() {
    let preview = vec2(SORTER_WIDTH, SORTER_WIDTH * 9.0 / 16.0);
    for width in (0..4000).step_by(7) {
        let width = width as f32;
        let (columns, space) = sorter_row(width);
        let grid = GridLayout::new(width, preview, 100, true);
        assert_eq!(
            (grid.columns, grid.space),
            (columns, space),
            "width {width}"
        );
    }
    // 159 from one row's previews to the next's, as the sorter's rows.
    let grid = GridLayout::new(1600.0, preview, 100, true);
    assert_eq!(grid.pitch, slideglance_look::tokens::slides::SORTER_ROW);
}

#[test]
fn the_grids_colours_are_the_viewers() {
    for (style, palette) in [(GridStyle::light(), LIGHT), (GridStyle::dark(), DARK)] {
        assert_eq!(style.background, palette.workspace);
        assert_eq!(style.border, palette.slide_border);
        assert_eq!(style.accent, palette.accent);
        assert_eq!(style.pending, palette.slide_pending);
        assert_eq!(style.number, palette.slide_label);
    }
}
