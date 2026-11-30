//! The sound of a hyperlink in the show (viewer.md 「보기」 미디어): a link's sound (`a:snd`)
//! plays when it is pressed (`a:hlinkClick`) or the pointer comes onto it (`a:hlinkHover`), and a
//! link that is `endSnd` stops the sound that plays.

mod support;

use std::io::{Cursor, Write};
use std::sync::Arc;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use slideglance_viewer::media::HostCommand;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{View, Viewer};
use support::link_deck::{exported, rewrite};
use support::media::Recorder;
use support::{Framed, KITTEST_MARGIN, framed, scratch, settle, viewer_in};
use typecore_l10n::Language;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const SCREEN: (f32, f32) = (1280.0, 720.0);

/// Three bars across the slide, each a shape of its own: the left one plays a sound when it is
/// pressed, the middle one when the pointer comes onto it, the right one stops the sound.
fn package() -> Vec<u8> {
    let bar = |id: u32, left: u32, link: &str| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="bar {id}">{link}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{left}" y="2000000"/><a:ext cx="3600000" cy="2000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill></p:spPr></p:sp>"#
        )
    };
    let r = r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    let shapes = format!(
        "{}{}{}</p:spTree>",
        bar(
            901,
            300_000,
            &format!(
                r#"<a:hlinkClick {r} r:id="" action="ppaction://noaction"><a:snd r:embed="rIdSnd" name="click.wav"/></a:hlinkClick>"#
            )
        ),
        bar(
            902,
            4_300_000,
            &format!(
                r#"<a:hlinkHover {r} r:id="" action="ppaction://noaction"><a:snd r:embed="rIdSnd" name="click.wav"/></a:hlinkHover>"#
            )
        ),
        bar(
            903,
            8_300_000,
            &format!(r#"<a:hlinkClick {r} r:id="" action="ppaction://noaction" endSnd="1"/>"#)
        ),
    );
    let package = rewrite(exported(), |name, data| {
        let text = |data: Vec<u8>| String::from_utf8(data).expect("utf-8");
        match name {
            "ppt/slides/slide1.xml" => text(data).replacen("</p:spTree>", &shapes, 1).into_bytes(),
            "ppt/slides/_rels/slide1.xml.rels" => text(data)
                .replacen(
                    "</Relationships>",
                    r#"<Relationship Id="rIdSnd" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio" Target="../media/click.wav"/></Relationships>"#,
                    1,
                )
                .into_bytes(),
            "[Content_Types].xml" => text(data)
                .replacen(
                    "</Types>",
                    r#"<Default Extension="wav" ContentType="audio/x-wav"/></Types>"#,
                    1,
                )
                .into_bytes(),
            _ => data,
        }
    });
    let mut zip = ZipWriter::new_append(Cursor::new(package)).expect("an appendable package");
    zip.start_file(
        "ppt/media/click.wav",
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
    )
    .expect("an entry");
    zip.write_all(b"RIFF\x24\0\0\0WAVEfmt click")
        .expect("written");
    zip.finish().expect("a package").into_inner()
}

/// The slide the show fits to the window, inside the margin kittest leaves.
fn show_slide() -> Rect {
    let w = SCREEN.0 - 2.0 * KITTEST_MARGIN;
    let h = SCREEN.1 - 2.0 * KITTEST_MARGIN;
    let height = (w * 9.0 / 16.0).min(h);
    let width = height * 16.0 / 9.0;
    Rect::from_center_size(pos2(SCREEN.0 / 2.0, SCREEN.1 / 2.0), vec2(width, height))
}

/// The middle of the bar that starts `left` EMU from the slide's left edge.
fn bar_at(left: f32) -> Pos2 {
    let slide = show_slide();
    slide.min
        + vec2(
            (left + 1_800_000.0) / 12_192_000.0 * slide.width(),
            3_000_000.0 / 6_858_000.0 * slide.height(),
        )
}

fn press(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run_steps(4);
}

fn show(name: &str) -> (Harness<'static, Framed>, Recorder) {
    let dir = scratch(name);
    let file = dir.join("links.pptx");
    std::fs::write(&file, package()).unwrap();
    let mut viewer: Viewer = viewer_in(&dir);
    let recorder = Recorder::default();
    viewer.set_media_host(Arc::new(recorder.clone()));
    viewer.open_path(&file);
    support::opened(&mut viewer);
    viewer.go_to(0);
    viewer.set_view(View::Show);
    let mut h = framed(viewer, Language::Korean, SCREEN);
    settle(&mut h, |s| &s.viewer);
    (h, recorder)
}

fn starts(commands: &[HostCommand]) -> usize {
    commands
        .iter()
        .filter(|c| matches!(c, HostCommand::Start { .. }))
        .count()
}

fn stops(commands: &[HostCommand]) -> usize {
    commands
        .iter()
        .filter(|c| matches!(c, HostCommand::Stop { .. }))
        .count()
}

/// A link plays its sound when it is pressed, another when the pointer comes onto it, and a
/// link that is `endSnd` stops the sound that plays.
#[test]
fn a_links_sound_plays_on_a_press_or_on_the_pointer_and_end_snd_stops_it() {
    let (mut h, recorder) = show("rules-e-link-sound");
    {
        let deck = h.state().viewer.presentation().expect("a deck");
        let sound = slideglance_playback::SlideSound::read(deck, 0);
        assert_eq!(
            sound.clicks.len(),
            2,
            "two links on click: {:?}",
            sound.clicks
        );
        assert_eq!(
            sound.hovers.len(),
            1,
            "one link on hover: {:?}",
            sound.hovers
        );
    }
    recorder.take();
    // The pointer coming onto the middle bar plays its sound; a press on it does not play it
    // again by being a press.
    let over = bar_at(4_300_000.0);
    h.event(Event::PointerMoved(over - vec2(3.0, 0.0)));
    h.step();
    h.event(Event::PointerMoved(over));
    h.run_steps(4);
    let hovered = recorder.take();
    assert_eq!(
        starts(&hovered),
        1,
        "the pointer started the sound: {hovered:?}"
    );
    // The pointer leaves for the empty slide and the sound that is playing goes on.
    h.event(Event::PointerMoved(show_slide().min + vec2(40.0, 20.0)));
    h.run_steps(4);
    recorder.take();
    // A press on the left bar plays its sound.
    press(&mut h, bar_at(300_000.0));
    let pressed = recorder.take();
    assert_eq!(
        starts(&pressed),
        1,
        "the press started the sound: {pressed:?}"
    );
    // A press on the right bar, an endSnd link, stops the sound that plays.
    press(&mut h, bar_at(8_300_000.0));
    let ended = recorder.take();
    assert!(
        stops(&ended) >= 1,
        "the endSnd link stopped the sound: {ended:?}"
    );
    assert_eq!(starts(&ended), 0, "and played none");
}
