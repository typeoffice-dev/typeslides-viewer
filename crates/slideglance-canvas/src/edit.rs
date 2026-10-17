//! Edit mode's state and the intents it hands back: which elements are selected, whose words
//! are being edited, and what a press, a drag or a key asks the owner of the deck to do.
//!
//! The canvas changes nothing of the deck. Every change is an [`Intent`] the caller turns into
//! an edit through the session, and the slide it draws next is the one the session built. The
//! element under a point is answered by `slideglance_render::boxes::element_at`, its box by
//! `element_boxes`.
//!
//! Two levels of element: a press takes the element most tightly around the point, which may
//! be a child of a group; Tab and ⇧Tab, ⌘A and a drag rectangle take the elements drawn on the
//! slide itself (an [`ElementBox`] whose `top` is its own key), in the order they are drawn,
//! as PowerPoint's Tab walks its stacking order and its rectangle takes whole shapes. A Tab
//! after a press on a child goes on from the element the child is drawn in.
//!
//! Editing words (caret, selection by position, IME composition) waits on the operations
//! `slideglance-text` is to answer them with; the canvas computes none of them. What edit
//! mode keeps of it is which element's words are being edited: Enter on the one element
//! selected, when it draws words, enters them, and Escape leaves them.

use egui::{Event, Key, Modifiers};
use slideglance_draw::{NodeKey, Rect};
use slideglance_render::boxes::{ElementBox, element_at};

pub use crate::handle::Handle;

/// What edit mode asks the owner of the deck to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// The elements now selected, in the order they were selected; empty for none.
    Select(Vec<NodeKey>),
    /// The element whose words are now being edited, or none.
    Text(Option<NodeKey>),
    /// Move the elements by `(dx, dy)` slide px, all in one edit.
    Move {
        keys: Vec<NodeKey>,
        dx: f64,
        dy: f64,
    },
    /// Give the element the box `rect`, in slide px.
    Resize { key: NodeKey, rect: Rect },
}

/// What a drag in progress does.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    /// Moves the elements, from where the press was (slide px).
    Move {
        keys: Vec<NodeKey>,
        from: (f64, f64),
    },
    /// Resizes the element's box by a handle.
    Resize {
        key: NodeKey,
        handle: Handle,
        rect: Rect,
        from: (f64, f64),
    },
    /// Draws a rectangle from where the press was; on release the elements drawn on the slide
    /// that lie wholly inside it are selected, after `kept` (the selection a ⇧ or ⌘ press
    /// kept).
    Marquee {
        from: (f64, f64),
        kept: Vec<NodeKey>,
    },
}

/// What a drag in progress would leave at the slide point the pointer is at.
#[derive(Clone, Debug, PartialEq)]
pub enum Dragged {
    /// The boxes the moved or resized elements would take, each with the box it has now.
    Boxes(Vec<(NodeKey, Rect, Rect)>),
    /// The rectangle being drawn.
    Marquee(Rect),
}

/// Edit mode's state: the elements selected, whose words are being edited, and the drag in
/// progress.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditState {
    /// The elements selected, in the order they were selected.
    pub selected: Vec<NodeKey>,
    /// The element whose words are being edited: always one of `selected`.
    pub editing: Option<NodeKey>,
    pub drag: Option<Drag>,
}

impl EditState {
    /// A press at the slide point `at`, with `modifiers` held. `handle` is the handle of the
    /// one element selected under the point.
    ///
    /// A press on a handle starts a resize. A ⇧ or ⌘ press on an element adds it to the
    /// selection or takes it out; on nothing it starts a rectangle that adds to the selection.
    /// A plain press on a selected element starts moving every selected element; on another
    /// element it selects that one alone and starts moving it; on nothing it clears the
    /// selection and starts a rectangle. A press inside the element whose words are being
    /// edited stays in them; any other press leaves them first.
    pub fn press(
        &mut self,
        boxes: &[ElementBox],
        at: (f64, f64),
        handle: Option<Handle>,
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        let hit = element_at(boxes, at.0, at.1).cloned();
        if let Some(editing) = &self.editing {
            if box_of(boxes, editing).is_some_and(|r| holds(r, at)) {
                return out;
            }
            self.editing = None;
            out.push(Intent::Text(None));
        }
        if let ([key], Some(handle)) = (self.selected.as_slice(), handle)
            && let Some(rect) = box_of(boxes, key)
        {
            self.drag = Some(Drag::Resize {
                key: key.clone(),
                handle,
                rect,
                from: at,
            });
            return out;
        }
        let toggle = modifiers.shift || modifiers.command;
        let before = self.selected.clone();
        match (hit, toggle) {
            (Some(key), true) => match self.selected.iter().position(|k| k == &key) {
                Some(i) => {
                    self.selected.remove(i);
                    self.drag = None;
                }
                None => {
                    self.selected.push(key);
                    self.drag = Some(Drag::Move {
                        keys: self.selected.clone(),
                        from: at,
                    });
                }
            },
            (None, true) => {
                self.drag = Some(Drag::Marquee {
                    from: at,
                    kept: self.selected.clone(),
                });
            }
            (Some(key), false) => {
                if !self.selected.contains(&key) {
                    self.selected = vec![key];
                }
                self.drag = Some(Drag::Move {
                    keys: self.selected.clone(),
                    from: at,
                });
            }
            (None, false) => {
                self.selected.clear();
                self.drag = Some(Drag::Marquee {
                    from: at,
                    kept: Vec::new(),
                });
            }
        }
        if self.selected != before {
            out.push(Intent::Select(self.selected.clone()));
        }
        out
    }

    /// What the drag in progress would leave at the slide point `at`.
    #[must_use]
    pub fn dragged(&self, boxes: &[ElementBox], at: (f64, f64)) -> Option<Dragged> {
        match self.drag.as_ref()? {
            Drag::Move { keys, from } => {
                let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                Some(Dragged::Boxes(
                    keys.iter()
                        .filter_map(|key| {
                            let r = box_of(boxes, key)?;
                            let moved = Rect::new(r.x + dx, r.y + dy, r.width, r.height);
                            Some((key.clone(), r, moved))
                        })
                        .collect(),
                ))
            }
            Drag::Resize {
                key,
                handle,
                rect,
                from,
            } => Some(Dragged::Boxes(vec![(
                key.clone(),
                *rect,
                handle.drag(*rect, at.0 - from.0, at.1 - from.1),
            )])),
            Drag::Marquee { from, .. } => Some(Dragged::Marquee(spanned(*from, at))),
        }
    }

    /// The pointer was released at the slide point `at`: a move or a resize that went
    /// anywhere is handed back, and a rectangle selects what lies wholly inside it.
    pub fn release(&mut self, boxes: &[ElementBox], at: (f64, f64)) -> Option<Intent> {
        match self.drag.take()? {
            Drag::Move { keys, from } => {
                let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                (dx != 0.0 || dy != 0.0).then_some(Intent::Move { keys, dx, dy })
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
            Drag::Marquee { from, kept } => {
                let area = spanned(from, at);
                if area.width == 0.0 && area.height == 0.0 {
                    return None;
                }
                let mut selected = kept;
                for b in top_level(boxes) {
                    if let Some(r) = b.rect
                        && within(r, area)
                        && !selected.contains(&b.key)
                    {
                        selected.push(b.key.clone());
                    }
                }
                if selected == self.selected {
                    return None;
                }
                self.selected = selected;
                Some(Intent::Select(self.selected.clone()))
            }
        }
    }

    /// One key event while the canvas has the keyboard. `holds_text` answers whether an
    /// element draws words.
    ///
    /// Outside words: an arrow key nudges the selected elements by one slide px, Tab and ⇧Tab
    /// select the next and the previous element drawn on the slide (wrapping), ⌘A selects
    /// every element drawn on the slide, Enter enters the words of the one element selected,
    /// and Escape clears the selection. Inside words, Escape leaves them and keeps the
    /// element selected; every other key is the words' (T8.10c), and edit mode takes none.
    pub fn event(
        &mut self,
        event: &Event,
        boxes: &[ElementBox],
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Option<Intent> {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return None;
        };
        if self.editing.is_some() {
            if *key != Key::Escape {
                return None;
            }
            self.editing = None;
            return Some(Intent::Text(None));
        }
        match key {
            Key::Escape => {
                self.drag = None;
                if self.selected.is_empty() {
                    return None;
                }
                self.selected.clear();
                Some(Intent::Select(Vec::new()))
            }
            Key::Tab => {
                let order: Vec<&NodeKey> = top_level(boxes)
                    .filter(|b| b.rect.is_some())
                    .map(|b| &b.key)
                    .collect();
                let n = order.len();
                if n == 0 {
                    return None;
                }
                let current = self.selected.last().and_then(|key| {
                    let top = boxes.iter().find(|b| &b.key == key).map(|b| &b.top);
                    order.iter().position(|k| Some(*k) == top)
                });
                let next = match (current, modifiers.shift) {
                    (None, false) => 0,
                    (None, true) => n - 1,
                    (Some(i), false) => (i + 1) % n,
                    (Some(i), true) => (i + n - 1) % n,
                };
                self.select(vec![order[next].clone()])
            }
            Key::A if modifiers.command => self.select(
                top_level(boxes)
                    .filter(|b| b.rect.is_some())
                    .map(|b| b.key.clone())
                    .collect(),
            ),
            Key::Enter => match self.selected.as_slice() {
                [key] if holds_text(key) => {
                    self.editing = Some(key.clone());
                    Some(Intent::Text(Some(key.clone())))
                }
                _ => None,
            },
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                if self.selected.is_empty() {
                    return None;
                }
                let (dx, dy) = match key {
                    Key::ArrowLeft => (-1.0, 0.0),
                    Key::ArrowRight => (1.0, 0.0),
                    Key::ArrowUp => (0.0, -1.0),
                    _ => (0.0, 1.0),
                };
                Some(Intent::Move {
                    keys: self.selected.clone(),
                    dx,
                    dy,
                })
            }
            _ => None,
        }
    }

    /// Selects `keys`, handing back the intent when that changes the selection.
    fn select(&mut self, keys: Vec<NodeKey>) -> Option<Intent> {
        if keys == self.selected {
            return None;
        }
        self.selected = keys;
        Some(Intent::Select(self.selected.clone()))
    }
}

/// The box of the element `key`.
pub(crate) fn box_of(boxes: &[ElementBox], key: &NodeKey) -> Option<Rect> {
    boxes.iter().find(|b| &b.key == key).and_then(|b| b.rect)
}

/// The elements drawn on the slide itself, in drawing order.
pub(crate) fn top_level(boxes: &[ElementBox]) -> impl Iterator<Item = &ElementBox> {
    boxes.iter().filter(|b| b.key == b.top)
}

/// The rectangle with corners `a` and `b`.
fn spanned(a: (f64, f64), b: (f64, f64)) -> Rect {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}

/// Whether `r` lies wholly inside `area`.
fn within(r: Rect, area: Rect) -> bool {
    r.x >= area.x && r.y >= area.y && r.right() <= area.right() && r.bottom() <= area.bottom()
}

/// Whether `r` holds the point `at`, edges included.
fn holds(r: Rect, at: (f64, f64)) -> bool {
    at.0 >= r.x && at.0 <= r.right() && at.1 >= r.y && at.1 <= r.bottom()
}

#[cfg(test)]
mod tests;
