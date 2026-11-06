//! A finger on a harness, as a browser on a touch screen reports it: the touch events and the
//! pointer events egui's web runner makes of them.

use egui::{Event, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};
use egui_kittest::Harness;

/// One finger pressing at `at` and lifting there.
pub fn tap<S>(h: &mut Harness<'static, S>, at: Pos2) {
    finger(h, at, TouchPhase::Start);
    // One frame between the press and the lift: a press held past the long press is no click.
    h.step();
    finger(h, at, TouchPhase::End);
    h.run();
}

/// One finger pressing at `at`, held past the long press time and lifting there: the harness's
/// own clock decides how many frames that takes.
pub fn long_press<S>(h: &mut Harness<'static, S>, at: Pos2) {
    finger(h, at, TouchPhase::Start);
    h.step();
    let started = h.ctx.input(|i| i.time);
    let mut frames = 0;
    while h.ctx.input(|i| i.time) - started < slideglance_look::tokens::touch::LONG_PRESS * 1.5 {
        h.step();
        frames += 1;
        assert!(frames < 600, "the harness clock never moved");
    }
    finger(h, at, TouchPhase::End);
    h.run();
}

/// The finger at `at` in `phase`.
pub fn finger<S>(h: &mut Harness<'static, S>, at: Pos2, phase: TouchPhase) {
    let events = &mut h.input_mut().events;
    events.push(Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(1),
        phase,
        pos: at,
        force: None,
    });
    events.push(Event::PointerMoved(at));
    match phase {
        TouchPhase::Start | TouchPhase::End => events.push(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: phase == TouchPhase::Start,
            modifiers: Modifiers::NONE,
        }),
        TouchPhase::Move | TouchPhase::Cancel => {}
    }
}
