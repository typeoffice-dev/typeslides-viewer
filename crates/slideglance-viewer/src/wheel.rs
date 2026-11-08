//! A scroll gesture's end held back until the frame after its moves.
//!
//! egui's wheel state discards the scroll it has not yet applied when a gesture ends
//! (`TouchPhase::End`). A window that draws slowly receives a trackpad gesture's moves and its end
//! in one frame, so the moves are discarded before any scroll area reads them and the gesture
//! scrolls nothing. [`WheelEnds`] takes the end out of the frame that holds the moves and gives
//! it to the next frame, which the moves have already been drawn in.

use std::collections::HashMap;

use egui::{Context, Event, RawInput, TouchPhase, ViewportId};

/// The ends of scroll gestures held back, by the window (viewport) they were meant for.
#[derive(Default)]
pub struct WheelEnds {
    held: HashMap<ViewportId, Vec<Event>>,
}

impl WheelEnds {
    /// Changes the events of one frame of the window `raw` belongs to: what an earlier frame
    /// held comes first; an end that follows a move of the same frame is held until the next
    /// frame, with every wheel event after it, so the order of the events stays; the next frame
    /// is asked for.
    pub fn apply(&mut self, ctx: &Context, raw: &mut RawInput) {
        let held = self.held.entry(raw.viewport_id).or_default();
        let mut events = std::mem::take(held);
        let mut moved = false;
        let mut holding = false;
        for event in std::mem::take(&mut raw.events) {
            let Event::MouseWheel { phase, .. } = &event else {
                events.push(event);
                continue;
            };
            if holding {
                held.push(event);
                continue;
            }
            match phase {
                TouchPhase::Move => moved = true,
                TouchPhase::End | TouchPhase::Cancel if moved => {
                    holding = true;
                    held.push(event);
                    continue;
                }
                _ => {}
            }
            events.push(event);
        }
        raw.events = events;
        if !held.is_empty() {
            ctx.request_repaint_of(raw.viewport_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, Rect, vec2};

    use super::*;

    fn wheel(phase: TouchPhase, dy: f32) -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, dy),
            phase,
            source: MouseWheelSource::Trackpad,
            modifiers: Modifiers::NONE,
        }
    }

    /// What a scroll area reads in each frame (egui's `smooth_scroll_delta`) when the frames
    /// `frames` of events reach an egui context, through [`WheelEnds`] or as they are.
    fn scroll_read(frames: &[Vec<Event>], hold: bool) -> Vec<f32> {
        let ctx = Context::default();
        let mut ends = WheelEnds::default();
        let mut read = Vec::new();
        for (n, events) in frames.iter().enumerate() {
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                time: Some(n as f64 * 0.2),
                events: events.clone(),
                ..RawInput::default()
            };
            if hold {
                ends.apply(&ctx, &mut raw);
            }
            let mut output = ctx.run_ui(raw, |_| {});
            output.textures_delta.clear();
            read.push(ctx.input(|i| i.smooth_scroll_delta.y));
        }
        read
    }

    /// A trackpad gesture on a slow frame: its start in one frame, its moves and its end in the next.
    fn gesture() -> Vec<Vec<Event>> {
        vec![
            vec![wheel(TouchPhase::Start, -40.0)],
            vec![wheel(TouchPhase::Move, -400.0), wheel(TouchPhase::End, 0.0)],
            vec![],
            vec![],
        ]
    }

    #[test]
    fn egui_discards_moves_that_share_a_frame_with_their_end() {
        assert_eq!(scroll_read(&gesture(), false), [0.0; 4]);
    }

    #[test]
    fn the_end_held_a_frame_leaves_the_moves_to_the_scroll_areas() {
        let read = scroll_read(&gesture(), true);
        assert_eq!(
            read[1], -400.0,
            "the frame of the moves reads them: {read:?}"
        );
    }

    #[test]
    fn events_keep_their_order_and_a_lone_end_passes() {
        let ctx = Context::default();
        let mut ends = WheelEnds::default();
        let mut raw = RawInput {
            events: vec![wheel(TouchPhase::Start, 0.0), wheel(TouchPhase::End, 0.0)],
            ..RawInput::default()
        };
        ends.apply(&ctx, &mut raw);
        assert_eq!(
            raw.events.len(),
            2,
            "an end with no move before it is not held"
        );
        let mut raw = RawInput {
            events: vec![
                wheel(TouchPhase::Move, -5.0),
                wheel(TouchPhase::End, 0.0),
                wheel(TouchPhase::Start, 0.0),
            ],
            ..RawInput::default()
        };
        ends.apply(&ctx, &mut raw);
        assert_eq!(raw.events.len(), 1, "the end and the start after it wait");
        let mut next = RawInput::default();
        ends.apply(&ctx, &mut next);
        assert!(matches!(
            next.events.as_slice(),
            [
                Event::MouseWheel {
                    phase: TouchPhase::End,
                    ..
                },
                Event::MouseWheel {
                    phase: TouchPhase::Start,
                    ..
                }
            ]
        ));
    }
}
