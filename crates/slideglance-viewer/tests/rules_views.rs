//! Rules of the normal view and the slide sorter (viewer.md 「보기」): a zoom stays when the
//! window goes to another slide, and a link on a slide is pressed in the show only.

mod support;

use egui::accesskit::Role;
use egui::{Event, Modifiers, OutputCommand, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_panels::keys::VIEWER_SLIDES_SHOWN;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{View, resources};
use support::link_deck::link_package;
use support::show::viewer;
use support::{Framed, framed, scratch, settle, viewer_in};
use typecore_canvas::Zoom;
use typecore_commands::CoreCommand;
use typecore_l10n::{Args, Language, Localizer};

const WEB_ADDRESS: &str = "https://example.org/page";

/// The viewer of `dir` with the test deck's first slide covered by a shape that opens
/// [`WEB_ADDRESS`], in a window of 1280 by 800.
fn linked_window(name: &str) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let package = link_package(
        r#"r:id="rIdWeb""#,
        Some(&format!(
            r#"<Relationship Id="rIdWeb" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{WEB_ADDRESS}" TargetMode="External"/>"#
        )),
    );
    let file = dir.join("linked.pptx");
    std::fs::write(&file, package).unwrap();
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&file);
    support::opened(&mut viewer);
    let mut h = framed(viewer, Language::Korean, (1296.0, 816.0));
    settle(&mut h, |s| &s.viewer);
    h
}

/// A press of the primary button at `at`, and whether any frame of it opened [`WEB_ADDRESS`].
fn press_opens_the_address(h: &mut Harness<'static, Framed>, at: Pos2) -> bool {
    let mut opened = false;
    let mut step = |h: &mut Harness<'static, Framed>| {
        h.step();
        opened |= h
            .output()
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, OutputCommand::OpenUrl(o) if o.url == WEB_ADDRESS));
    };
    h.event(Event::PointerMoved(at));
    step(h);
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        step(h);
    }
    for _ in 0..4 {
        step(h);
    }
    opened
}

/// A press on a link opens it in the slide show; in the normal view and in the slide sorter it
/// opens nothing.
#[test]
fn a_link_is_pressed_in_the_show_only() {
    let l10n = Localizer::new(Language::Korean, &resources());
    let first = l10n
        .text_with(VIEWER_SLIDES_SHOWN, &Args::new().number("number", 1.0))
        .as_str()
        .to_owned();

    let mut h = linked_window("rules-views-link-normal");
    let slide = h.get_by_label(&first).rect().center();
    assert!(
        !press_opens_the_address(&mut h, slide),
        "the normal view opened a link"
    );

    let mut h = linked_window("rules-views-link-sorter");
    h.state_mut().viewer.set_view(View::Sorter);
    settle(&mut h, |s| &s.viewer);
    let tile = h
        .query_all_by_role(Role::ListItem)
        .next()
        .expect("the sorter's first preview")
        .rect()
        .center();
    assert!(
        !press_opens_the_address(&mut h, tile),
        "the sorter opened a link"
    );

    // The same press opens it in the show: the two refusals above are the views'.
    let mut h = linked_window("rules-views-link-show");
    h.state_mut().viewer.go_to(0);
    h.state_mut().viewer.set_view(View::Show);
    settle(&mut h, |s| &s.viewer);
    assert!(
        press_opens_the_address(&mut h, Pos2::new(640.0, 400.0)),
        "the show opened the link"
    );
}

/// A zoom is the window's: going to another slide keeps its scale.
#[test]
fn a_zoom_stays_when_the_window_goes_to_another_slide() {
    let mut h = linked_window("rules-views-zoom");
    let ctx = h.ctx.clone();
    assert_eq!(viewer(&h).canvas().zoom, Zoom::Fit);
    for _ in 0..2 {
        h.state_mut()
            .viewer
            .run(&ctx, Command::Core(CoreCommand::ZoomIn));
    }
    settle(&mut h, |s| &s.viewer);
    let Zoom::Scale(scale) = viewer(&h).canvas().zoom else {
        panic!("a zoom in left the slide fitted");
    };
    for slide in [1, 2, 0] {
        h.state_mut().viewer.go_to(slide);
        settle(&mut h, |s| &s.viewer);
        assert_eq!(viewer(&h).slide(), slide);
        assert_eq!(
            viewer(&h).canvas().zoom,
            Zoom::Scale(scale),
            "slide {slide} drawn at the scale of the slide before it"
        );
    }
    h.state_mut()
        .viewer
        .run(&ctx, Command::Product(ViewerCommand::Next));
    settle(&mut h, |s| &s.viewer);
    assert_eq!(viewer(&h).canvas().zoom, Zoom::Scale(scale));
}
