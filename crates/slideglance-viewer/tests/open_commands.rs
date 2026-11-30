//! 「열기」 through the command table: it runs only while the app answers it, and then asks
//! the app for its open dialog from ⌘O and from `Viewer::run`, not over a page and not in a
//! show; 「최근 사용한 파일 열기」 stays disabled.

use egui::{Context, Event, Key, Modifiers, RawInput, Rect, pos2, vec2};
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::{View, Viewer};
use typecore_commands::CoreCommand;

fn press_cmd(ctx: &Context, v: &mut Viewer, key: Key) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        events: vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            // ⌘ on macOS is Ctrl on the platform a test context reports.
            modifiers: Modifiers {
                ctrl: true,
                command: true,
                ..Modifiers::NONE
            },
        }],
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| v.show(ui));
    output.textures_delta.clear();
}

#[test]
fn open_runs_only_while_the_app_answers_it() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    assert!(!v.enabled(Command::Core(CoreCommand::Open)));
    press_cmd(&ctx, &mut v, Key::O);
    assert!(!v.run(&ctx, Command::Core(CoreCommand::Open)));
    assert!(!v.take_open_request(), "no app to answer it");

    v.answer_open();
    assert!(v.enabled(Command::Core(CoreCommand::Open)));
    press_cmd(&ctx, &mut v, Key::O);
    assert!(v.take_open_request(), "⌘O");
    assert!(
        v.run(&ctx, Command::Core(CoreCommand::Open)),
        "the menu bar's way in"
    );
    assert!(v.take_open_request());
    assert!(!v.take_open_request(), "asked once");

    v.set_view(View::Show);
    assert!(
        !v.run(&ctx, Command::Core(CoreCommand::Open)),
        "not during a show"
    );
    v.set_view(View::Normal);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::Shortcuts)));
    press_cmd(&ctx, &mut v, Key::O);
    assert!(!v.take_open_request(), "not over a page");

    assert!(!v.enabled(Command::Core(CoreCommand::OpenRecent)));
    assert!(!v.run(&ctx, Command::Core(CoreCommand::OpenRecent)));
}
