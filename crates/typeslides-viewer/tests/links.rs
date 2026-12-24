//! Links pressed in the slide show, end to end: the canvas's test deck exported to PPTX with a
//! linked shape over the whole of its first slide, opened, shown, and pressed with the pointer.

use std::path::Path;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::drawn;
use crate::support;

use drawn::texts;
use egui::{
    Context, CursorIcon, Event, FullOutput, Key, Modifiers, PointerButton, RawInput, Rect, pos2,
    vec2,
};
use typecore_app::AppCore;
use typecore_app::refusal::RefusalCore;
use typecore_font::AppFonts;
use typecore_l10n::{Args, Localizer, Message};
use typecore_package::deferred::PackageOrigin;
use typecore_session::Session;
use typeslides_doc::{ENTRY, read_folder};
use typeslides_session::SlidesSession;
use typeslides_viewer::frameless::FrameEvent;
use typeslides_viewer::{DESKTOP_READ_LIMITS, View, Viewer, keys, resources};

fn app() -> Arc<AppFonts> {
    support::common::app_fonts()
}

use support::link_deck::link_package;

/// The test deck as a PPTX, its first slide covered by a rectangle whose click runs `action`.
fn linked(action: &str) -> Vec<u8> {
    link_package(&format!(r#"r:id="" action="{action}""#), None)
}

/// The test deck as a PPTX, its first slide covered by a rectangle that opens the web address
/// `url` (an external hyperlink relationship of the slide).
fn linked_to_web(url: &str) -> Vec<u8> {
    link_package(
        r#"r:id="rIdWeb""#,
        Some(&format!(
            r#"<Relationship Id="rIdWeb" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{url}" TargetMode="External"/>"#
        )),
    )
}

fn frame(ctx: &Context, viewer: &mut Viewer, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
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

/// A frame at egui's input time `time` seconds.
fn frame_at(ctx: &Context, viewer: &mut Viewer, events: Vec<Event>, time: f64) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        events,
        time: Some(time),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        viewer.logic_at(ui.ctx(), Instant::now());
        viewer.show(ui);
    });
    output.textures_delta.clear();
    output
}

/// A press and release of the primary button at the middle of the screen, then a frame to
/// draw what it did.
fn press(ctx: &Context, viewer: &mut Viewer) -> FullOutput {
    let at = pos2(640.0, 400.0);
    frame(ctx, viewer, vec![Event::PointerMoved(at)]);
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(ctx, viewer, vec![button(true)]);
    frame(ctx, viewer, vec![button(false)]);
    frame(ctx, viewer, Vec::new())
}

fn shown(action: &str) -> (Context, Viewer) {
    shown_in(action, false)
}

/// The deck linked by `action`, shown in a viewer that is frameless or not.
fn shown_in(action: &str, frameless: bool) -> (Context, Viewer) {
    shown_package(linked(action), frameless, None)
}

/// `package` shown in a viewer that is frameless (its links open as `open` says: the host's by
/// default) or not.
fn shown_package(package: Vec<u8>, frameless: bool, open: Option<bool>) -> (Context, Viewer) {
    let ctx = Context::default();
    if let Err(e) = Session::view_pptx(
        PackageOrigin::Memory(package.clone().into()),
        &DESKTOP_READ_LIMITS,
        Some(app()),
    ) {
        panic!("the linked deck does not open: {e:?}");
    }
    let mut v = Viewer::default();
    v.open_imported(
        PackageOrigin::Memory(package.into()),
        &DESKTOP_READ_LIMITS,
        Some(app()),
    );
    assert_eq!(v.message(), None);
    v.set_frameless(frameless);
    if let Some(open) = open {
        v.set_links_open(open);
    }
    v.go_to(0);
    v.set_view(View::Show);
    frame(&ctx, &mut v, Vec::new());
    (ctx, v)
}

/// The canvas's test deck with four slides of its own, the first covered by a shape linked to the
/// fourth, opened in a viewer.
fn jumping() -> Viewer {
    four_slides(&[r#"hyperlink="slide:four""#, "", "", ""], "")
}

/// The canvas's test deck with four slides of its own, `one` to `four`, each covered by a shape
/// whose props add `links` in order, and `shows` (custom shows) after them, opened in a viewer.
fn four_slides(links: &[&str; 4], shows: &str) -> Viewer {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck");
    let mut files = read_folder(&folder).expect("the deck reads");
    files.retain(|path, _| !path.starts_with("slides/"));
    let slide = |key: &str, link: &str| {
        format!(
            r#"import {{ Shape, Slide }} from "@typeslides/components";
export default function S() {{
  return (
    <Slide layout="title-content" key="{key}">
      <Shape key="cover" geometry="rect" fill={{{{ scheme: "accent1" }}}} line="none" {link}
             frame={{{{ x: "0cm", y: "0cm", width: "33.867cm", height: "19.05cm" }}}} />
    </Slide>
  );
}}
"#
        )
        .into_bytes()
    };
    for (key, link) in ["one", "two", "three", "four"].iter().zip(links) {
        files.insert(format!("slides/{key}.tsx"), slide(key, link));
    }
    let deck = r#"import { CustomShow, Presentation } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import One from "./slides/one";
import Two from "./slides/two";
import Three from "./slides/three";
import Four from "./slides/four";
export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <One />
    <Two />
    <Three />
    <Four />
    SHOWS
  </Presentation>
);
"#
    .replace("SHOWS", shows);
    files.insert(ENTRY.to_owned(), deck.into_bytes());
    Viewer::new(Session::view_files(files, ENTRY, Some(app())))
}

/// After a slide jump 「이전」 goes to the slide before the one jumped to in the show's order, not
/// back to the slide that held the link, as PowerPoint 16.114's show does (builder
/// testing/powerpoint-probes/show-links, jumpback.pptx).
#[test]
fn back_after_a_slide_jump_goes_to_the_slide_before_the_one_jumped_to() {
    let ctx = Context::default();
    let mut v = jumping();
    v.go_to(0);
    v.set_view(View::Show);
    frame(&ctx, &mut v, Vec::new());
    press(&ctx, &mut v);
    assert_eq!(v.showing(), Some(3), "the link went to the fourth slide");
    let back = Event::Key {
        key: Key::ArrowLeft,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(&ctx, &mut v, vec![back.clone()]);
    assert_eq!(
        v.showing(),
        Some(2),
        "back: the third slide, not the first that held the link"
    );
    frame(&ctx, &mut v, vec![back]);
    assert_eq!(v.showing(), Some(1));
}

/// The arrow that steps the show on, as a key event.
fn right() -> Event {
    Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// A link to a custom show that comes back plays the custom show's slides and then the slide
/// that held the link, and the show goes on in its own order from there (playback.md 「맞춤
/// 쇼」).
#[test]
fn a_custom_show_link_with_return_plays_the_show_and_comes_back_to_the_link() {
    let ctx = Context::default();
    let mut v = four_slides(
        &["hyperlink={{ show: 0, back: true }}", "", "", ""],
        r#"<CustomShow name="Back" slides={["three", "four"]} />"#,
    );
    v.go_to(0);
    v.set_view(View::Show);
    frame(&ctx, &mut v, Vec::new());
    press(&ctx, &mut v);
    assert_eq!(v.showing(), Some(2), "the custom show's first slide");
    frame(&ctx, &mut v, vec![right()]);
    assert_eq!(v.showing(), Some(3), "its second");
    frame(&ctx, &mut v, vec![right()]);
    assert_eq!(v.showing(), Some(0), "back on the slide that held the link");
    frame(&ctx, &mut v, vec![right()]);
    assert_eq!(v.showing(), Some(1), "and on in the show's own order");
}

/// A link to a custom show that does not come back ends the show after the custom show's last
/// slide.
#[test]
fn a_custom_show_link_without_return_ends_after_the_shows_last_slide() {
    let ctx = Context::default();
    let mut v = four_slides(
        &["hyperlink={{ show: 0 }}", "", "", ""],
        r#"<CustomShow name="On" slides={["three"]} />"#,
    );
    v.go_to(0);
    v.set_view(View::Show);
    frame(&ctx, &mut v, Vec::new());
    press(&ctx, &mut v);
    assert_eq!(v.showing(), Some(2));
    frame(&ctx, &mut v, vec![right()]);
    assert_eq!(v.showing(), None, "the end screen");
}

/// 「마지막으로 본 슬라이드」 goes back to the slide shown before the one holding the link, and
/// the jump back is a move of its own.
#[test]
fn the_last_slide_viewed_goes_back_to_the_slide_shown_before() {
    let ctx = Context::default();
    let mut v = four_slides(&["", "", r#"hyperlink={{ jump: "lastViewed" }}"#, ""], "");
    v.go_to(0);
    v.set_view(View::Show);
    frame(&ctx, &mut v, Vec::new());
    frame(&ctx, &mut v, vec![right()]);
    frame(&ctx, &mut v, vec![right()]);
    assert_eq!(v.showing(), Some(2));
    // The press is on the link of the slide on the screen, which comes on once it is drawn.
    let drawing = Instant::now() + Duration::from_secs(60);
    while v.show_waits() == Some(true) && Instant::now() < drawing {
        sleep(Duration::from_millis(2));
        frame(&ctx, &mut v, Vec::new());
    }
    press(&ctx, &mut v);
    assert_eq!(v.showing(), Some(1), "the slide viewed before the third");
}

/// With 「검은 화면으로 끝내기」 off, a link that ends the show ends it at once, with no end
/// screen.
#[test]
fn with_the_black_end_off_a_link_that_ends_the_show_leaves_it() {
    let ctx = Context::default();
    let package = linked("ppaction://hlinkshowjump?jump=endshow");
    let mut v = Viewer::default();
    v.open_imported(
        PackageOrigin::Memory(package.into()),
        &DESKTOP_READ_LIMITS,
        Some(app()),
    );
    v.change_settings(|s| s.end_black = false);
    v.go_to(0);
    v.set_view(View::Show);
    frame(&ctx, &mut v, Vec::new());
    press(&ctx, &mut v);
    assert_eq!(v.view(), View::Normal, "the show ended, no end screen");
}

#[test]
fn a_show_move_link_moves_the_show_and_does_not_step_it() {
    let (ctx, mut v) = shown("ppaction://hlinkshowjump?jump=endshow");
    assert_eq!(v.showing(), Some(0));
    press(&ctx, &mut v);
    // A click on bare slide would have stepped to the second slide; the link ends the show.
    assert_eq!(v.showing(), None);
}

#[test]
fn the_last_slide_viewed_goes_back_where_the_show_was() {
    let (ctx, mut v) = shown("ppaction://hlinkshowjump?jump=lastslideviewed");
    // Nothing viewed before the first slide: the link stays.
    press(&ctx, &mut v);
    assert_eq!(v.showing(), Some(0));
}

#[test]
fn a_macro_link_says_it_is_not_run_and_the_show_stays() {
    let (ctx, mut v) = shown("ppaction://macro?name=Module1.ShowTotals");
    let out = press(&ctx, &mut v);
    assert_eq!(v.showing(), Some(0), "the press did not step the show");
    let words = texts(&out);
    assert!(
        words
            .iter()
            .any(|t| t.contains("This link is set to run the macro “Module1.ShowTotals”.")),
        "{words:?}"
    );
    assert!(
        words.iter().any(|t| t == "The macro is not run"),
        "{words:?}"
    );
    // Escape closes the dialog and leaves the show where it was.
    let escape = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(&ctx, &mut v, vec![escape]);
    let out = frame(&ctx, &mut v, Vec::new());
    assert_eq!(v.view(), View::Show);
    assert_eq!(v.showing(), Some(0));
    assert!(
        !texts(&out).iter().any(|t| t == "The macro is not run"),
        "the dialog is closed"
    );
}

#[test]
fn a_frameless_show_hands_a_macro_link_to_the_host_and_draws_no_dialog() {
    let (ctx, mut v) = shown_in("ppaction://macro?name=Module1.ShowTotals", true);
    v.take_events();
    let out = press(&ctx, &mut v);
    assert_eq!(v.showing(), Some(0), "the press did not step the show");
    let told = v.take_events();
    assert!(
        told.iter().any(|e| matches!(
            e,
            FrameEvent::Link(l) if l.kind == "macro" && l.target == "Module1.ShowTotals"
        )),
        "{told:?}"
    );
    assert!(
        told.iter().any(|e| matches!(
            e,
            FrameEvent::ShowClicked(c) if c.action == "link"
        )),
        "{told:?}"
    );
    assert!(
        !texts(&out).iter().any(|t| t.contains("macro")),
        "the dialog is the host's to draw: {:?}",
        texts(&out)
    );
}

#[test]
fn a_press_on_a_frameless_show_is_told_and_a_secondary_press_asks_for_the_menu() {
    let (ctx, mut v) = shown_in("ppaction://hlinkshowjump?jump=nextslide", true);
    v.take_events();
    let at = pos2(300.0, 200.0);
    frame_at(&ctx, &mut v, vec![Event::PointerMoved(at)], 1.0);
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame_at(&ctx, &mut v, vec![button(true)], 1.1);
    frame_at(&ctx, &mut v, vec![button(false)], 1.2);
    let told = v.take_events();
    assert!(
        told.iter()
            .any(|e| matches!(e, FrameEvent::ShowMenu { x, y } if *x == 300.0 && *y == 200.0)),
        "{told:?}"
    );
}

#[test]
fn the_pointer_hides_when_it_rests_and_shows_again_when_it_moves() {
    let (ctx, mut v) = shown_in("ppaction://hlinkshowjump?jump=nextslide", true);
    let moved = |x: f32| vec![Event::PointerMoved(pos2(x, 200.0))];
    frame_at(&ctx, &mut v, moved(100.0), 1.0);
    let out = frame_at(&ctx, &mut v, moved(110.0), 1.5);
    assert_ne!(out.platform_output.cursor_icon, CursorIcon::None);
    assert!(!v.frame_state().show.expect("a show").idle);
    // Three seconds after the pointer last moved (the viewer's bars hide then) it is gone.
    let out = frame_at(&ctx, &mut v, Vec::new(), 5.0);
    assert_eq!(out.platform_output.cursor_icon, CursorIcon::None);
    assert!(v.frame_state().show.expect("a show").idle);
    let out = frame_at(&ctx, &mut v, moved(120.0), 5.5);
    assert_ne!(out.platform_output.cursor_icon, CursorIcon::None);
    assert!(!v.frame_state().show.expect("a show").idle);
    // A host that keeps the pointer visible sees no hiding.
    v.set_pointer_kept(true);
    let out = frame_at(&ctx, &mut v, Vec::new(), 10.0);
    assert_ne!(out.platform_output.cursor_icon, CursorIcon::None);
}

/// Whether the frame opened `url` in a new tab.
fn opened_url(out: &FullOutput, url: &str) -> bool {
    out.platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::OpenUrl(o) if o.url == url))
}

#[test]
fn a_frameless_viewer_opens_no_web_link_unless_the_host_says_so() {
    const URL: &str = "https://example.org/page";
    // By default the host decides: it is told, and the embed opens nothing.
    let (ctx, mut v) = shown_package(linked_to_web(URL), true, None);
    v.take_events();
    let out = press(&ctx, &mut v);
    assert!(!opened_url(&out, URL), "the embed opened a link by itself");
    let told = v.take_events();
    assert!(
        told.iter().any(|e| matches!(
            e,
            FrameEvent::Link(l) if l.kind == "url" && l.target == URL
        )),
        "{told:?}"
    );
    // With links "open" the viewer opens it as the framed viewer does, and still says so.
    let (ctx, mut v) = shown_package(linked_to_web(URL), true, Some(true));
    v.take_events();
    let mut opened = false;
    let button = |pressed| Event::PointerButton {
        pos: pos2(640.0, 400.0),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(&ctx, &mut v, vec![Event::PointerMoved(pos2(640.0, 400.0))]);
    for events in [vec![button(true)], vec![button(false)], Vec::new()] {
        opened |= opened_url(&frame(&ctx, &mut v, events), URL);
    }
    assert!(opened, "links open lets the viewer open the address");
    assert!(
        v.take_events()
            .iter()
            .any(|e| matches!(e, FrameEvent::Link(l) if l.target == URL)),
        "the host is told too"
    );
}

/// A press on `package`'s link shows a dialog saying `lines` (resource keys with their arguments
/// in the viewer's language) and leaves the show on its slide; Escape closes it and the show
/// stays.
fn told_and_not_run(package: Vec<u8>, lines: &[Message]) {
    let (ctx, mut v) = shown_package(package, false, None);
    let out = press(&ctx, &mut v);
    assert_eq!(v.showing(), Some(0), "the press did not step the show");
    let l10n = Localizer::new(v.language(), &resources());
    // A wrapped text breaks its lines where a space stood (the space that ends a line hangs
    // past the edge), so the words are read with each line break as the space it replaced.
    let words: Vec<String> = texts(&out).iter().map(|t| t.replace('\n', " ")).collect();
    for line in lines {
        let said = l10n.message(line);
        assert!(
            words.iter().any(|t| t.contains(said.as_str())),
            "{said:?} is not in {words:?}"
        );
    }
    let escape = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(&ctx, &mut v, vec![escape]);
    let out = frame(&ctx, &mut v, Vec::new());
    assert_eq!((v.view(), v.showing()), (View::Show, Some(0)));
    let first = l10n.message(&lines[0]);
    assert!(
        !texts(&out).iter().any(|t| t.contains(first.as_str())),
        "the dialog is closed"
    );
}

/// A program link and an object action link run nothing: each says what it was set to run, in
/// its own words, and the show stays.
#[test]
fn a_program_link_and_an_object_action_link_are_told_and_not_run() {
    let program = link_package(
        r#"r:id="rIdRun" action="ppaction://program""#,
        Some(
            r#"<Relationship Id="rIdRun" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="file:///C:/tools/run.exe" TargetMode="External"/>"#,
        ),
    );
    told_and_not_run(
        program,
        &[
            Message::new(
                keys::VIEWER_LINK_PROGRAM,
                Args::new().text("name", "run.exe"),
            ),
            Message::new(keys::VIEWER_LINK_PROGRAM_HINT, Args::new()),
        ],
    );
    let verb = linked("ppaction://ole?verb=0");
    told_and_not_run(
        verb,
        &[
            Message::new(keys::VIEWER_LINK_VERB, Args::new()),
            Message::new(keys::VIEWER_LINK_VERB_HINT, Args::new()),
        ],
    );
}
