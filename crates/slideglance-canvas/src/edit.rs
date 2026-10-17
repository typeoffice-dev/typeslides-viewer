//! Edit mode's state and the intents it hands back: which element is selected, and what a
//! press, a drag or a key asks the owner of the deck to do with it.
//!
//! The canvas changes nothing of the deck. Every change is an [`Intent`] the caller turns into
//! an edit through the session, and the slide it draws next is the one the session built. The
//! element under a point is answered by `slideglance_render::boxes::element_at`, its box by
//! `element_boxes`. Editing words (caret, selection by position, IME composition) waits on
//! the operations `slideglance-text` is to answer them with; the canvas computes none of them.

use egui::{Event, Key};
use slideglance_draw::{NodeKey, Rect};
use slideglance_render::boxes::{ElementBox, element_at};

pub use crate::handle::Handle;

/// What edit mode asks the owner of the deck to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// The element now selected, or none.
    Select(Option<NodeKey>),
    /// Move the element by `(dx, dy)` slide px.
    Move { key: NodeKey, dx: f64, dy: f64 },
    /// Give the element the box `rect`, in slide px.
    Resize { key: NodeKey, rect: Rect },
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
}

/// Edit mode's state: the element selected and the drag in progress.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditState {
    pub selected: Option<NodeKey>,
    pub drag: Option<Drag>,
}

impl EditState {
    /// A press at the slide point `at`. `handle` is the handle of the selected element under
    /// the point. A press on a handle starts a resize; any other press selects the element
    /// under the point, or nothing, and starts moving it.
    pub fn press(
        &mut self,
        boxes: &[ElementBox],
        at: (f64, f64),
        handle: Option<Handle>,
    ) -> Option<Intent> {
        if let (Some(key), Some(handle)) = (&self.selected, handle)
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
        self.drag = hit.clone().map(|key| Drag::Move { key, from: at });
        if self.selected == hit {
            return None;
        }
        self.selected = hit.clone();
        Some(Intent::Select(hit))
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
        }
    }

    /// One key event while the canvas has the keyboard: an arrow key nudges the selected
    /// element by one slide px, Escape clears the selection.
    pub fn event(&mut self, event: &Event) -> Option<Intent> {
        let Event::Key {
            key, pressed: true, ..
        } = event
        else {
            return None;
        };
        let selected = self.selected.clone()?;
        let (dx, dy) = match key {
            Key::ArrowLeft => (-1.0, 0.0),
            Key::ArrowRight => (1.0, 0.0),
            Key::ArrowUp => (0.0, -1.0),
            Key::ArrowDown => (0.0, 1.0),
            Key::Escape => {
                self.selected = None;
                self.drag = None;
                return Some(Intent::Select(None));
            }
            _ => return None,
        };
        Some(Intent::Move {
            key: selected,
            dx,
            dy,
        })
    }
}

/// The box of the element `key`.
fn box_of(boxes: &[ElementBox], key: &NodeKey) -> Option<Rect> {
    boxes.iter().find(|b| &b.key == key).and_then(|b| b.rect)
}

#[cfg(test)]
mod tests;
