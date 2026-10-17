//! Places between the characters of a body of words: where the caret stands, which place a
//! point picks, where the arrow keys move, and what a selection covers.
//!
//! Every answer is read off the character boxes `slideglance-text` reads from the drawing
//! (`slideglance_render::boxes::text::SlideText::char_boxes`), never measured again here. A
//! place has two edges it can stand on: the leading edge of the box of the character after
//! it, and the trailing edge of the box of the character before it. The canvas takes the
//! leading edge where both exist, so a place where a line wraps stands at the start of the
//! next line.
//!
//! What the boxes cannot answer is not answered: a character the drawing does not show (a
//! space a line ends in, a line break) has no box, so a place beside it stands at its
//! neighbour's edge; a paragraph with no drawn character has no place; and a box on a turned
//! frame is the upright box covering it, so a caret there is that box's edge. Which way a
//! body's lines run is read off the order of its boxes (`slideglance-text` states no writing
//! direction on a character box).

use std::collections::BTreeMap;

use slideglance_draw::Rect;
use slideglance_render::boxes::text::SlideCharBox;

/// A body of words on a slide: a shape's, or one table cell's.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Body {
    /// The key of the element the words are drawn in.
    pub key: String,
    /// The table cell, as its row and its place in the row, both from 0; `None` for a
    /// shape's words.
    pub cell: Option<(usize, usize)>,
}

/// A place between two characters of a body: before the character `offset` of paragraph
/// `paragraph`, both counted from 0 in characters, as an edit addresses them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextPos {
    pub paragraph: usize,
    pub offset: usize,
}

impl TextPos {
    #[must_use]
    pub fn new(paragraph: usize, offset: usize) -> Self {
        TextPos { paragraph, offset }
    }
}

/// A range of a body's characters, `start` included and `end` left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextRange {
    pub start: TextPos,
    pub end: TextPos,
}

impl TextRange {
    /// The range between two places, in either order.
    #[must_use]
    pub fn between(a: TextPos, b: TextPos) -> Self {
        TextRange {
            start: a.min(b),
            end: a.max(b),
        }
    }

    /// The empty range at `at`.
    #[must_use]
    pub fn at(at: TextPos) -> Self {
        TextRange { start: at, end: at }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// One place a caret can stand: the place, the drawn line it stands on, and the edge it
/// stands at (across a horizontal line, down a vertical one) with the box it is the edge of.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    pos: TextPos,
    line: usize,
    edge: f64,
    rect: Rect,
}

/// The drawn characters of one body, in drawing order, answering where its places are.
#[derive(Clone, Debug)]
pub struct BodyText<'c> {
    boxes: Vec<&'c SlideCharBox>,
    /// Whether the body's lines run down the slide (a vertical body) rather than across.
    vertical: bool,
    /// Whether its characters follow one another toward smaller coordinates along the line:
    /// right to left across, or bottom to top down a turned body.
    backward: bool,
    slots: Vec<Slot>,
}

impl<'c> BodyText<'c> {
    /// The drawn characters of `body` among `chars`; `None` when it draws none.
    #[must_use]
    pub fn of(chars: &'c [SlideCharBox], body: &Body) -> Option<Self> {
        let boxes: Vec<&SlideCharBox> = chars
            .iter()
            .filter(|c| c.key == body.key && c.cell == body.cell)
            .collect();
        if boxes.is_empty() {
            return None;
        }
        let (vertical, backward) = direction(&boxes);
        let mut slots = Vec::with_capacity(boxes.len() * 2);
        for (i, b) in boxes.iter().enumerate() {
            let pos = TextPos::new(b.char.paragraph, b.char.offset);
            let (lead, trail) = edges(b.rect, vertical, backward);
            slots.push(Slot {
                pos,
                line: b.char.line,
                edge: lead,
                rect: b.rect,
            });
            let after = TextPos::new(pos.paragraph, pos.offset + 1);
            let joined = boxes.get(i + 1).is_some_and(|n| {
                n.char.line == b.char.line && TextPos::new(n.char.paragraph, n.char.offset) == after
            });
            if !joined {
                slots.push(Slot {
                    pos: after,
                    line: b.char.line,
                    edge: trail,
                    rect: b.rect,
                });
            }
        }
        Some(BodyText {
            boxes,
            vertical,
            backward,
            slots,
        })
    }

    /// Whether the body's lines run down the slide.
    #[must_use]
    pub fn is_vertical(&self) -> bool {
        self.vertical
    }

    /// Whether the body's characters follow one another toward smaller coordinates.
    #[must_use]
    pub fn is_backward(&self) -> bool {
        self.backward
    }

    /// The box covering every drawn character of the body, in slide px.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.boxes
            .iter()
            .map(|b| b.rect)
            .reduce(Rect::union)
            .unwrap_or_else(|| Rect::new(0.0, 0.0, 0.0, 0.0))
    }

    /// The caret at `pos`, as a line of no width in slide px: down the height of its box's
    /// line strip across a horizontal line, across its width down a vertical one. `None` for
    /// a place no drawn character stands beside.
    #[must_use]
    pub fn caret(&self, pos: TextPos) -> Option<Rect> {
        let slot = self.slot(pos)?;
        Some(caret_of(slot, self.vertical))
    }

    /// The place nearest the slide point `(x, y)`: on the line whose strip holds it, or the
    /// nearest line, the place whose edge is nearest along the line.
    #[must_use]
    pub fn at(&self, x: f64, y: f64) -> TextPos {
        let (along, across) = match self.vertical {
            false => (x, y),
            true => (y, x),
        };
        let mut lines: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for s in &self.slots {
            let (from, to) = span_across(s.rect, self.vertical);
            let e = lines.entry(s.line).or_insert((from, to));
            e.0 = e.0.min(from);
            e.1 = e.1.max(to);
        }
        let line = lines
            .iter()
            .map(|(line, (from, to))| (*line, distance(across, *from, *to)))
            .fold(None::<(usize, f64)>, |best, (line, d)| match best {
                Some((_, held)) if held <= d => best,
                _ => Some((line, d)),
            })
            .map_or(0, |(line, _)| line);
        self.nearest_on(line, along)
            .map_or(self.slots[0].pos, |s| s.pos)
    }

    /// The place one character on from `pos`, forward or back; `pos` itself at either end.
    #[must_use]
    pub fn step(&self, pos: TextPos, forward: bool) -> TextPos {
        let Some(i) = self.index(pos) else {
            return self.nearest_pos(pos);
        };
        let found = match forward {
            true => self.slots[i + 1..].iter().find(|s| s.pos != pos),
            false => self.slots[..i].iter().rev().find(|s| s.pos != pos),
        };
        found.map_or(pos, |s| s.pos)
    }

    /// The place on the line after (or before) the one `pos` stands on, nearest its caret
    /// along the line; `pos` itself on the last (or first) line.
    #[must_use]
    pub fn line_step(&self, pos: TextPos, down: bool) -> TextPos {
        let Some(slot) = self.slot(pos) else {
            return self.nearest_pos(pos);
        };
        let mut lines: Vec<usize> = self.slots.iter().map(|s| s.line).collect();
        lines.dedup();
        let Some(at) = lines.iter().position(|l| *l == slot.line) else {
            return pos;
        };
        let next = match down {
            true => lines.get(at + 1),
            false => at.checked_sub(1).and_then(|i| lines.get(i)),
        };
        match next {
            Some(line) => self.nearest_on(*line, slot.edge).map_or(pos, |s| s.pos),
            None => pos,
        }
    }

    /// The first place of the line `pos` stands on.
    #[must_use]
    pub fn line_start(&self, pos: TextPos) -> TextPos {
        let line = self.slot(pos).map(|s| s.line);
        self.slots
            .iter()
            .find(|s| Some(s.line) == line)
            .map_or(pos, |s| s.pos)
    }

    /// The last place of the line `pos` stands on.
    #[must_use]
    pub fn line_end(&self, pos: TextPos) -> TextPos {
        let line = self.slot(pos).map(|s| s.line);
        self.slots
            .iter()
            .rev()
            .find(|s| Some(s.line) == line)
            .map_or(pos, |s| s.pos)
    }

    /// The first place of the body.
    #[must_use]
    pub fn start(&self) -> TextPos {
        self.slots[0].pos
    }

    /// The last place of the body.
    #[must_use]
    pub fn end(&self) -> TextPos {
        self.slots[self.slots.len() - 1].pos
    }

    /// The indices, in the body's drawing order, of its drawn characters in `range`: what
    /// `SlideText::range_boxes` counts a shape's characters by.
    #[must_use]
    pub fn drawn_indices(&self, range: TextRange) -> (usize, usize) {
        let first = |at: TextPos| {
            self.boxes
                .iter()
                .position(|b| TextPos::new(b.char.paragraph, b.char.offset) >= at)
                .unwrap_or(self.boxes.len())
        };
        (first(range.start), first(range.end))
    }

    /// The boxes covering `range`, one a drawn line, in slide px: the union of the upright
    /// boxes of its characters on each line.
    #[must_use]
    pub fn range_rects(&self, range: TextRange) -> Vec<Rect> {
        let mut out: Vec<(usize, Rect)> = Vec::new();
        for b in &self.boxes {
            let pos = TextPos::new(b.char.paragraph, b.char.offset);
            if pos < range.start || pos >= range.end {
                continue;
            }
            match out.last_mut() {
                Some((line, rect)) if *line == b.char.line => *rect = rect.union(b.rect),
                _ => out.push((b.char.line, b.rect)),
            }
        }
        out.into_iter().map(|(_, r)| r).collect()
    }

    /// The last offset after a drawn character of `paragraph`: where the caret stands at the
    /// end of what the paragraph draws.
    #[must_use]
    pub fn paragraph_end(&self, paragraph: usize) -> Option<TextPos> {
        self.slots
            .iter()
            .filter(|s| s.pos.paragraph == paragraph)
            .map(|s| s.pos)
            .max()
    }

    fn slot(&self, pos: TextPos) -> Option<&Slot> {
        self.index(pos).map(|i| &self.slots[i])
    }

    /// The slot standing at `pos`: the first one, which is the leading edge of the box after
    /// it where there is one.
    fn index(&self, pos: TextPos) -> Option<usize> {
        let mut found = None;
        for (i, s) in self.slots.iter().enumerate() {
            if s.pos != pos {
                continue;
            }
            let lead = self.boxes.iter().any(|b| {
                b.char.line == s.line && TextPos::new(b.char.paragraph, b.char.offset) == pos
            });
            if lead {
                return Some(i);
            }
            found.get_or_insert(i);
        }
        found
    }

    /// The place of the body nearest `pos` in reading order: the first at or after it, or the
    /// last.
    fn nearest_pos(&self, pos: TextPos) -> TextPos {
        self.slots
            .iter()
            .map(|s| s.pos)
            .find(|p| *p >= pos)
            .unwrap_or_else(|| self.end())
    }

    fn nearest_on(&self, line: usize, along: f64) -> Option<&Slot> {
        self.slots
            .iter()
            .filter(|s| s.line == line)
            .fold(None::<&Slot>, |best, s| match best {
                Some(b) if (b.edge - along).abs() <= (s.edge - along).abs() => best,
                _ => Some(s),
            })
    }
}

/// Which way the characters of `boxes` follow one another on their lines: down rather than
/// across where most pairs of neighbours on one line stand one below the other, and backward
/// where most of those pairs step toward smaller coordinates along that axis. The boxes say
/// nothing more; a body of one character a line reads as across and forward.
fn direction(boxes: &[&SlideCharBox]) -> (bool, bool) {
    let (mut down, mut across) = (0usize, 0usize);
    let (mut up, mut left) = (0usize, 0usize);
    for pair in boxes.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.char.line != b.char.line {
            continue;
        }
        let dx = b.rect.x - a.rect.x;
        let dy = b.rect.y - a.rect.y;
        if dy.abs() > dx.abs() {
            down += 1;
            up += usize::from(dy < 0.0);
        } else {
            across += 1;
            left += usize::from(dx < 0.0);
        }
    }
    let vertical = down > across;
    let backward = match vertical {
        true => up * 2 > down,
        false => left * 2 > across,
    };
    (vertical, backward)
}

/// The leading and trailing edges of a character box along its line.
fn edges(r: Rect, vertical: bool, backward: bool) -> (f64, f64) {
    let (low, high) = match vertical {
        false => (r.x, r.right()),
        true => (r.y, r.bottom()),
    };
    match backward {
        false => (low, high),
        true => (high, low),
    }
}

/// Where a box stands across its line.
fn span_across(r: Rect, vertical: bool) -> (f64, f64) {
    match vertical {
        false => (r.y, r.bottom()),
        true => (r.x, r.right()),
    }
}

/// How far `v` is outside `from..=to`; 0 inside.
fn distance(v: f64, from: f64, to: f64) -> f64 {
    if v < from {
        from - v
    } else if v > to {
        v - to
    } else {
        0.0
    }
}

fn caret_of(slot: &Slot, vertical: bool) -> Rect {
    match vertical {
        false => Rect::new(slot.edge, slot.rect.y, 0.0, slot.rect.height),
        true => Rect::new(slot.rect.x, slot.edge, slot.rect.width, 0.0),
    }
}

#[cfg(test)]
mod tests;
