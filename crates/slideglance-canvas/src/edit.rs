//! Edit mode's state and the intents it hands back: which element is selected, where the
//! caret and the selection stand in a body of words, what an IME is composing, and what a
//! press, a drag or a key asks the owner of the deck to do.
//!
//! The canvas changes nothing of the deck. Every change is an [`Intent`] the caller turns into
//! an edit through the session, and the slide it draws next is the one the session built, so
//! the words being typed or composed are drawn by the same path as every other word. Places
//! are answered by [`BodyText`] from the character boxes of the drawing; the element under a
//! point by `slideglance_render::boxes::element_at`.

use egui::{Event, ImeEvent, Key, Modifiers};
use slideglance_draw::{NodeKey, Rect};
use slideglance_render::boxes::text::SlideCharBox;
use slideglance_render::boxes::{ElementBox, element_at};

use crate::text::{Body, BodyText, TextPos, TextRange};

/// What edit mode asks the owner of the deck to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// The element now selected, or none.
    Select(Option<NodeKey>),
    /// Replace `range` of `body` with `text`: typed letters, a deletion (empty `text`), a
    /// line break (`"\n"`), or what an IME committed.
    Replace {
        body: Body,
        range: TextRange,
        text: String,
    },
    /// An IME is composing `text` in `range` of `body`, which holds what it composed before
    /// (empty when it starts). The owner shows `text` there until the composition is
    /// committed (a [`Intent::Replace`] of the same range) or dropped (empty `text`).
    Compose {
        body: Body,
        range: TextRange,
        text: String,
    },
    /// Move the element by `(dx, dy)` slide px.
    Move { key: NodeKey, dx: f64, dy: f64 },
    /// Give the element the box `rect`, in slide px.
    Resize { key: NodeKey, rect: Rect },
}

/// A corner or side of a selected element's box that a drag resizes it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    pub const ALL: [Handle; 8] = [
        Handle::TopLeft,
        Handle::Top,
        Handle::TopRight,
        Handle::Right,
        Handle::BottomRight,
        Handle::Bottom,
        Handle::BottomLeft,
        Handle::Left,
    ];

    /// Where the handle stands on `r`.
    #[must_use]
    pub fn point(self, r: Rect) -> (f64, f64) {
        let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        match self {
            Handle::TopLeft => (r.x, r.y),
            Handle::Top => (cx, r.y),
            Handle::TopRight => (r.right(), r.y),
            Handle::Right => (r.right(), cy),
            Handle::BottomRight => (r.right(), r.bottom()),
            Handle::Bottom => (cx, r.bottom()),
            Handle::BottomLeft => (r.x, r.bottom()),
            Handle::Left => (r.x, cy),
        }
    }

    /// `r` with this handle dragged by `(dx, dy)`; a side that would cross the opposite one
    /// stops on it.
    #[must_use]
    pub fn drag(self, r: Rect, dx: f64, dy: f64) -> Rect {
        let (mut left, mut top, mut right, mut bottom) = (r.x, r.y, r.right(), r.bottom());
        let (moves_left, moves_top, moves_right, moves_bottom) = match self {
            Handle::TopLeft => (true, true, false, false),
            Handle::Top => (false, true, false, false),
            Handle::TopRight => (false, true, true, false),
            Handle::Right => (false, false, true, false),
            Handle::BottomRight => (false, false, true, true),
            Handle::Bottom => (false, false, false, true),
            Handle::BottomLeft => (true, false, false, true),
            Handle::Left => (true, false, false, false),
        };
        if moves_left {
            left = (left + dx).min(right);
        }
        if moves_right {
            right = (right + dx).max(left);
        }
        if moves_top {
            top = (top + dy).min(bottom);
        }
        if moves_bottom {
            bottom = (bottom + dy).max(top);
        }
        Rect::new(left, top, right - left, bottom - top)
    }
}

/// Where the caret and the selection stand in a body of words.
#[derive(Clone, Debug, PartialEq)]
pub struct TextEditing {
    pub body: Body,
    /// Where the selection started; the caret where it ends. Equal for no selection.
    pub anchor: TextPos,
    pub caret: TextPos,
    /// The range an IME's composition holds, while it composes.
    pub composing: Option<TextRange>,
}

impl TextEditing {
    /// The selected range.
    #[must_use]
    pub fn range(&self) -> TextRange {
        TextRange::between(self.anchor, self.caret)
    }

    /// The range typed text replaces: the composition's while it composes, else the
    /// selection.
    fn target(&self) -> TextRange {
        self.composing.unwrap_or_else(|| self.range())
    }

    fn place(&mut self, at: TextPos, extend: bool) {
        self.caret = at;
        if !extend {
            self.anchor = at;
        }
    }
}

/// What is selected in edit mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Selection {
    #[default]
    None,
    /// An element as a whole.
    Element(NodeKey),
    /// A place or a range in an element's words.
    Text(TextEditing),
}

/// What a drag in progress does.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    /// Moves the element, from where the press was (slide px).
    Move { key: NodeKey, from: (f64, f64) },
    /// Resizes the element's box by a handle.
    Resize {
        key: NodeKey,
        handle: Handle,
        rect: Rect,
        from: (f64, f64),
    },
    /// Extends the text selection to the point.
    Select,
}

/// Edit mode's state: the selection and the drag in progress.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditState {
    pub selection: Selection,
    pub drag: Option<Drag>,
}

impl EditState {
    /// The key of the element selected, as a whole or by its words.
    #[must_use]
    pub fn selected(&self) -> Option<&str> {
        match &self.selection {
            Selection::None => None,
            Selection::Element(key) => Some(key.as_str()),
            Selection::Text(t) => Some(&t.body.key),
        }
    }

    /// A press at the slide point `at`, the `clicks`-th in a row (2 for a double click),
    /// with `shift` held. `handle` is the handle of the selected element under the point.
    ///
    /// A press on a selected element's handle starts a resize; inside the body being edited
    /// it places the caret (`shift` extends the selection); a double click on an element with
    /// words starts editing them at the point; any other press selects the element under the
    /// point, or nothing, and starts moving it.
    pub fn press(
        &mut self,
        boxes: &[ElementBox],
        chars: &[SlideCharBox],
        at: (f64, f64),
        clicks: u32,
        shift: bool,
        handle: Option<Handle>,
    ) -> Option<Intent> {
        if let (Selection::Element(key), Some(handle)) = (&self.selection, handle)
            && let Some(rect) = box_of(boxes, key)
        {
            self.drag = Some(Drag::Resize {
                key: key.clone(),
                handle,
                rect,
                from: at,
            });
            return None;
        }
        let hit = element_at(boxes, at.0, at.1).cloned();
        if let Selection::Text(t) = &mut self.selection
            && hit.as_ref().is_some_and(|k| k.as_str() == t.body.key)
            && let Some(text) = BodyText::of(chars, &t.body)
        {
            t.composing = None;
            t.place(text.at(at.0, at.1), shift);
            self.drag = Some(Drag::Select);
            return None;
        }
        let Some(key) = hit else {
            self.drag = None;
            let changed = self.selection != Selection::None;
            self.selection = Selection::None;
            return changed.then_some(Intent::Select(None));
        };
        if clicks >= 2
            && let Some(body) = body_at(chars, key.as_str(), at)
            && let Some(text) = BodyText::of(chars, &body)
        {
            let caret = text.at(at.0, at.1);
            self.selection = Selection::Text(TextEditing {
                body,
                anchor: caret,
                caret,
                composing: None,
            });
            self.drag = Some(Drag::Select);
            return Some(Intent::Select(Some(key)));
        }
        self.drag = Some(Drag::Move {
            key: key.clone(),
            from: at,
        });
        if self.selection == Selection::Element(key.clone()) {
            return None;
        }
        self.selection = Selection::Element(key.clone());
        Some(Intent::Select(Some(key)))
    }

    /// The pointer held down moved to the slide point `at`: a text selection follows it.
    pub fn drag_to(&mut self, chars: &[SlideCharBox], at: (f64, f64)) {
        if let (Some(Drag::Select), Selection::Text(t)) = (&self.drag, &mut self.selection)
            && let Some(text) = BodyText::of(chars, &t.body)
        {
            t.place(text.at(at.0, at.1), true);
        }
    }

    /// The box the drag in progress would leave the element with, at the slide point `at`.
    #[must_use]
    pub fn dragged_box(&self, boxes: &[ElementBox], at: (f64, f64)) -> Option<(NodeKey, Rect)> {
        match self.drag.as_ref()? {
            Drag::Move { key, from } => {
                let r = box_of(boxes, key)?;
                let moved = Rect::new(r.x + at.0 - from.0, r.y + at.1 - from.1, r.width, r.height);
                Some((key.clone(), moved))
            }
            Drag::Resize {
                key,
                handle,
                rect,
                from,
            } => Some((
                key.clone(),
                handle.drag(*rect, at.0 - from.0, at.1 - from.1),
            )),
            Drag::Select => None,
        }
    }

    /// The pointer was released at the slide point `at`: a move or a resize that went
    /// anywhere is handed back.
    pub fn release(&mut self, at: (f64, f64)) -> Option<Intent> {
        match self.drag.take()? {
            Drag::Move { key, from } => {
                let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                (dx != 0.0 || dy != 0.0).then_some(Intent::Move { key, dx, dy })
            }
            Drag::Resize {
                key,
                handle,
                rect,
                from,
            } => {
                let resized = handle.drag(rect, at.0 - from.0, at.1 - from.1);
                (resized != rect).then_some(Intent::Resize { key, rect: resized })
            }
            Drag::Select => None,
        }
    }

    /// One input event while the canvas has the keyboard: keys move the caret, typed and
    /// committed text replaces the selection, an IME's preedit is handed back to be shown,
    /// and arrow keys nudge a selected element by one slide px.
    pub fn event(&mut self, chars: &[SlideCharBox], event: &Event) -> Option<Intent> {
        match &mut self.selection {
            Selection::None => None,
            Selection::Element(key) => match event {
                Event::Key {
                    key: k,
                    pressed: true,
                    ..
                } => {
                    let (dx, dy) = match k {
                        Key::ArrowLeft => (-1.0, 0.0),
                        Key::ArrowRight => (1.0, 0.0),
                        Key::ArrowUp => (0.0, -1.0),
                        Key::ArrowDown => (0.0, 1.0),
                        Key::Escape => {
                            self.selection = Selection::None;
                            return Some(Intent::Select(None));
                        }
                        _ => return None,
                    };
                    Some(Intent::Move {
                        key: key.clone(),
                        dx,
                        dy,
                    })
                }
                _ => None,
            },
            Selection::Text(t) => {
                let text = BodyText::of(chars, &t.body)?;
                if let Some(intent) = text_event(t, &text, event) {
                    return Some(intent);
                }
                let escape = matches!(
                    event,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    }
                );
                if escape && t.composing.is_none() {
                    let key = NodeKey::new(t.body.key.as_str()).ok()?;
                    self.selection = Selection::Element(key);
                }
                None
            }
        }
    }
}

/// What `event` does to the text being edited.
fn text_event(t: &mut TextEditing, text: &BodyText<'_>, event: &Event) -> Option<Intent> {
    match event {
        Event::Text(typed) | Event::Paste(typed) if !typed.is_empty() => {
            Some(replace(t, typed.clone()))
        }
        Event::Ime(ImeEvent::Preedit { text: composed, .. }) => {
            let range = t.target();
            let intent = Intent::Compose {
                body: t.body.clone(),
                range,
                text: composed.clone(),
            };
            if composed.is_empty() {
                t.composing = None;
                t.place(range.start, false);
            } else {
                let end = after(range.start, composed);
                t.composing = Some(TextRange::between(range.start, end));
                t.place(end, false);
            }
            Some(intent)
        }
        Event::Ime(ImeEvent::Commit(committed)) => Some(replace(t, committed.clone())),
        Event::Ime(ImeEvent::DeleteSurrounding {
            before_chars,
            after_chars,
        }) => {
            let mut start = t.caret;
            for _ in 0..*before_chars {
                start = text.step(start, false);
            }
            let mut end = t.caret;
            for _ in 0..*after_chars {
                end = text.step(end, true);
            }
            (start != end).then(|| {
                t.place(start, false);
                Intent::Replace {
                    body: t.body.clone(),
                    range: TextRange::between(start, end),
                    text: String::new(),
                }
            })
        }
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } if t.composing.is_none() => key_event(t, text, *key, *modifiers),
        _ => None,
    }
}

/// What a key pressed does to the text being edited.
fn key_event(
    t: &mut TextEditing,
    text: &BodyText<'_>,
    key: Key,
    modifiers: Modifiers,
) -> Option<Intent> {
    let shift = modifiers.shift;
    let moved = match key {
        Key::ArrowLeft | Key::ArrowRight if !shift && !t.range().is_empty() => {
            let range = t.range();
            Some(match key == Key::ArrowLeft {
                true => range.start,
                false => range.end,
            })
        }
        Key::ArrowLeft => Some(text.step(t.caret, false)),
        Key::ArrowRight => Some(text.step(t.caret, true)),
        Key::ArrowUp => Some(text.line_step(t.caret, false)),
        Key::ArrowDown => Some(text.line_step(t.caret, true)),
        Key::Home if modifiers.command => Some(text.start()),
        Key::End if modifiers.command => Some(text.end()),
        Key::Home => Some(text.line_start(t.caret)),
        Key::End => Some(text.line_end(t.caret)),
        Key::A if modifiers.command => {
            t.anchor = text.start();
            t.caret = text.end();
            return None;
        }
        _ => None,
    };
    if let Some(at) = moved {
        t.place(at, shift);
        return None;
    }
    match key {
        Key::Backspace | Key::Delete => {
            let mut range = t.range();
            if range.is_empty() {
                let other = text.step(t.caret, key == Key::Delete);
                range = TextRange::between(t.caret, other);
            }
            (!range.is_empty()).then(|| {
                t.place(range.start, false);
                Intent::Replace {
                    body: t.body.clone(),
                    range,
                    text: String::new(),
                }
            })
        }
        Key::Enter => Some(replace(t, "\n".to_string())),
        _ => None,
    }
}

/// Replaces what typed text replaces with `typed` and puts the caret after it.
fn replace(t: &mut TextEditing, typed: String) -> Intent {
    let range = t.target();
    t.composing = None;
    t.place(after(range.start, &typed), false);
    Intent::Replace {
        body: t.body.clone(),
        range,
        text: typed,
    }
}

/// The place after `text` inserted at `at`: a line break opens the next paragraph.
fn after(at: TextPos, text: &str) -> TextPos {
    text.chars().fold(at, |p, c| match c {
        '\n' => TextPos::new(p.paragraph + 1, 0),
        _ => TextPos::new(p.paragraph, p.offset + 1),
    })
}

/// The box of the element `key`.
fn box_of(boxes: &[ElementBox], key: &NodeKey) -> Option<Rect> {
    boxes.iter().find(|b| &b.key == key).and_then(|b| b.rect)
}

/// The body of the element `key` at the slide point `at`: its shape's words, or the table
/// cell whose characters hold the point, or else the cell with a character nearest it.
#[must_use]
pub fn body_at(chars: &[SlideCharBox], key: &str, at: (f64, f64)) -> Option<Body> {
    let mut best: Option<(&SlideCharBox, f64)> = None;
    for c in chars.iter().filter(|c| c.key == key) {
        let r = c.rect;
        let dx = (r.x - at.0).max(at.0 - r.right()).max(0.0);
        let dy = (r.y - at.1).max(at.1 - r.bottom()).max(0.0);
        let d = dx * dx + dy * dy;
        if best.is_none_or(|(_, held)| d < held) {
            best = Some((c, d));
        }
    }
    best.map(|(c, _)| Body {
        key: c.key.clone(),
        cell: c.cell,
    })
}

#[cfg(test)]
mod tests;
