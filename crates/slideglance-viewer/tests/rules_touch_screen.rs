//! A desktop window's input kind (viewer.md 「너비 등급과 터치 배치」 입력 종류): touch while a
//! finger is what the window is used with, the pointer again when a mouse moves.

use egui::{
    Context, Event, Modifiers, PointerButton, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase,
    pos2, vec2,
};
use slideglance_viewer::AppCore;
use slideglance_viewer::Viewer;

fn frame(ctx: &Context, viewer: &mut Viewer, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| viewer.show(ui));
    output.textures_delta.clear();
    viewer.follow_touch_events(ctx);
}

fn finger(phase: TouchPhase) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(1),
        phase,
        pos: pos2(300.0, 300.0),
        force: None,
    }
}

/// The window starts with the pointer; a finger on it makes the input touch (the widgets take
/// their touch sizes), a frame with no event leaves it, and a mouse that moves or presses with no
/// finger makes it the pointer again.
#[test]
fn a_finger_makes_the_input_touch_and_a_mouse_makes_it_the_pointer_again() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    frame(&ctx, &mut v, Vec::new());
    assert!(!v.touch_input());
    // A touch screen's press arrives with the pointer events egui-winit emulates from it.
    frame(
        &ctx,
        &mut v,
        vec![
            finger(TouchPhase::Start),
            Event::PointerMoved(pos2(300.0, 300.0)),
            Event::PointerButton {
                pos: pos2(300.0, 300.0),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert!(v.touch_input());
    frame(&ctx, &mut v, Vec::new());
    assert!(v.touch_input(), "a frame with no event leaves it");
    assert!(v.form().touch(), "the form of the next frame takes it");
    frame(&ctx, &mut v, vec![Event::PointerMoved(pos2(10.0, 10.0))]);
    assert!(!v.touch_input());
    frame(&ctx, &mut v, Vec::new());
    assert!(!v.form().touch());
}
