//! The slide show's tools bar, end to end through the viewer: it shows at the show's start and
//! when the pointer moves, never for a click that steps the show, stays while the pointer is
//! over it, and hides with the pointer once the pointer has rested (`show_tools`).

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

#[path = "../../slideglance-canvas/tests/common/mod.rs"]
mod common;

use egui::{
    Context, CursorIcon, Event, FullOutput, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2,
    vec2,
};
use slideglance_doc::ENTRY;
use slideglance_font::AppFonts;
use slideglance_panels::tokens::show::TOOLS_SHOWN;
use slideglance_viewer::AppCore;
use slideglance_viewer::refusal::RefusalCore;
use slideglance_viewer::{DESKTOP_READ_LIMITS, View, Viewer};
use typecore_package::deferred::PackageOrigin;

fn app() -> Arc<AppFonts> {
    common::app_fonts()
}

/// The viewer and its context with the canvas's test deck shown as a slide show, its first frame
/// drawn at time 0 with the pointer at the middle of the screen.
fn showing() -> (Context, Viewer) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let files = slideglance_doc::read_folder(&folder).expect("the deck reads");
    let package = slideglance_doc::export_pptx(&files, ENTRY, Some(&app())).expect("exported");
    let mut v = Viewer::default();
    v.open_pptx(
        PackageOrigin::Memory(package.into()),
        &DESKTOP_READ_LIMITS,
        Some(app()),
    );
    assert_eq!(v.message(), None);
    v.go_to(0);
    v.set_view(View::Show);
    let ctx = Context::default();
    frame(&ctx, &mut v, 0.0, vec![Event::PointerMoved(MIDDLE)]);
    (ctx, v)
}

const MIDDLE: Pos2 = pos2(640.0, 400.0);

fn frame(ctx: &Context, viewer: &mut Viewer, time: f64, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(time),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        viewer.logic_at(ui.ctx(), Instant::now());
        viewer.show(ui);
    });
    output.textures_delta.clear();
    output
}

/// Whether the bar shows: the pointer hides with it, and the bar's tools carry no text
/// without touch input.
fn tools_shown(output: &FullOutput) -> bool {
    output.platform_output.cursor_icon != CursorIcon::None
}

/// A click where the pointer stands: its press and release.
fn click(at: Pos2) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        })
        .to_vec()
}

#[test]
fn the_show_starts_with_the_bar_and_hides_it_with_the_pointer() {
    let (ctx, mut v) = showing();
    let out = frame(&ctx, &mut v, 0.5, Vec::new());
    assert!(tools_shown(&out), "the first entry shows the bar");
    let out = frame(&ctx, &mut v, TOOLS_SHOWN + 0.1, Vec::new());
    assert!(
        !tools_shown(&out),
        "the bar hides once the pointer has rested"
    );
    assert_eq!(out.platform_output.cursor_icon, CursorIcon::None);
}

#[test]
fn a_click_steps_the_show_without_the_bar() {
    let (ctx, mut v) = showing();
    let rested = TOOLS_SHOWN + 0.5;
    frame(&ctx, &mut v, rested, Vec::new());
    assert_eq!(v.showing(), Some(0));
    frame(&ctx, &mut v, rested + 0.1, click(MIDDLE));
    let out = frame(&ctx, &mut v, rested + 0.2, Vec::new());
    assert_eq!(v.showing(), Some(1), "the click stepped the show");
    assert!(!tools_shown(&out), "a click does not show the bar");
}

#[test]
fn a_pointer_move_shows_the_bar_and_hovering_keeps_it() {
    let (ctx, mut v) = showing();
    let rested = TOOLS_SHOWN + 0.5;
    frame(&ctx, &mut v, rested, Vec::new());
    let out = frame(
        &ctx,
        &mut v,
        rested + 0.1,
        vec![Event::PointerMoved(pos2(700.0, 420.0))],
    );
    assert!(tools_shown(&out), "a pointer move shows the bar");
    assert_ne!(out.platform_output.cursor_icon, CursorIcon::None);
    // Onto the bar at the screen's lower left, then resting there well past the idle time.
    let bar = pos2(60.0, 800.0 - 50.0);
    frame(&ctx, &mut v, rested + 0.2, vec![Event::PointerMoved(bar)]);
    let mut t = rested + 0.2;
    while t < rested + 3.0 * TOOLS_SHOWN {
        t += 1.0;
        let out = frame(&ctx, &mut v, t, Vec::new());
        assert!(tools_shown(&out), "the bar hid at {t} under the pointer");
    }
    frame(&ctx, &mut v, t, vec![Event::PointerMoved(MIDDLE)]);
    frame(&ctx, &mut v, t + 0.1, Vec::new());
    let out = frame(&ctx, &mut v, t + TOOLS_SHOWN + 0.2, Vec::new());
    assert!(
        !tools_shown(&out),
        "the bar hides once the pointer left it and rested"
    );
}
