//! The pointer events of one frame, read the way they arrived. A frame can carry a press and
//! the moves after it (a loaded machine hands several events over as one frame), so the
//! position of a press is the one its event carried, never the position the pointer has by
//! the time the frame is drawn.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Response, Ui};

/// One pointer event of a frame with the position it carried.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pointed {
    /// A button went down at `at`.
    Press {
        button: PointerButton,
        modifiers: Modifiers,
        at: Pos2,
    },
    /// The pointer moved to `at`.
    Move(Pos2),
    /// The primary button went up at `at`.
    Release(Pos2),
}

impl Pointed {
    /// The pointer events of this frame, in the order they arrived. Events that carry no
    /// position (the pointer leaving) and the other buttons' releases are left out.
    pub(crate) fn of_frame(ui: &Ui) -> Vec<Self> {
        ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match *e {
                    Event::PointerMoved(at) => Some(Self::Move(at)),
                    Event::PointerButton {
                        pos,
                        button,
                        pressed: true,
                        modifiers,
                    } => Some(Self::Press {
                        button,
                        modifiers,
                        at: pos,
                    }),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        ..
                    } => Some(Self::Release(pos)),
                    _ => None,
                })
                .collect()
        })
    }
}

/// Whether a press at `at` landed on the canvas of `response` drawn in `rect`: inside it with
/// no other layer above it there, and, where the pointer still stands, with no widget of the
/// same layer above it either (the response's own hit test, which sees only the pointer's
/// latest position).
pub(crate) fn lands(ui: &Ui, response: &Response, rect: Rect, at: Pos2) -> bool {
    rect.contains(at)
        && ui
            .ctx()
            .layer_id_at(at)
            .is_none_or(|layer| layer == response.layer_id)
        && (ui.input(|i| i.pointer.latest_pos()) != Some(at) || response.hovered())
}
