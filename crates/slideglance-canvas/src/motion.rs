//! How a list of previews moved from one frame to the next, so a screen draws the rows next to
//! the ones it shows while nothing on the screen waits.

use std::ops::Range;

/// How a list of previews moved from one frame to the next: the rows it showed last, which
/// way it last scrolled, and whether the last frame showed other rows than the one before.
#[derive(Clone, Debug, Default)]
pub struct RowMotion {
    last: Range<usize>,
    down: bool,
    /// Whether the last frame showed other rows than the frame before it.
    pub moved: bool,
}

impl RowMotion {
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

#[cfg(test)]
mod tests {
    use super::RowMotion;

    #[test]
    fn rows_ahead_lead_with_the_way_the_list_scrolled() {
        let mut motion = RowMotion::default();
        assert_eq!(motion.ahead(&(2..4), 2, 10), vec![4, 5, 1, 0]);
        assert!(motion.moved);
        assert_eq!(motion.ahead(&(3..5), 2, 10), vec![5, 6, 2, 1]);
        assert_eq!(motion.ahead(&(1..3), 2, 10), vec![0, 3, 4]);
        assert!(motion.moved);
        assert_eq!(motion.ahead(&(1..3), 2, 10), vec![0, 3, 4]);
        assert!(!motion.moved);
    }

    #[test]
    fn no_rows_shown_draws_nothing_ahead() {
        let mut motion = RowMotion::default();
        assert!(motion.ahead(&(0..0), 3, 10).is_empty());
    }
}
