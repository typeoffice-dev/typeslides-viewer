//! The sound of a hyperlink in the show (viewer.md 「보기」 미디어): a link's sound (`a:snd`)
//! plays when it is pressed (`a:hlinkClick`) or the pointer comes onto it (`a:hlinkHover`), and a
//! link that is `endSnd` stops the sound that plays.

use crate::support;

use std::io::{Cursor, Write};
use std::sync::Arc;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use support::link_deck::{exported, rewrite};
use support::media::Recorder;
use support::{Framed, KITTEST_MARGIN, framed, scratch, settle, viewer_in};
use typecore_app::opening::OpeningCore;
use typecore_l10n::Language;
use typeslides_viewer::media::HostCommand;
use typeslides_viewer::{View, Viewer};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const SCREEN: (f32, f32) = (1280.0, 720.0);

/// One of three bars across the slide, a shape of its own `left` EMU from the slide's left edge
/// that holds `link`.
fn bar(id: u32, left: u32, link: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="bar {id}">{link}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{left}" y="2000000"/><a:ext cx="3600000" cy="2000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill></p:spPr></p:sp>"#
    )
}

/// The namespace the links name their relationships in.
const R: &str = r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// The left bar plays a sound when it is pressed, the middle one when the pointer comes onto it,
/// the right one stops the sound.
fn package() -> Vec<u8> {
    let r = R;
    with_bars(&format!(
        "{}{}{}",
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
    ))
}

/// The left bar goes to the next slide with a sound when it is pressed, the middle one when the
/// pointer comes onto it.
fn moving() -> Vec<u8> {
    let link = |element: &str| {
        format!(
            r#"<a:{element} {R} r:id="" action="ppaction://hlinkshowjump?jump=nextslide"><a:snd r:embed="rIdSnd" name="click.wav"/></a:{element}>"#
        )
    };
    with_bars(&format!(
        "{}{}",
        bar(901, 300_000, &link("hlinkClick")),
        bar(902, 4_300_000, &link("hlinkHover")),
    ))
}

/// The test deck exported to PPTX, `bars` on its first slide and the sound its links name beside
/// it.
fn with_bars(bars: &str) -> Vec<u8> {
    let shapes = format!("{bars}</p:spTree>");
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

fn show(name: &str, package: Vec<u8>) -> (Harness<'static, Framed>, Recorder) {
    let dir = scratch(name);
    let file = dir.join("links.pptx");
    std::fs::write(&file, package).unwrap();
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
    let (mut h, recorder) = show("rules-e-link-sound", package());
    {
        let deck = h.state().viewer.presentation().expect("a deck");
        let sound = typeslides_playback::SlideSound::read(deck, 0);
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

/// A link that moves the show plays its own sound with the move, whether a press or the pointer
/// followed it, and the sound plays on over the slide the show came to.
#[test]
fn the_sound_of_a_link_that_moves_the_show_plays_on_over_the_slide_it_leads_to() {
    for (name, left, pressed) in [
        ("rules-e-link-sound-pressed", 300_000.0, true),
        ("rules-e-link-sound-pointed", 4_300_000.0, false),
    ] {
        let (mut h, recorder) = show(name, moving());
        recorder.take();
        h.event(Event::PointerMoved(show_slide().min + vec2(40.0, 20.0)));
        h.step();
        match pressed {
            true => press(&mut h, bar_at(left)),
            false => {
                h.event(Event::PointerMoved(bar_at(left)));
                h.run_steps(4);
            }
        }
        settle(&mut h, |s| &s.viewer);
        assert_eq!(
            h.state().viewer.showing(),
            Some(1),
            "{name}: the next slide"
        );
        let commands = recorder.take();
        assert_eq!(starts(&commands), 1, "{name}: {commands:?}");
        assert_eq!(stops(&commands), 0, "{name}: {commands:?}");
    }
}

/// Presses the bar at `at`. Each of `frames` is the time after the frame that read the press at
/// which another frame is drawn, the last of them the one that reads the release; none reads the
/// release with the press.
fn press_over(h: &mut Harness<'static, Framed>, at: Pos2, frames: &[f64]) {
    h.event(Event::PointerMoved(at));
    h.step();
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(button(true));
    if let Some((last, held)) = frames.split_last() {
        h.step();
        let pressed = h.ctx.input(|i| i.time);
        for time in held {
            h.input_mut().time = Some(pressed + time);
            h.step();
        }
        h.input_mut().time = Some(pressed + last);
    }
    h.event(button(false));
    h.step();
    h.input_mut().time = None;
    h.run_steps(4);
}

/// The sounds a press over `frames` ([`press_over`]) starts on the bar that plays one.
fn sounds_over(frames: &[f64]) -> usize {
    let (mut h, recorder) = show("rules-e-link-sound-frames", package());
    recorder.take();
    press_over(&mut h, bar_at(300_000.0), frames);
    starts(&recorder.take())
}

/// A quick click plays the sound when the frame that read its press took longer than a click
/// lasts, and a press held over several frames plays none.
#[test]
fn a_click_over_a_slow_frame_plays_the_sound_and_a_held_press_does_not() {
    for frames in [&[][..], &[0.1], &[0.79], &[0.81], &[1.0], &[3.0]] {
        assert_eq!(sounds_over(frames), 1, "a click over {frames:?}");
    }
    for frames in [&[0.1, 0.9][..], &[0.5, 1.0, 1.5, 2.0]] {
        assert_eq!(sounds_over(frames), 0, "a press held over {frames:?}");
    }
}
