//! Links pressed in the slide show, end to end: the canvas's test deck exported to PPTX with a
//! linked shape over the whole of its first slide, opened, shown, and pressed with the pointer.

use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

#[path = "../../slideglance-canvas/tests/common/mod.rs"]
mod common;
mod drawn;

use drawn::texts;
use egui::{Context, Event, FullOutput, Key, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};
use slideglance_doc::ENTRY;
use slideglance_font::AppFonts;
use slideglance_pptx::PackageOrigin;
use slideglance_session::Session;
use slideglance_viewer::{DESKTOP_READ_LIMITS, View, Viewer};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

fn app() -> Arc<AppFonts> {
    common::app_fonts()
}

/// The test deck as a PPTX, its first slide covered by a rectangle whose click runs `action`.
fn linked(action: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let files = slideglance_doc::read_folder(&folder).expect("the deck reads");
    let package = slideglance_doc::export_pptx(&files, ENTRY, Some(&app())).expect("exported");
    let mut zip = ZipArchive::new(Cursor::new(package)).expect("a package");
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("an entry");
        let name = entry.name().expect("a name").into_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).expect("read");
        if name == "ppt/slides/slide1.xml" {
            let cover = format!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="900" name="link"><a:hlinkClick xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="" action="{action}"/></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="12192000" cy="6858000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"><a:alpha val="1000"/></a:srgbClr></a:solidFill></p:spPr></p:sp></p:spTree>"#
            );
            let text = String::from_utf8(data).expect("utf-8");
            assert!(text.contains("</p:spTree>"), "a shape tree");
            data = text.replacen("</p:spTree>", &cover, 1).into_bytes();
        }
        out.start_file(
            name,
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .expect("an entry");
        out.write_all(&data).expect("written");
    }
    out.finish().expect("a package").into_inner()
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
    let ctx = Context::default();
    let package = linked(action);
    if let Err(e) = Session::view_pptx(
        PackageOrigin::Memory(package.clone().into()),
        &DESKTOP_READ_LIMITS,
        Some(app()),
    ) {
        panic!("the linked deck does not open: {e:?}");
    }
    let mut v = Viewer::default();
    v.open_pptx(
        PackageOrigin::Memory(package.into()),
        &DESKTOP_READ_LIMITS,
        Some(app()),
    );
    assert_eq!(v.message(), None);
    v.go_to(0);
    v.set_view(View::Show);
    frame(&ctx, &mut v, Vec::new());
    (ctx, v)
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
