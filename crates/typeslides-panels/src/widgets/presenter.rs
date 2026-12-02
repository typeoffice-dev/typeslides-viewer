//! Where the parts of the presenter view stand on a screen (viewer.md 「치수」 발표자 보기): the
//! places read on a 2560 × 1440 display ([`crate::tokens::presenter`]), scaled to the screen the
//! view fills.

use egui::{Pos2, Rect, Vec2, pos2, vec2};

use crate::tokens::presenter as p;

/// The presenter view's places on the screen `screen`: a place scales by the screen's width and
/// height over the display the places were read on, and a size by the smaller of the two, so
/// text and icons keep their shape on a screen of another shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresenterLayout {
    screen: Rect,
    x: f32,
    y: f32,
    size: f32,
}

impl PresenterLayout {
    #[must_use]
    pub fn new(screen: Rect) -> Self {
        let x = screen.width() / p::WIDTH;
        let y = screen.height() / p::HEIGHT;
        PresenterLayout {
            screen,
            x,
            y,
            size: x.min(y),
        }
    }

    /// `points` of a size (text, an icon, a border, a gap) on this screen.
    #[must_use]
    pub fn size(&self, points: f32) -> f32 {
        points * self.size
    }

    /// The point read at `x`, `y`.
    #[must_use]
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(
            self.screen.left() + x * self.x,
            self.screen.top() + y * self.y,
        )
    }

    /// The place read at `[left, top, width, height]`.
    #[must_use]
    pub fn place(&self, [left, top, width, height]: [f32; 4]) -> Rect {
        Rect::from_min_size(self.at(left, top), vec2(width * self.x, height * self.y))
    }

    /// Where the top tools' row starts.
    #[must_use]
    pub fn top_tools(&self) -> Pos2 {
        self.at(p::TOP_LEFT, p::TOP_TOP)
    }

    /// Where the elapsed time's text box starts.
    #[must_use]
    pub fn timer(&self) -> Pos2 {
        self.at(p::TIMER_LEFT, p::TIMER_TOP)
    }

    /// The right end and the top of the time of day's text box.
    #[must_use]
    pub fn clock(&self) -> Pos2 {
        self.at(p::CLOCK_RIGHT, p::TIMER_TOP)
    }

    /// The slide shown.
    #[must_use]
    pub fn current(&self) -> Rect {
        self.place(p::CURRENT)
    }

    /// Where the bottom tools' row starts.
    #[must_use]
    pub fn bottom_tools(&self) -> Pos2 {
        self.at(p::TOOLS_LEFT, p::TOOLS_TOP)
    }

    /// 「이전」.
    #[must_use]
    pub fn previous(&self) -> Rect {
        self.place(p::PREVIOUS)
    }

    /// Where 「슬라이드 n/N」's text box starts.
    #[must_use]
    pub fn position(&self) -> Pos2 {
        self.at(p::POSITION_LEFT, p::POSITION_TOP)
    }

    /// The progress bar.
    #[must_use]
    pub fn progress(&self) -> Rect {
        self.place(p::PROGRESS)
    }

    /// 「다음」: as far right of the progress bar as 「이전」 stands left of the position.
    #[must_use]
    pub fn next_button(&self) -> Rect {
        let [left, top, width, height] = p::PREVIOUS;
        let gap = p::POSITION_LEFT - (left + width);
        let after = p::PROGRESS[0] + p::PROGRESS[2] + gap;
        self.place([after, top, width, height])
    }

    /// The line left of the right column, from its top to the screen's bottom.
    #[must_use]
    pub fn column_line(&self) -> Rect {
        let top = self.at(p::COLUMN_LINE[0], p::COLUMN_LINE[1]);
        Rect::from_min_max(top, pos2(top.x + self.size(1.0), self.screen.bottom()))
    }

    /// Where 「다음 슬라이드」's text box starts.
    #[must_use]
    pub fn next_heading(&self) -> Pos2 {
        self.at(p::NEXT_HEADING[0], p::NEXT_HEADING[1])
    }

    /// The slide shown next.
    #[must_use]
    pub fn next(&self) -> Rect {
        self.place(p::NEXT)
    }

    /// The line over the notes, to the screen's right edge.
    #[must_use]
    pub fn notes_line(&self) -> Rect {
        let left = self.at(p::NOTES_LINE[0], p::NOTES_LINE[1]);
        Rect::from_min_max(left, pos2(self.screen.right(), left.y + self.size(1.0)))
    }

    /// The notes.
    #[must_use]
    pub fn notes(&self) -> Rect {
        let min = self.at(p::NOTES[0], p::NOTES[1]);
        let max = self.at(p::WIDTH - p::NOTES_RIGHT, p::NOTES_BOTTOM);
        Rect::from_min_max(min, max)
    }

    /// Where 「노트 글자 크게」 and 「노트 글자 작게」 start.
    #[must_use]
    pub fn notes_size(&self) -> Pos2 {
        self.at(p::NOTES_SIZE[0], p::NOTES_SIZE[1])
    }

    /// The slide strip, from its top to the screen's bottom across the screen.
    #[must_use]
    pub fn strip(&self) -> Rect {
        let top = self.at(0.0, p::STRIP_TOP).y;
        Rect::from_min_max(
            pos2(self.screen.left(), top),
            pos2(self.screen.right(), self.screen.bottom()),
        )
    }

    /// The size of a preview in the strip and how far apart the previews start.
    #[must_use]
    pub fn strip_tile(&self) -> (Vec2, f32) {
        let [w, h] = p::STRIP_TILE;
        (vec2(self.size(w), self.size(h)), self.size(p::STRIP_STEP))
    }

    /// The space left of the strip's first preview.
    #[must_use]
    pub fn strip_left(&self) -> f32 {
        self.size(p::STRIP_LEFT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display() -> PresenterLayout {
        PresenterLayout::new(Rect::from_min_size(Pos2::ZERO, vec2(p::WIDTH, p::HEIGHT)))
    }

    #[test]
    fn on_the_display_read_every_place_is_the_reading() {
        let l = display();
        assert_eq!(
            l.current(),
            Rect::from_min_size(pos2(24.0, 112.0), vec2(1513.0, 851.0))
        );
        assert_eq!(
            l.next(),
            Rect::from_min_size(pos2(1776.0, 112.0), vec2(571.0, 321.0))
        );
        assert_eq!(l.previous().min, pos2(681.0, 979.5));
        assert_eq!(l.progress().min, pos2(723.0, 1006.0));
        assert_eq!(l.clock(), pos2(1531.5, 72.0));
        assert_eq!(l.column_line().min, pos2(1561.0, 60.0));
        assert_eq!(l.notes_line().min, pos2(1562.0, 443.0));
        assert_eq!(l.strip().top(), 1286.0);
        // 「다음」 stands 23.5 right of the progress bar, as 「이전」 stands left of the position.
        assert_eq!(l.next_button().left(), 723.0 + 110.0 + 23.5);
    }

    #[test]
    fn on_a_smaller_screen_places_scale_by_each_side_and_sizes_by_the_smaller() {
        let l = PresenterLayout::new(Rect::from_min_size(pos2(10.0, 20.0), vec2(1280.0, 800.0)));
        let near = |a: Pos2, b: Pos2| (a - b).length() < 1e-3;
        assert!(near(l.at(2560.0, 1440.0), pos2(1290.0, 820.0)));
        assert!(near(
            l.current().min,
            pos2(10.0 + 12.0, 20.0 + 112.0 * 800.0 / 1440.0)
        ));
        assert_eq!(l.size(28.0), 14.0);
        let (tile, step) = l.strip_tile();
        assert!((tile - vec2(104.0, 58.5)).length() < 1e-3);
        assert!((step - 112.0).abs() < 1e-3);
    }
}
