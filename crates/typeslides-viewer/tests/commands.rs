//! The command table over the canvas's test deck (three slides, the third hidden from the
//! show): every command with a chord runs from the keyboard, a disabled command does nothing
//! from its chord or the menu's way in through `Viewer::run` (its button: `screens.rs`), every
//! entry point runs a command through `Viewer::run`, the shortcuts page lists exactly the
//! table, and the table's text is in every language.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::common;
use crate::drawn;
use crate::typecore;

use drawn::texts;
use egui::os::OperatingSystem;
use egui::{
    Context, Event, FullOutput, Id, Key, Modifiers, MouseWheelSource, MouseWheelUnit,
    PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase, ViewportCommand, pos2,
    vec2,
};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::export::ExportStage;
use typecore_app::hooks::AppHooks;
use typecore_app::hosts::{HostsCore, ViewerDialog};
use typecore_app::refusal::RefusalCore;
use typecore_app::settings::Section;
use typecore_app::windows::WindowRequest;
use typecore_canvas::Zoom;
use typecore_commands::CoreCommand;
use typecore_commands::{Chord, Input, MenuRow};
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_session::Session;
use typeslides_doc::ENTRY;
use typeslides_session::SlidesSession;
use typeslides_viewer::View;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::{
    COMMANDS, Command, MENU_BAR, Need, Notation, PRESENTER_TOP, STATUS_BAR, Slot, TOOLBAR,
    TOOLBAR_PHONE, TOOLBAR_PHONE_WIDE, chord_text, commands, sheet, sheet_for, shortcut_text,
    system_label,
};
use typeslides_viewer::commands::{ViewerCommand, ViewerCommandSpec, ViewerCommands};
use typeslides_viewer::resources;

fn deck_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck")
}

fn app() -> Arc<AppFonts> {
    common::app_fonts()
}

fn viewer() -> Viewer {
    let files = typeslides_doc::read_folder(&deck_folder()).unwrap();
    Viewer::new(Session::view_files(files, ENTRY, Some(app())))
}

const VIEWS: [View; 5] = [
    View::Normal,
    View::Sorter,
    View::Reading,
    View::Show,
    View::Presenter,
];

fn frame_with(ctx: &Context, viewer: &mut Viewer, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| viewer.show(ui));
    output.textures_delta.clear();
    output
}

fn frame(ctx: &Context, viewer: &mut Viewer) -> FullOutput {
    frame_with(ctx, viewer, Vec::new())
}

/// Frames until the canvas's drawing threads drew every picture the frames ask for.
fn until_drawn(ctx: &Context, viewer: &mut Viewer) {
    let end = Instant::now() + Duration::from_secs(120);
    frame(ctx, viewer);
    // The frame after the slide shown lands asks for the slides next to it.
    while viewer.canvas().cache().ahead_count() != (0, 0) || {
        frame(ctx, viewer);
        viewer.canvas().cache().ahead_count() != (0, 0)
    } {
        assert!(Instant::now() < end, "the slides were never drawn");
        sleep(Duration::from_millis(5));
        frame(ctx, viewer);
    }
}

/// The modifiers a chord is held with on the platform `ctx` runs on.
fn modifiers(ctx: &Context, chord: &Chord) -> Modifiers {
    let mac = ctx.os() == OperatingSystem::Mac;
    Modifiers {
        alt: chord.alt,
        shift: chord.shift,
        ctrl: chord.command && !mac,
        mac_cmd: chord.command && mac,
        command: chord.command,
    }
}

fn press(ctx: &Context, viewer: &mut Viewer, chord: &Chord) -> FullOutput {
    let event = Event::Key {
        key: chord.key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: modifiers(ctx, chord),
    };
    frame_with(ctx, viewer, vec![event])
}

fn click(ctx: &Context, viewer: &mut Viewer) -> FullOutput {
    click_at(ctx, viewer, pos2(640.0, 400.0))
}

fn click_at(ctx: &Context, viewer: &mut Viewer, at: Pos2) -> FullOutput {
    let events = [true, false]
        .map(|pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        })
        .to_vec();
    frame_with(
        ctx,
        viewer,
        [vec![Event::PointerMoved(at)], events].concat(),
    )
}

fn viewport(output: &FullOutput) -> Vec<ViewportCommand> {
    output
        .viewport_output
        .values()
        .flat_map(|v| v.commands.iter().cloned())
        .collect()
}

/// What the viewer shows and holds, to compare before and after a command that must do
/// nothing.
#[derive(Debug, PartialEq)]
struct Seen {
    view: View,
    slide: usize,
    showing: Option<usize>,
    zoom: Zoom,
    hits: usize,
    hit: Option<usize>,
    page: Option<Page>,
}

fn seen(v: &Viewer) -> Seen {
    Seen {
        view: v.view(),
        slide: v.slide(),
        showing: v.showing(),
        zoom: v.canvas().zoom,
        hits: v.hits().0.len(),
        hit: v.hits().1,
        page: v.page(),
    }
}

#[test]
fn the_table_is_in_command_order_and_its_identifiers_find_their_commands() {
    let mut ids = BTreeSet::new();
    for (i, spec) in COMMANDS.iter().enumerate() {
        assert_eq!(spec.command.spec().id, COMMANDS[i].id, "{:?}", spec.command);
        assert_eq!(spec.command.spec().command, spec.command);
        assert!(ids.insert(spec.id), "{} twice", spec.id);
        assert_eq!(Command::from_id(spec.id), Some(spec.command));
    }
    assert_eq!(Command::from_id("nothing"), None);
}

/// Sets the viewer up so `command` is enabled.
fn enable(ctx: &Context, v: &mut Viewer, command: Command) {
    frame(ctx, v);
    match command {
        Command::Core(CoreCommand::NextResult) | Command::Core(CoreCommand::PreviousResult) => {
            v.search("e");
            assert!(v.hits().0.len() >= 3, "{:?}", v.hits().0.len());
            v.next_hit(true);
        }
        Command::Product(ViewerCommand::Normal) => v.set_view(View::Sorter),
        // The app answers 「열기」, as the web page does with its folder picker.
        Command::Core(CoreCommand::Open) => v.answer_open(),
        // The desktop app opens windows and has two open.
        Command::Core(CoreCommand::NextWindow) => {
            v.answer_windows();
            v.set_window_count(2);
        }
        Command::Core(CoreCommand::ZoomIn)
        | Command::Core(CoreCommand::ZoomOut)
        | Command::Core(CoreCommand::ZoomFit) => {
            assert!(v.run(ctx, Command::Core(CoreCommand::ZoomIn)));
        }
        Command::Product(ViewerCommand::PreviousSlide)
        | Command::Product(ViewerCommand::FirstSlide) => v.go_to(2),
        Command::Product(ViewerCommand::FromStart)
        | Command::Product(ViewerCommand::FromCurrent) => v.go_to(1),
        Command::Product(ViewerCommand::Next) | Command::Product(ViewerCommand::EndShow) => {
            v.go_to(0);
            v.set_view(View::Show);
        }
        Command::Product(ViewerCommand::Previous) => {
            v.go_to(1);
            v.set_view(View::Show);
        }
        Command::Product(ViewerCommand::GoToNumber)
        | Command::Product(ViewerCommand::AllSlides)
        | Command::Product(ViewerCommand::BlackScreen)
        | Command::Product(ViewerCommand::WhiteScreen)
        | Command::Product(ViewerCommand::Pen)
        | Command::Product(ViewerCommand::Highlighter)
        | Command::Product(ViewerCommand::Eraser)
        | Command::Product(ViewerCommand::Laser)
        | Command::Product(ViewerCommand::SlideZoom)
        | Command::Product(ViewerCommand::MoreOptions)
        | Command::Product(ViewerCommand::InkSelect)
        | Command::Product(ViewerCommand::StraightLine)
        | Command::Product(ViewerCommand::ShapeRecognition)
        | Command::Product(ViewerCommand::Pencil)
        | Command::Product(ViewerCommand::InkBar)
        | Command::Product(ViewerCommand::Ruler)
        | Command::Product(ViewerCommand::ToolsBar) => {
            v.go_to(0);
            v.set_view(View::Show);
        }
        // The ruler on the slide of the show, to turn.
        Command::Product(ViewerCommand::RulerTurnLeft)
        | Command::Product(ViewerCommand::RulerTurnRight) => {
            v.go_to(0);
            v.set_view(View::Show);
            until_drawn(ctx, v);
            assert!(v.run(ctx, Command::Product(ViewerCommand::Ruler)));
        }
        // A stroke drawn with the pen and undone or not; picked with 「잉크 선택」 to delete it.
        Command::Product(ViewerCommand::UndoInk)
        | Command::Product(ViewerCommand::RedoInk)
        | Command::Product(ViewerCommand::DeleteInk) => {
            v.go_to(0);
            v.set_view(View::Show);
            until_drawn(ctx, v);
            assert!(v.run(ctx, Command::Product(ViewerCommand::Pen)));
            frame(ctx, v);
            draw_stroke(ctx, v);
            match command {
                Command::Product(ViewerCommand::RedoInk) => {
                    assert!(v.run(ctx, Command::Product(ViewerCommand::UndoInk)))
                }
                Command::Product(ViewerCommand::DeleteInk) => {
                    assert!(v.run(ctx, Command::Product(ViewerCommand::InkSelect)));
                    frame(ctx, v);
                    click_at(ctx, v, pos2(500.0, 310.0));
                }
                _ => {}
            }
        }
        Command::Product(ViewerCommand::PenOff) => {
            v.go_to(0);
            v.set_view(View::Show);
            frame(ctx, v);
            assert!(v.run(ctx, Command::Product(ViewerCommand::Pen)));
        }
        // A stroke drawn with the pen across the slide's middle.
        Command::Product(ViewerCommand::ClearInk) => {
            v.go_to(0);
            v.set_view(View::Show);
            until_drawn(ctx, v);
            assert!(v.run(ctx, Command::Product(ViewerCommand::Pen)));
            frame(ctx, v);
            draw_stroke(ctx, v);
        }
        _ => {}
    }
    frame(ctx, v);
    assert!(v.enabled(command), "{command:?}");
}

/// A drag across the middle of the screen, a pointer's press, moves and release in frames.
fn draw_stroke(ctx: &Context, v: &mut Viewer) {
    let (from, to) = (pos2(400.0, 300.0), pos2(600.0, 320.0));
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame_with(ctx, v, vec![Event::PointerMoved(from)]);
    frame_with(ctx, v, vec![button(from, true)]);
    for i in 1..=4 {
        let at = from + (to - from) * (i as f32 / 4.0);
        frame_with(ctx, v, vec![Event::PointerMoved(at)]);
    }
    frame_with(ctx, v, vec![button(to, false)]);
    frame(ctx, v);
}

/// Whether what `command` does is what the viewer shows after it ran from `before`.
fn ran(v: &mut Viewer, command: Command, before: &Seen, out: &FullOutput, ctx: &Context) {
    let after = seen(v);
    let hits = before.hits;
    match command {
        // No app takes the export's system part here: the browser's download dialog opens.
        Command::Core(CoreCommand::ExportPdf) => {
            assert_eq!(v.pdf_export_stage(), ExportStage::Dialog)
        }
        Command::Core(CoreCommand::Print) => {
            let dialog = v.app().hosts().dialogs.current();
            assert!(matches!(dialog, Some(ViewerDialog::Product)));
        }
        Command::Core(CoreCommand::Open) => assert!(v.take_open_request()),
        Command::Core(CoreCommand::Find) => assert!(ctx.memory(|m| m.focused()).is_some()),
        Command::Core(CoreCommand::NextResult) => {
            assert_eq!(after.hit, before.hit.map(|i| (i + 1) % hits))
        }
        Command::Core(CoreCommand::PreviousResult) => {
            assert_eq!(after.hit, before.hit.map(|i| (i + hits - 1) % hits));
        }
        Command::Product(ViewerCommand::Shortcuts) => assert_eq!(after.page, Some(Page::Shortcuts)),
        Command::Core(CoreCommand::Options) => {
            assert_eq!(after.page, Some(Page::Settings(Section::General)));
        }
        Command::Core(CoreCommand::About) => {
            assert_eq!(after.page, Some(Page::Settings(Section::About)))
        }
        Command::Core(CoreCommand::Close) => {
            assert!(viewport(out).contains(&ViewportCommand::Close))
        }
        Command::Core(CoreCommand::NextWindow) => {
            assert_eq!(v.take_window_requests(), [WindowRequest::NextWindow]);
        }
        Command::Product(ViewerCommand::Normal) => assert_eq!(after.view, View::Normal),
        Command::Product(ViewerCommand::Sorter) => assert_eq!(after.view, View::Sorter),
        Command::Product(ViewerCommand::Reading) => assert_eq!(after.view, View::Reading),
        Command::Core(CoreCommand::ZoomIn) | Command::Core(CoreCommand::ZoomOut) => {
            let (Zoom::Scale(from), Zoom::Scale(to)) = (before.zoom, after.zoom) else {
                panic!("{:?} to {:?}", before.zoom, after.zoom);
            };
            assert_eq!(
                command == Command::Core(CoreCommand::ZoomIn),
                to > from,
                "{command:?} {from} to {to}"
            );
            assert_ne!(to, from);
        }
        Command::Core(CoreCommand::ZoomFit) => assert_eq!(after.zoom, Zoom::Fit),
        Command::Product(ViewerCommand::NextSlide) => assert_eq!(after.slide, before.slide + 1),
        Command::Product(ViewerCommand::PreviousSlide) => assert_eq!(after.slide, before.slide - 1),
        Command::Product(ViewerCommand::FirstSlide) => assert_eq!(after.slide, 0),
        Command::Product(ViewerCommand::LastSlide) => assert_eq!(after.slide, 2),
        Command::Product(ViewerCommand::FromStart) => {
            assert_eq!((after.view, after.showing), (View::Show, Some(0)))
        }
        Command::Product(ViewerCommand::FromCurrent) => {
            assert_eq!((after.view, after.showing), (View::Show, Some(1)))
        }
        Command::Product(ViewerCommand::Presenter) => assert_eq!(after.view, View::Presenter),
        Command::Product(ViewerCommand::Next) => assert_eq!(after.showing, Some(1)),
        Command::Product(ViewerCommand::Previous) => assert_eq!(after.showing, Some(0)),
        Command::Product(ViewerCommand::EndShow) => assert_eq!(after.view, View::Normal),
        Command::Product(ViewerCommand::GoToNumber) => assert_eq!(after.showing, Some(2)),
        Command::Product(ViewerCommand::AllSlides)
        | Command::Product(ViewerCommand::BlackScreen)
        | Command::Product(ViewerCommand::WhiteScreen)
        | Command::Product(ViewerCommand::Pen)
        | Command::Product(ViewerCommand::Highlighter)
        | Command::Product(ViewerCommand::Eraser)
        | Command::Product(ViewerCommand::Laser)
        | Command::Product(ViewerCommand::SlideZoom) => {
            assert!(v.checked(command), "{command:?} is on")
        }
        Command::Product(ViewerCommand::PenOff) => {
            assert!(!v.checked(Command::Product(ViewerCommand::Pen)))
        }
        Command::Product(ViewerCommand::ClearInk)
        | Command::Product(ViewerCommand::DeleteInk)
        | Command::Product(ViewerCommand::UndoInk) => {
            assert!(
                !v.enabled(Command::Product(ViewerCommand::ClearInk)),
                "the ink went"
            );
        }
        Command::Product(ViewerCommand::RedoInk) => assert!(
            v.enabled(Command::Product(ViewerCommand::ClearInk)),
            "the ink is back"
        ),
        Command::Product(ViewerCommand::InkBar) | Command::Product(ViewerCommand::ToolsBar) => {
            assert!(!v.checked(command), "{command:?} closed")
        }
        Command::Product(ViewerCommand::Ruler) => assert!(v.checked(command), "the ruler is on"),
        Command::Product(ViewerCommand::RulerTurnLeft)
        | Command::Product(ViewerCommand::RulerTurnRight) => {
            assert!(
                v.checked(Command::Product(ViewerCommand::Ruler)),
                "the ruler is still on"
            );
        }
        Command::Product(ViewerCommand::ViewBar) | Command::Product(ViewerCommand::Pencil) => {
            assert!(v.checked(command), "{command:?} is on")
        }
        other => panic!("{other:?} ran"),
    }
}

/// Every chord of every command the viewer carries runs it from the keyboard, with the
/// effect the command has; every chord of a command it does not carry runs nothing in any
/// view.
#[test]
fn every_command_runs_from_each_of_its_keys() {
    for spec in commands() {
        for input in spec.inputs {
            let ctx = Context::default();
            let mut v = viewer();
            match (spec.product.when.needs, input) {
                (Need::Absent, Input::Chord(chord)) => {
                    for view in VIEWS {
                        v.set_view(view);
                        frame(&ctx, &mut v);
                        let before = seen(&v);
                        press(&ctx, &mut v, chord);
                        assert_eq!(seen(&v), before, "{:?} in {view:?}", spec.command);
                    }
                }
                (Need::Absent, _) => {
                    for view in VIEWS {
                        v.set_view(view);
                        assert!(!v.enabled(spec.command), "{:?}", spec.command);
                    }
                }
                // Media playing needs a deck with media: tests/media.rs runs each media command
                // from its keys.
                (Need::Media, _) => {}
                // A package opened from memory is exported from its key in
                // `export_pptx_runs_from_its_key_in_a_presentation_opened_from_memory`.
                (Need::Package, _) => {}
                // In a show Backspace is 「이전」: the normal view's Backspace deleting picked ink
                // is pressed in tests/frames_ink.rs.
                (Need::InkPicked, Input::Chord(chord)) if chord.key == Key::Backspace => {}
                (_, Input::Chord(chord)) => {
                    enable(&ctx, &mut v, spec.command);
                    let before = seen(&v);
                    let out = press(&ctx, &mut v, chord);
                    ran(&mut v, spec.command, &before, &out, &ctx);
                }
                (_, Input::Click) => {
                    enable(&ctx, &mut v, spec.command);
                    let before = seen(&v);
                    let out = click(&ctx, &mut v);
                    ran(&mut v, spec.command, &before, &out, &ctx);
                }
                // A press on a trigger shape needs a deck with one: tests/playback.rs presses one.
                (_, Input::ShapeClick) => {}
                // The slide's number typed, then Return.
                (_, Input::NumberThenReturn) => {
                    enable(&ctx, &mut v, spec.command);
                    let before = seen(&v);
                    let typed = |key| Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    };
                    frame_with(&ctx, &mut v, vec![typed(Key::Num3)]);
                    let out = frame_with(&ctx, &mut v, vec![typed(Key::Enter)]);
                    ran(&mut v, spec.command, &before, &out, &ctx);
                }
                // The copy event needs an element selected on the slide: tests/frames_select.rs
                // gives it.
                (_, Input::Copy) => {}
                // The paste event carries a locator to resolve against a deck:
                // tests/frames_select.rs pastes one.
                (_, Input::Paste) => {}
            }
        }
    }
}

/// A press on the slide gives the command the table gives a click in every view the command
/// runs in: 「다음」 in the slide show, the reading view and the presenter view (viewer.md
/// 「명령 목록」 「다음」).
#[test]
fn a_press_on_the_slide_runs_the_click_command_in_each_of_its_views() {
    let clicked = commands().filter(|s| s.inputs.contains(&Input::Click));
    let mut seen_views = 0;
    for spec in clicked {
        for view in spec.product.when.views {
            let ctx = Context::default();
            let mut v = viewer();
            enable(&ctx, &mut v, spec.command);
            v.end_show();
            v.go_to(0);
            v.set_view(*view);
            frame(&ctx, &mut v);
            frame(&ctx, &mut v);
            assert!(v.enabled(spec.command), "{:?} in {view:?}", spec.command);
            let before = seen(&v);
            let out = click(&ctx, &mut v);
            ran(&mut v, spec.command, &before, &out, &ctx);
            seen_views += 1;
        }
    }
    assert_eq!(seen_views, 3, "「다음」 in three views");
}

/// A view switch leaves the keyboard to the new view: after typing a query in the find field
/// and switching to the reading view, the slide show or the presenter view, the view's keys
/// step the show at once, with no press on the slide first (the find field, no longer drawn,
/// loses the keyboard).
#[test]
fn a_view_switch_takes_the_keyboard_from_the_find_field() {
    for (command, view) in [
        (Command::Product(ViewerCommand::Reading), View::Reading),
        (Command::Product(ViewerCommand::FromStart), View::Show),
        (Command::Product(ViewerCommand::Presenter), View::Presenter),
    ] {
        let ctx = Context::default();
        let mut v = viewer();
        frame(&ctx, &mut v);
        assert!(v.run(&ctx, Command::Core(CoreCommand::Find)));
        frame(&ctx, &mut v);
        assert!(
            ctx.memory(|m| m.focused()).is_some(),
            "the find field has the keyboard"
        );
        frame_with(&ctx, &mut v, vec![Event::Text("col".into())]);
        frame(&ctx, &mut v);
        let chord = *command.spec().chords().next().unwrap();
        press(&ctx, &mut v, &chord);
        assert_eq!(v.view(), view);
        frame(&ctx, &mut v);
        let next = Chord {
            key: Key::ArrowRight,
            command: false,
            alt: false,
            shift: false,
            ctrl: false,
            mac_cmd: false,
        };
        let space = Chord {
            key: Key::Space,
            ..next
        };
        press(&ctx, &mut v, &next);
        assert_eq!(v.showing(), Some(1), "→ steps on in {view:?}");
        press(&ctx, &mut v, &space);
        assert_eq!(v.showing(), None, "Space steps on in {view:?}");
    }
}

/// A control the keyboard or a press focused (a list row, a button) is no text field: the show
/// steps on from →, Space and Esc ends it while one has the focus, and in the normal view only
/// Space and Return are left to the control while ↓ still turns the slide.
#[test]
fn a_focused_control_leaves_the_keys_to_the_commands() {
    let ctx = Context::default();
    let mut v = viewer();
    frame(&ctx, &mut v);
    let control = Id::unique("a focused control");
    let focus = |ctx: &Context| ctx.memory_mut(|m| m.request_focus(control));
    let key = |key| Chord {
        key,
        command: false,
        alt: false,
        shift: false,
        ctrl: false,
        mac_cmd: false,
    };
    focus(&ctx);
    press(&ctx, &mut v, &key(Key::ArrowDown));
    assert_eq!(v.slide(), 1, "↓ turns the slide past a focused control");
    let start = *Command::Product(ViewerCommand::FromStart)
        .spec()
        .chords()
        .next()
        .unwrap();
    press(&ctx, &mut v, &start);
    assert_eq!(v.view(), View::Show);
    frame(&ctx, &mut v);
    let at = v.showing();
    focus(&ctx);
    press(&ctx, &mut v, &key(Key::ArrowRight));
    assert_ne!(
        v.showing(),
        at,
        "→ steps the show on past a focused control"
    );
    focus(&ctx);
    press(&ctx, &mut v, &key(Key::Escape));
    assert_eq!(
        v.view(),
        View::Normal,
        "Esc ends the show past a focused control"
    );
}

/// Modifiers match exactly: ⇧⌘G is not ⌘G, ⌘Return is not ⇧⌘Return, and Control held on
/// macOS beside ⌘ is a modifier no chord has; ⌘+ is the same with ⇧, which a layout may need
/// to type it.
#[test]
fn a_chord_matches_its_modifiers_exactly() {
    let chord = |command: Command| *command.spec().chords().next().unwrap();
    let mac = |c: &Chord| Modifiers {
        alt: c.alt,
        shift: c.shift,
        ctrl: false,
        mac_cmd: c.command,
        command: c.command,
    };
    let next = chord(Command::Core(CoreCommand::NextResult));
    let previous = chord(Command::Core(CoreCommand::PreviousResult));
    assert!(next.matches(Key::G, mac(&next)));
    assert!(!next.matches(Key::G, mac(&previous)));
    assert!(previous.matches(Key::G, mac(&previous)));
    let current = chord(Command::Product(ViewerCommand::FromCurrent));
    let start = chord(Command::Product(ViewerCommand::FromStart));
    assert!(!current.matches(Key::Enter, mac(&start)));
    assert!(!start.matches(Key::Enter, mac(&current)));
    let with_control = Modifiers {
        ctrl: true,
        ..mac(&next)
    };
    assert!(!next.matches(Key::G, with_control));
    let zoom = chord(Command::Core(CoreCommand::ZoomIn));
    let shifted = Modifiers {
        shift: true,
        ..mac(&zoom)
    };
    assert!(zoom.matches(Key::Plus, shifted));
    assert!(zoom.matches(Key::Plus, mac(&zoom)));
    let windows = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };
    assert!(chord(Command::Core(CoreCommand::Find)).matches(Key::F, windows));
}

/// While the find field has the keyboard, a bare key is typed and gives no command; a key
/// held with ⌘ still does.
#[test]
fn a_bare_key_is_typed_into_the_find_field() {
    let ctx = Context::default();
    let mut v = viewer();
    frame(&ctx, &mut v);
    v.search("e");
    v.run(&ctx, Command::Core(CoreCommand::Find));
    frame(&ctx, &mut v);
    let (hit, slide) = (v.hits().1, v.slide());
    let down = *Command::Product(ViewerCommand::NextSlide)
        .spec()
        .chords()
        .next()
        .unwrap();
    press(&ctx, &mut v, &down);
    assert_eq!((v.hits().1, v.slide()), (hit, slide));
    let next = *Command::Core(CoreCommand::NextResult)
        .spec()
        .chords()
        .next()
        .unwrap();
    press(&ctx, &mut v, &next);
    assert_ne!(v.hits().1, hit, "⌘G steps to the next hit from the field");
}

/// Every command but those that run anywhere does nothing with no deck open, from its chord
/// and from `Viewer::run` (the way the menu bar runs it); the bars' buttons are pressed in
/// `screens.rs`.
#[test]
fn a_disabled_command_does_nothing_from_any_entry_point() {
    let ctx = Context::default();
    let mut v = Viewer::default();
    frame(&ctx, &mut v);
    for spec in commands() {
        if spec.product.when.needs == Need::Nothing
            && spec.product.when.views.contains(&View::Normal)
        {
            assert!(v.enabled(spec.command), "{:?}", spec.command);
            continue;
        }
        assert!(!v.enabled(spec.command), "{:?}", spec.command);
        let before = seen(&v);
        assert!(!v.run(&ctx, spec.command), "{:?}", spec.command);
        assert_eq!(seen(&v), before, "{:?}", spec.command);
        for chord in spec.chords() {
            let out = press(&ctx, &mut v, chord);
            assert_eq!(seen(&v), before, "{:?}", spec.command);
            assert!(viewport(&out).is_empty(), "{:?}", spec.command);
        }
        assert!(v.take_pdf().is_none());
    }
}

/// A command bound to its views does nothing in another, and a page over the view leaves
/// only the commands that run anywhere.
#[test]
fn a_command_out_of_its_view_or_under_a_page_does_nothing() {
    let ctx = Context::default();
    let mut v = viewer();
    v.set_view(View::Show);
    frame(&ctx, &mut v);
    for command in [
        Command::Product(ViewerCommand::Normal),
        Command::Core(CoreCommand::ZoomIn),
        Command::Core(CoreCommand::Find),
        Command::Product(ViewerCommand::FromStart),
    ] {
        let before = seen(&v);
        for chord in command.spec().chords() {
            press(&ctx, &mut v, chord);
        }
        assert!(!v.run(&ctx, command));
        assert_eq!(seen(&v), before, "{command:?}");
    }

    assert!(v.run(&ctx, Command::Product(ViewerCommand::Shortcuts)));
    frame(&ctx, &mut v);
    let before = seen(&v);
    for command in [
        Command::Product(ViewerCommand::Next),
        Command::Product(ViewerCommand::Previous),
        Command::Product(ViewerCommand::EndShow),
        Command::Product(ViewerCommand::LastSlide),
    ] {
        assert!(!v.enabled(command), "{command:?} under the page");
        for chord in command.spec().chords() {
            if chord.key != Key::Escape {
                press(&ctx, &mut v, chord);
            }
        }
    }
    assert_eq!(seen(&v), before);
    let escape = *Command::Product(ViewerCommand::EndShow)
        .spec()
        .chords()
        .next()
        .unwrap();
    press(&ctx, &mut v, &escape);
    assert_eq!(v.page(), None, "Escape closes the page first");
    assert_eq!(v.view(), View::Show, "and leaves the show running");
    press(&ctx, &mut v, &escape);
    assert_eq!(v.view(), View::Normal);
}

/// The sheet is the table's commands with an input, in table order within their groups, and
/// the page draws every one of them with its keys and no other command; the web sheet leaves
/// out the presenter view and closing the window.
#[test]
fn the_shortcuts_page_lists_exactly_the_table() {
    let listed: Vec<Command> = sheet().into_iter().flat_map(|(_, rows)| rows).collect();
    let mut table: Vec<_> = commands().filter(|s| !s.inputs.is_empty()).collect();
    let place = |s: &ViewerCommandSpec| COMMANDS.iter().position(|r| r.command == s.command);
    table.sort_by_key(|s| (s.product.group as usize, place(s)));
    let table: Vec<Command> = table.into_iter().map(|s| s.command).collect();
    assert_eq!(listed, table);

    let web: Vec<Command> = sheet_for(true).into_iter().flat_map(|(_, r)| r).collect();
    let desktop: Vec<Command> = sheet_for(false).into_iter().flat_map(|(_, r)| r).collect();
    let left_out: Vec<Command> = desktop.into_iter().filter(|c| !web.contains(c)).collect();
    assert_eq!(
        left_out,
        [
            Command::Core(CoreCommand::Close),
            Command::Core(CoreCommand::NextWindow),
            Command::Product(ViewerCommand::Presenter)
        ]
    );
    let web_has = |c: Command| c.spec().on(true);
    assert!(
        !web_has(Command::Core(CoreCommand::OpenRecent)),
        "the web viewer keeps no recent list"
    );

    for language in [Language::Korean, Language::English] {
        let ctx = Context::default();
        let mut v = viewer();
        v.set_language(language);
        v.run(&ctx, Command::Product(ViewerCommand::Shortcuts));
        let drawn = texts(&frame(&ctx, &mut v));
        let l10n = v.localizer();
        let notation = Notation::of(&ctx);
        let names: Vec<String> = listed
            .iter()
            .map(|c| l10n.text(c.spec().label).to_string())
            .collect();
        for (command, name) in listed.iter().zip(&names) {
            assert!(drawn.contains(name), "{language:?} {name}");
            let keys = shortcut_text(l10n, *command, notation).unwrap().to_string();
            assert!(drawn.contains(&keys), "{language:?} {keys}");
        }
        for spec in COMMANDS {
            let name = l10n.text(spec.label).to_string();
            if !listed.contains(&spec.command) && !names.contains(&name) {
                assert!(
                    !drawn.contains(&name),
                    "{language:?} {name} is not in the sheet"
                );
            }
        }
    }
}

/// Shortcuts are written in macOS glyphs in the system's order, or with the keys' names
/// elsewhere, and the names follow the UI language.
#[test]
fn shortcuts_are_written_in_the_platform_notation() {
    let english = Localizer::new(Language::English, &resources());
    let korean = Localizer::new(Language::Korean, &resources());
    let first = |c: Command| *c.spec().chords().next().unwrap();
    let mac = |c: Command| chord_text(&english, &first(c), Notation::Mac);
    let other = |c: Command| chord_text(&english, &first(c), Notation::Other);
    assert_eq!(mac(Command::Core(CoreCommand::ExportPdf)), "⇧⌘E");
    assert_eq!(other(Command::Core(CoreCommand::ExportPdf)), "Ctrl+Shift+E");
    assert_eq!(mac(Command::Core(CoreCommand::ZoomFit)), "⌥⌘O");
    assert_eq!(other(Command::Core(CoreCommand::ZoomFit)), "Ctrl+Alt+O");
    assert_eq!(mac(Command::Product(ViewerCommand::FromStart)), "⇧⌘Return");
    assert_eq!(
        other(Command::Product(ViewerCommand::FromStart)),
        "Ctrl+Shift+Enter"
    );
    assert_eq!(mac(Command::Product(ViewerCommand::Presenter)), "⌥Return");
    assert_eq!(mac(Command::Core(CoreCommand::ZoomOut)), "⌘\u{2212}");
    assert_eq!(mac(Command::Core(CoreCommand::Options)), "⌘,");
    assert_eq!(mac(Command::Product(ViewerCommand::Normal)), "⌘1");
    assert_eq!(
        shortcut_text(
            &korean,
            Command::Product(ViewerCommand::Next),
            Notation::Mac
        )
        .unwrap()
        .as_str(),
        "→ · ↓ · Space · Return · N · Page Down · 클릭"
    );
    assert_eq!(
        shortcut_text(
            &korean,
            Command::Product(ViewerCommand::GoToNumber),
            Notation::Mac
        )
        .unwrap()
        .as_str(),
        "번호 · Return"
    );
    assert_eq!(
        shortcut_text(&korean, Command::Core(CoreCommand::About), Notation::Mac),
        None
    );
}

/// Every text the table names (commands and their other names, groups, keys, menus and the
/// system's rows) is there in every language.
#[test]
fn the_table_text_is_there_in_every_language() {
    for language in [Language::Korean, Language::English, Language::Pseudo] {
        let l10n = Localizer::new(language, &resources());
        for spec in COMMANDS {
            let _ = l10n.text(spec.label);
        }
        for slot in TOOLBAR.iter().chain(STATUS_BAR).chain(PRESENTER_TOP) {
            if let Some((_, Some(label))) = slot.command() {
                let _ = l10n.text(label);
            }
        }
        for menu in MENU_BAR {
            let _ = l10n.text(menu.title);
            let mut rows: Vec<&MenuRow<Command>> = menu.rows.iter().collect();
            while let Some(row) = rows.pop() {
                match row {
                    MenuRow::Command { label, .. } => {
                        if let Some(label) = label {
                            let _ = l10n.text(*label);
                        }
                    }
                    MenuRow::System(system) => {
                        let _ = l10n.text(system_label(*system));
                    }
                    MenuRow::Sub { title, rows: sub } => {
                        let _ = l10n.text(*title);
                        rows.extend(sub.iter());
                    }
                    MenuRow::Separator | MenuRow::Windows => {}
                }
            }
        }
        for group in typeslides_viewer::commands::Group::ALL {
            let _ = l10n.text(group.label());
        }
        for notation in [Notation::Mac, Notation::Other] {
            for spec in COMMANDS {
                let _ = shortcut_text(&l10n, spec.command, notation);
            }
        }
        assert!(
            l10n.misses().is_empty(),
            "{language:?}: {:?}",
            l10n.misses()
        );
    }
}

/// The menu bar holds commands of the table only, each command row once in a menu, and the
/// view menu's checks follow the view shown.
#[test]
fn the_menu_bar_rows_are_commands_of_the_table() {
    let mut v = viewer();
    for menu in MENU_BAR {
        let mut seen = BTreeSet::new();
        for row in menu.rows {
            if let MenuRow::Command { command, check, .. } = row {
                assert!(seen.insert(*command), "{command:?} twice in a menu");
                if *check {
                    for view in [View::Normal, View::Sorter, View::Reading] {
                        v.set_view(view);
                        // The notes pane opens with the presentation in the normal view; the test
                        // deck has no comments, so the comments pane never shows.
                        let on = matches!(
                            (command, view),
                            (Command::Product(ViewerCommand::Normal), View::Normal)
                                | (Command::Product(ViewerCommand::Sorter), View::Sorter)
                                | (Command::Product(ViewerCommand::Reading), View::Reading)
                                | (Command::Product(ViewerCommand::Notes), View::Normal)
                        );
                        assert_eq!(v.checked(*command), on, "{command:?} in {view:?}");
                    }
                }
            }
        }
    }
}

/// A finger touching the slide area at `from`, moved to `to` and lifted, a frame a step, in
/// the order a browser sends it: the finger's pointer press in a pass of its own (eframe runs
/// one on it), then the touch start, the moves, the pointer's release in a pass of its own and
/// the touch end.
fn swipe(ctx: &Context, v: &mut Viewer, from: Pos2, to: Pos2) {
    let touch = |phase, pos| Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(0),
        phase,
        pos,
        force: None,
    };
    let press = |pressed, pos| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame_with(ctx, v, vec![Event::PointerMoved(from), press(true, from)]);
    frame_with(
        ctx,
        v,
        vec![touch(TouchPhase::Start, from), press(true, from)],
    );
    for step in 1..=8 {
        let at = from + (to - from) * (step as f32 / 8.0);
        let moved = vec![touch(TouchPhase::Move, at), Event::PointerMoved(at)];
        frame_with(ctx, v, moved);
    }
    frame_with(ctx, v, vec![press(false, to)]);
    let lift = vec![
        press(false, to),
        Event::PointerGone,
        touch(TouchPhase::End, to),
    ];
    frame_with(ctx, v, lift);
    frame(ctx, v);
}

/// Wheel events over `at` in one frame at input time `time`.
fn wheel(ctx: &Context, v: &mut Viewer, time: f64, at: Pos2, events: Vec<Event>) {
    let mut all = vec![Event::PointerMoved(at)];
    all.extend(events);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(time),
        events: all,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| v.show(ui));
    output.textures_delta.clear();
}

fn notch(dy: f32) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, dy),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    }
}

fn precise(phase: TouchPhase, dy: f32) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        phase,
        source: MouseWheelSource::Trackpad,
        modifiers: Modifiers::NONE,
    }
}

/// Scrolling over the normal view's slide turns it as PowerPoint's normal view does (viewer.md
/// 「스크롤로 슬라이드 넘기기」): a notch a slide, a trackpad gesture a slide each 50 points,
/// nothing past the first or the last slide, nothing over the list, and over a zoomed slide
/// larger than its space the slide scrolls and stays.
#[test]
fn scrolling_over_the_slide_turns_it_by_the_measured_thresholds() {
    let ctx = Context::default();
    let mut v = viewer();
    frame(&ctx, &mut v);
    let centre = pos2(760.0, 420.0);
    wheel(&ctx, &mut v, 1.0, centre, vec![notch(-1.0)]);
    assert_eq!(v.slide(), 1, "a notch down: the next slide");
    wheel(&ctx, &mut v, 1.02, centre, vec![notch(1.0)]);
    assert_eq!(v.slide(), 0, "a notch up: the slide before");
    wheel(&ctx, &mut v, 1.04, centre, vec![notch(1.0)]);
    assert_eq!(v.slide(), 0, "nothing before the first slide");
    let small = vec![
        precise(TouchPhase::Start, -10.0),
        precise(TouchPhase::Move, -39.0),
        precise(TouchPhase::End, 0.0),
    ];
    wheel(&ctx, &mut v, 2.0, centre, small);
    assert_eq!(v.slide(), 0, "49 points turn nothing");
    wheel(
        &ctx,
        &mut v,
        3.0,
        centre,
        vec![precise(TouchPhase::Start, -10.0)],
    );
    wheel(
        &ctx,
        &mut v,
        3.02,
        centre,
        vec![precise(TouchPhase::Move, -40.0)],
    );
    assert_eq!(v.slide(), 1, "50 points turn a slide");
    wheel(
        &ctx,
        &mut v,
        3.04,
        centre,
        vec![precise(TouchPhase::Move, -60.0)],
    );
    assert_eq!(v.slide(), 1, "the next turn rests");
    wheel(
        &ctx,
        &mut v,
        3.2,
        centre,
        vec![precise(TouchPhase::Move, -1.0)],
    );
    wheel(
        &ctx,
        &mut v,
        3.22,
        centre,
        vec![precise(TouchPhase::End, 0.0)],
    );
    assert_eq!(v.slide(), 2, "after the rest the points kept turn the next");
    v.go_to(usize::MAX);
    let last = v.slide();
    frame(&ctx, &mut v);
    wheel(&ctx, &mut v, 4.0, centre, vec![notch(-1.0)]);
    assert_eq!(v.slide(), last, "nothing past the last slide");
    v.go_to(1);
    frame(&ctx, &mut v);
    wheel(&ctx, &mut v, 5.0, pos2(120.0, 400.0), vec![notch(-1.0)]);
    assert_eq!(v.slide(), 1, "the list scrolls and changes no slide");
    v.run(&ctx, Command::Core(CoreCommand::ZoomIn));
    v.run(&ctx, Command::Core(CoreCommand::ZoomIn));
    v.run(&ctx, Command::Core(CoreCommand::ZoomIn));
    frame(&ctx, &mut v);
    for i in 0..60 {
        wheel(
            &ctx,
            &mut v,
            6.0 + f64::from(i) * 0.05,
            centre,
            vec![notch(-1.0)],
        );
    }
    assert_eq!(v.slide(), 1, "a zoomed slide scrolls and stays");
}

/// A swipe across the normal view's slide runs 「다음 슬라이드」 or 「이전 슬라이드」; a swipe
/// across the slide list scrolls it and changes no slide.
#[test]
fn a_swipe_across_the_slide_moves_to_the_next_or_the_previous_slide() {
    let ctx = Context::default();
    let mut v = viewer();
    frame(&ctx, &mut v);
    let centre = pos2(760.0, 420.0);
    swipe(&ctx, &mut v, centre, centre + vec2(-300.0, 0.0));
    assert_eq!(v.slide(), 1, "left: the next slide");
    swipe(&ctx, &mut v, centre, centre + vec2(0.0, -200.0));
    assert_eq!(v.slide(), 2, "up: the next slide");
    swipe(&ctx, &mut v, centre, centre + vec2(300.0, 0.0));
    assert_eq!(v.slide(), 1, "right: the slide before");
    let list = pos2(120.0, 400.0);
    swipe(&ctx, &mut v, list, list + vec2(0.0, -200.0));
    assert_eq!(v.slide(), 1, "the list scrolls and changes no slide");
    // A zoomed slide larger than its space scrolls under the finger and stays.
    v.run(&ctx, Command::Core(CoreCommand::ZoomIn));
    v.run(&ctx, Command::Core(CoreCommand::ZoomIn));
    v.run(&ctx, Command::Core(CoreCommand::ZoomIn));
    frame(&ctx, &mut v);
    swipe(&ctx, &mut v, centre, centre + vec2(-300.0, 0.0));
    assert_eq!(v.slide(), 1, "a zoomed slide scrolls");
    assert!(v.canvas().pan.x > 0.0, "{:?}", v.canvas().pan);
}

/// Asking every command for its state each frame, as the bars and the menu bar do, draws and
/// builds nothing.
#[test]
fn asking_every_command_each_frame_draws_and_builds_nothing() {
    let ctx = Context::default();
    let mut v = viewer();
    until_drawn(&ctx, &mut v);
    let (cache, builds) = (v.canvas().cache().work(), v.session().unwrap().work());
    for _ in 0..100 {
        for spec in COMMANDS {
            let _ = v.enabled(spec.command);
            let _ = v.checked(spec.command);
        }
        frame(&ctx, &mut v);
    }
    assert_eq!(v.canvas().cache().work(), cache);
    assert_eq!(v.session().unwrap().work(), builds);
}

/// Every command the toolbar and the status bar place has the icon its widget draws.
#[test]
fn every_command_on_the_bars_has_its_icon() {
    for slot in TOOLBAR
        .iter()
        .chain(TOOLBAR_PHONE)
        .chain(TOOLBAR_PHONE_WIDE)
        .chain(STATUS_BAR)
    {
        match *slot {
            Slot::Command(command, _) | Slot::IconOnly(command, _) | Slot::Menu(command) => {
                assert!(command.spec().icon.is_some(), "{command:?}");
            }
            Slot::Separator | Slot::Find | Slot::Zoom | Slot::Position | Slot::FindButton => {}
        }
    }
}

/// ⌘= is ⌘+ typed without ⇧ and zooms through the table; the canvas leaves its own zoom keys
/// to the viewer, so ⌘0, which no command has, does nothing.
#[test]
fn the_zoom_keys_are_the_tables_alone() {
    let ctx = Context::default();
    let mut v = viewer();
    frame(&ctx, &mut v);
    frame(&ctx, &mut v);
    assert_eq!(v.canvas().zoom, Zoom::Fit);
    let key = |key| Chord {
        key,
        command: true,
        alt: false,
        shift: false,
        ctrl: false,
        mac_cmd: false,
    };
    press(&ctx, &mut v, &key(Key::Equals));
    let zoomed = v.canvas().zoom;
    assert!(matches!(zoomed, Zoom::Scale(_)), "{zoomed:?}");
    press(&ctx, &mut v, &key(Key::Num0));
    frame(&ctx, &mut v);
    assert_eq!(v.canvas().zoom, zoomed, "⌘0 is no command");
}

/// The viewer's sources, the desktop app's and the TypeCORE sources they call through, read for
/// what their entry points call.
fn sources() -> Vec<(&'static str, String)> {
    vec![
        ("lib.rs", include_str!("../src/lib.rs").to_string()),
        ("app/lib.rs", typecore::read("typecore-app", "src/lib.rs")),
        (
            "web/main.rs",
            include_str!("../../../apps/web/src/main.rs").to_string(),
        ),
        (
            "commands.rs",
            include_str!("../src/commands.rs").to_string(),
        ),
        (
            "app/dispatch.rs",
            typecore::read("typecore-app", "src/dispatch.rs"),
        ),
        (
            "dispatch.rs",
            include_str!("../src/dispatch.rs").to_string(),
        ),
        (
            "app/gestures.rs",
            typecore::read("typecore-app", "src/gestures.rs"),
        ),
        (
            "gestures.rs",
            include_str!("../src/gestures.rs").to_string(),
        ),
        (
            "app/export.rs",
            typecore::read("typecore-app", "src/export.rs"),
        ),
        ("export.rs", include_str!("../src/export.rs").to_string()),
        (
            "app/normal.rs",
            typecore::read("typecore-app", "src/normal.rs"),
        ),
        ("normal.rs", include_str!("../src/normal.rs").to_string()),
        ("hiding.rs", include_str!("../src/hiding.rs").to_string()),
        ("pdf.rs", include_str!("../src/pdf.rs").to_string()),
        (
            "app/shortcuts.rs",
            typecore::read("typecore-app", "src/shortcuts.rs"),
        ),
        (
            "show_host.rs",
            include_str!("../src/show_host.rs").to_string(),
        ),
        (
            "panels show/view.rs",
            include_str!("../../typeslides-panels/src/show/view.rs").to_string(),
        ),
        ("sorter.rs", include_str!("../src/sorter.rs").to_string()),
        (
            "components/mod.rs",
            include_str!("../src/components/mod.rs").to_string(),
        ),
        (
            "look widgets/command_button.rs",
            typecore::read("typecore-look", "src/widgets/command_button.rs"),
        ),
        (
            "components/shortcut_sheet.rs",
            include_str!("../src/components/shortcut_sheet.rs").to_string(),
        ),
        (
            "desktop/main.rs",
            include_str!("../../../apps/desktop/src/main.rs").to_string(),
        ),
        (
            "desktop/menu.rs",
            typecore::read("typecore-desktop", "src/menu.rs"),
        ),
        (
            "desktop/host.rs",
            typecore::read("typecore-desktop", "src/host.rs"),
        ),
    ]
}

/// The files of `Viewer::run`: the app's dispatch and the presentation's commands it runs.
const DISPATCH: &[&str] = &["app/dispatch.rs", "dispatch.rs"];

/// What `Viewer::run` does for a command, as the code that does it is written, and the files
/// besides `dispatch.rs` that may write it, each for a reason that is no command.
const ACTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        ".begin_download(",
        &[("export.rs", "an export with no app to save it")],
    ),
    (".next_hit(", &[]),
    ("find_focus = true", &[]),
    (".request_open(", &[]),
    ("page = Some(", &[]),
    ("ViewportCommand::Close", &[]),
    (
        ".set_view(",
        &[(
            "show_host.rs",
            "the viewer's show behaviour hands the command to the shared show it wraps",
        )],
    ),
    (
        "canvas.zoom = ",
        &[(
            "lib.rs",
            "a presentation opens at the last zoom when the settings ask for it",
        )],
    ),
    (
        ".step_to_end(",
        &[(
            "show_host.rs",
            "the viewer's show behaviour hands the command to the shared show it wraps",
        )],
    ),
    (
        ".advance(",
        &[(
            "show_host.rs",
            "the viewer's show behaviour hands the command to the shared show it wraps",
        )],
    ),
    (
        ".end_show(",
        &[
            (
                "show_host.rs",
                "the viewer's show behaviour hands the command to the shared show it wraps",
            ),
            (
                "panels show/view.rs",
                "a show ends when another view is set and when it steps past its end",
            ),
        ],
    ),
    (
        ".go_to(",
        &[
            ("lib.rs", "a rebuild keeps the slide shown within the deck"),
            (
                "hiding.rs",
                "a press in a slide list, or its menu opened on another slide, picks a slide",
            ),
            (
                "sorter.rs",
                "a press or an arrow key picks a slide of the grid",
            ),
        ],
    ),
];

/// The lines of `source` that are code, not comments.
fn code_lines(source: &str) -> impl Iterator<Item = &str> {
    source.lines().filter(|l| !l.trim_start().starts_with("//"))
}

/// No entry point does what a command does: the bars, the keyboard, the pointer in a show,
/// the find field, the sorter and the menu bar reach a command only through `Viewer::run`,
/// and the code that carries a command's behaviour is called from `dispatch.rs` alone, but
/// for the uses listed with their reasons, each of which is still there.
#[test]
fn every_entry_point_runs_a_command_through_dispatch() {
    let sources = sources();
    for (action, allowed) in ACTIONS {
        let mut used = BTreeSet::new();
        for (file, source) in &sources {
            let calls = code_lines(source).filter(|l| l.contains(action)).count();
            if calls == 0 || DISPATCH.contains(file) {
                continue;
            }
            assert!(
                allowed.iter().any(|(f, _)| f == file),
                "{file} calls {action} {calls} times outside Viewer::run"
            );
            used.insert(*file);
        }
        for (file, reason) in *allowed {
            assert!(used.contains(file), "{action} in {file} ({reason}) is gone");
        }
        assert!(
            sources
                .iter()
                .filter(|(f, _)| DISPATCH.contains(f))
                .any(|(_, source)| code_lines(source).any(|l| l.contains(action))),
            "{action} is not in Viewer::run"
        );
    }

    // The menu bar asks the app of the window in front for its rows, enablement, check marks,
    // the language and the recent rows; the window host runs what is chosen in that window's
    // frame through the app's run, or run_recent for a recent row.
    let menu = &sources
        .iter()
        .find(|(f, _)| *f == "desktop/menu.rs")
        .unwrap()
        .1;
    let mut asked = BTreeSet::new();
    for line in code_lines(menu) {
        for receiver in ["app.", "app().", "app_mut()."] {
            for (at, _) in line.match_indices(receiver) {
                let rest = &line[at + receiver.len()..];
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if name != "app" && name != "app_mut" {
                    asked.insert(name);
                }
            }
        }
    }
    let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
    assert_eq!(
        asked,
        [
            "checked",
            "command_spec",
            "enabled",
            "localizer",
            "recent_rows"
        ]
    );
    let host = &sources
        .iter()
        .find(|(f, _)| *f == "desktop/host.rs")
        .unwrap()
        .1;
    for entry in [".app.run(&ctx, command)", ".app.run_recent(index)"] {
        assert!(
            code_lines(host).any(|l| l.contains(entry)),
            "the window host does not run menu choices with {entry}"
        );
    }

    // The places a command is pressed or typed hand it to Viewer::run.
    for (file, entry) in [
        ("app/dispatch.rs", "self.run(&ctx, command)"),
        ("show_host.rs", "self.run(ctx, command)"),
        ("normal.rs", "Some(Pressed::Command(command)) => {"),
        ("normal.rs", "StatusPress::Command(command) => {"),
        ("normal.rs", "self.run(ctx, command)"),
        ("normal.rs", "self.swiped(ui.ctx(), swipe)"),
        ("gestures.rs", "Some(command) => self.run(ctx, command)"),
        (
            "sorter.rs",
            "self.run(ui.ctx(), Command::Product(ViewerCommand::Normal))",
        ),
        ("desktop/host.rs", "window.app.run(&ctx, command)"),
        (
            "web/main.rs",
            "self.viewer.run(ui.ctx(), Command::Core(CoreCommand::Open))",
        ),
    ] {
        let source = &sources.iter().find(|(f, _)| *f == file).unwrap().1;
        assert!(source.contains(entry), "{file}: {entry}");
    }
}

/// The edit menu starts with 「복사」 carrying ⌘C, the platform's copy, so the menu shows the key
/// a person copies the selection with.
#[test]
fn the_edit_menu_copies_with_command_c() {
    let edit = MENU_BAR
        .iter()
        .find(|m| {
            m.rows.iter().any(|r| {
                matches!(
                    r,
                    MenuRow::Command {
                        command: Command::Core(CoreCommand::Find),
                        ..
                    }
                )
            })
        })
        .expect("the edit menu");
    assert!(matches!(
        edit.rows.first(),
        Some(MenuRow::Command {
            command: Command::Core(CoreCommand::Copy),
            shortcut: true,
            ..
        })
    ));
    let chord = Command::Core(CoreCommand::Copy)
        .spec()
        .menu_chord()
        .expect("a chord");
    assert_eq!(
        (chord.key, chord.command, chord.alt, chord.shift),
        (Key::C, true, false, false)
    );
}

/// Two fingers moved from `apart` points apart to `to` apart about the screen's middle, in
/// frames.
fn pinch(ctx: &Context, v: &mut Viewer, apart: f32, to: f32) {
    let middle = pos2(640.0, 400.0);
    let at = |id, d: f32| middle + vec2(if id == 0 { -d } else { d } / 2.0, 0.0);
    let touch = |id, phase, d: f32| Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(id),
        phase,
        pos: at(id, d),
        force: None,
    };
    // The platform reports the first finger as the pointer, pressed, as it does for any touch.
    let button = |pressed, d| Event::PointerButton {
        pos: at(0, d),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame_with(
        ctx,
        v,
        vec![Event::PointerMoved(at(0, apart)), button(true, apart)],
    );
    frame_with(
        ctx,
        v,
        vec![
            touch(0, TouchPhase::Start, apart),
            touch(1, TouchPhase::Start, apart),
        ],
    );
    for step in 1..=8 {
        let d = apart + (to - apart) * step as f32 / 8.0;
        frame_with(
            ctx,
            v,
            vec![
                touch(0, TouchPhase::Move, d),
                touch(1, TouchPhase::Move, d),
                Event::PointerMoved(at(0, d)),
            ],
        );
    }
    frame_with(
        ctx,
        v,
        vec![touch(0, TouchPhase::End, to), touch(1, TouchPhase::End, to)],
    );
    frame_with(ctx, v, vec![button(false, to), Event::PointerGone]);
    frame(ctx, v);
}

/// In the show with touch input, two fingers drawn together open the all-slides grid and two
/// fingers spread zoom the slide (viewer.md 「터치 제스처」).
#[test]
fn a_pinch_opens_the_grid_and_a_spread_zooms_the_show() {
    let ctx = Context::default();
    let mut v = viewer();
    v.set_touch_input(true);
    frame(&ctx, &mut v);
    v.set_view(View::Show);
    frame(&ctx, &mut v);
    pinch(&ctx, &mut v, 400.0, 160.0);
    assert!(
        v.checked(Command::Product(ViewerCommand::AllSlides)),
        "the pinch opened no grid"
    );
    assert!(v.run(&ctx, Command::Product(ViewerCommand::AllSlides)));
    frame(&ctx, &mut v);
    pinch(&ctx, &mut v, 160.0, 400.0);
    assert!(
        v.checked(Command::Product(ViewerCommand::SlideZoom)),
        "the spread zoomed nothing"
    );
}

/// The keys a page claims from the browser: a ⌘ or ⌥ chord of a command that runs now, and no
/// other. In the normal view ⌘F, ⌘1 and ⌘+ are the viewer's, ⌘P and ⌘L (the show's pen and
/// laser) and ⌘G with no search hit are left to the browser, as are ⌘R, ⌘C and keys without
/// ⌘ or ⌥; in the show ⌘P and ⌘L are the viewer's and ⌘F is the browser's.
#[test]
fn a_page_claims_only_the_modified_keys_of_commands_that_run() {
    let ctx = Context::default();
    let mut v = viewer();
    until_drawn(&ctx, &mut v);
    let chord = |key, command, alt, shift| Chord {
        key,
        command,
        alt,
        shift,
        ctrl: false,
        mac_cmd: false,
    };
    let claims = |v: &Viewer, c: Chord| v.claims_key(c.key, modifiers(&ctx, &c));
    for c in [
        chord(Key::F, true, false, false),
        chord(Key::Num1, true, false, false),
        chord(Key::Plus, true, false, false),
        chord(Key::O, true, true, false),
        chord(Key::E, true, false, true),
        chord(Key::P, true, false, false),
    ] {
        assert!(claims(&v, c), "the normal view claims {c:?}");
    }
    for c in [
        chord(Key::L, true, false, false),
        chord(Key::G, true, false, false),
        chord(Key::R, true, false, false),
        chord(Key::C, true, false, false),
        chord(Key::ArrowDown, false, false, false),
        chord(Key::Home, false, false, false),
    ] {
        assert!(
            !claims(&v, c),
            "the normal view leaves {c:?} to the browser"
        );
    }
    assert!(v.run(&ctx, Command::Product(ViewerCommand::FromStart)));
    frame(&ctx, &mut v);
    assert_eq!(v.view(), View::Show);
    for c in [
        chord(Key::P, true, false, false),
        chord(Key::L, true, false, false),
    ] {
        assert!(claims(&v, c), "the show claims {c:?}");
    }
    for c in [
        chord(Key::F, true, false, false),
        chord(Key::B, false, false, false),
    ] {
        assert!(!claims(&v, c), "the show leaves {c:?} to the browser");
    }
}

/// The PDF a web page handed to the browser's downloads is told on an information bar naming
/// the file (viewer.md 「웹」 PDF), drawn over the view and gone when it is closed.
#[test]
fn a_downloaded_pdf_is_told_on_an_information_bar() {
    use typecore_l10n::{Args, Message};
    use typecore_look::widgets::MessageKind;
    use typeslides_viewer::keys::VIEWER_PDF_DOWNLOADED;

    let ctx = Context::default();
    let mut v = viewer();
    frame(&ctx, &mut v);
    assert!(v.bar().is_none());
    let told = Message::new(VIEWER_PDF_DOWNLOADED, Args::new().text("file", "deck.pdf"));
    v.tell_download(MessageKind::Info, told.clone());
    let bar = v.bar().expect("a bar tells of the download");
    assert_eq!(bar.kind, MessageKind::Info);
    assert_eq!(bar.message, told);
    assert!(bar.closable);
    let text = v.localizer().message(&told).to_string();
    assert!(
        texts(&frame(&ctx, &mut v)).contains(&text),
        "the bar draws {text}"
    );
}

/// ⇧⌘S exports a presentation opened from memory as a PPTX package, which the page takes once;
/// a presentation opened any other way has none.
#[test]
fn export_pptx_runs_from_its_key_in_a_presentation_opened_from_memory() {
    let files = typeslides_doc::read_folder(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck"),
    )
    .unwrap();
    let package = typeslides_doc::export_pptx(&files, ENTRY, Some(&common::app_fonts())).unwrap();
    let ctx = Context::default();
    let mut v = Viewer::default();
    assert!(v.open_bytes("deck.pptx", package, Some(common::app_fonts())));
    frame(&ctx, &mut v);
    let spec = Command::Product(ViewerCommand::ExportPptx).spec();
    assert!(v.enabled(Command::Product(ViewerCommand::ExportPptx)));
    let [Input::Chord(chord)] = spec.inputs else {
        panic!("the command has one chord");
    };
    press(&ctx, &mut v, chord);
    let exported = v.take_pptx().expect("the key exports").expect("written");
    assert!(exported.bytes.starts_with(b"PK"));
    assert!(v.take_pptx().is_none());
    // A folder opened from the same files has no package to export from.
    let mut folder = viewer();
    frame(&ctx, &mut folder);
    press(&ctx, &mut folder, chord);
    assert!(folder.take_pptx().is_none());
}

/// Every icon a row names is one of the look's, so no button is drawn without the icon its
/// row names.
#[test]
fn every_icon_a_row_names_is_one_of_the_look() {
    for spec in COMMANDS {
        if let Some(name) = spec.icon {
            assert!(
                typecore_look::Icon::named(name.0).is_some(),
                "{}: {}",
                spec.id,
                name.0
            );
            assert_eq!(spec.command.icon().map(|i| i.name()), Some(name.0));
        }
    }
}
