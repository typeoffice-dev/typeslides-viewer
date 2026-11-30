//! The show's camera and the end of the show's media (viewer.md 「보기」 미디어): the cameo
//! shape's camera stands where its shape does, is taken away on another slide and at the show's
//! end, nothing is recorded, and every media playing stops when the show ends. The host is a
//! recorder that plays nothing.

mod support;

use std::path::Path;
use std::sync::Arc;

use egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::Harness;
use slideglance_doc::ENTRY;
use slideglance_session::SlidesSession;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::media::HostCommand;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{View, Viewer};
use support::link_deck::{exported, rewrite, with_presentation_properties};
use support::media::{CLIP, Recorder, TONE};
use support::{Framed, framed, scratch, settle, viewer_in};
use typecore_l10n::Language;
use typecore_session::Session;

const SCREEN: (f32, f32) = (1280.0, 720.0);

/// A cameo placeholder, a camera feed shape, 10 cm from the slide's left and 5 cm from its top,
/// 10 by 7.5 cm (EMU).
const CAMEO: &str = r#"<p:pic><p:nvPicPr><p:cNvPr id="901" name="Camera 1"/><p:cNvPicPr/><p:nvPr><p:ph idx="13"><p:extLst><p:ext uri="{36D7E6B4-6F1F-4D5E-8C1D-7D9F0D0A7F14}"><p232:phTypeExt xmlns:p232="http://schemas.microsoft.com/office/powerpoint/2023/02/main"><p232:type><p232:cameo/></p232:type></p232:phTypeExt></p:ext></p:extLst></p:ph></p:nvPr></p:nvPicPr><p:blipFill/><p:spPr><a:xfrm><a:off x="3600000" y="1800000"/><a:ext cx="3600000" cy="2700000"/></a:xfrm></p:spPr></p:pic></p:spTree>"#;

/// The show of the test deck whose first slide holds a cameo, over a recording host.
fn cameo_show(dir: &Path) -> (Harness<'static, Framed>, Recorder) {
    let package = rewrite(exported(), |name, data| {
        if name != "ppt/slides/slide1.xml" {
            return data;
        }
        let text = String::from_utf8(data).expect("utf-8");
        text.replacen("</p:spTree>", CAMEO, 1).into_bytes()
    });
    let file = dir.join("cameo.pptx");
    std::fs::write(&file, package).unwrap();
    let mut viewer = viewer_in(dir);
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

/// The camera commands of `commands`: the rectangle each puts the feed at, `None` for one that
/// takes it away.
fn cameras(commands: &[HostCommand]) -> Vec<Option<egui::Rect>> {
    commands
        .iter()
        .filter_map(|c| match c {
            HostCommand::Camera { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

fn run(h: &mut Harness<'static, Framed>, command: Command) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(&ctx, command), "{command:?}");
    h.run_steps(4);
}

/// The cameo shape's camera stands where its shape does on the slide, in points of the window.
#[test]
fn the_cameo_shows_the_camera_where_its_shape_stands() {
    let dir = scratch("rules-media-cameo-place");
    let (_h, recorder) = cameo_show(&dir);
    let commands = recorder.take();
    let placed = cameras(&commands);
    // The slide fits the window inside kittest's margin and stands centred.
    let inside = egui::Rect::from_min_size(
        pos2(support::KITTEST_MARGIN, support::KITTEST_MARGIN),
        egui::vec2(
            SCREEN.0 - 2.0 * support::KITTEST_MARGIN,
            SCREEN.1 - 2.0 * support::KITTEST_MARGIN,
        ),
    );
    let height = (inside.width() * 6_858_000.0 / 12_192_000.0).min(inside.height());
    let slide = egui::Rect::from_center_size(
        inside.center(),
        egui::vec2(height * 12_192_000.0 / 6_858_000.0, height),
    );
    let scale = slide.width() / 12_192_000.0;
    let expected = egui::Rect::from_min_size(
        slide.min + egui::vec2(3_600_000.0 * scale, 1_800_000.0 * scale),
        egui::vec2(3_600_000.0 * scale, 2_700_000.0 * scale),
    );
    let last = placed
        .last()
        .copied()
        .flatten()
        .expect("the camera is placed");
    assert!(
        (last.min - expected.min).abs().max_elem() < 2.0
            && (last.size() - expected.size()).abs().max_elem() < 2.0,
        "the camera stands at {last:?}, the shape at {expected:?}"
    );
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Camera { slide: 0, spid, .. } if spid == "901")),
        "{commands:?}"
    );
}

/// The camera is taken away when the show goes to another slide and when it ends; it is only
/// ever shown, never recorded or saved: the host is given no media to play.
#[test]
fn the_camera_goes_with_the_slide_and_with_the_show_and_records_nothing() {
    let dir = scratch("rules-media-cameo-away");
    let (mut h, recorder) = cameo_show(&dir);
    recorder.take();
    run(&mut h, Command::Product(ViewerCommand::Next));
    let commands = recorder.take();
    assert_eq!(cameras(&commands), vec![None], "{commands:?}");
    run(&mut h, Command::Product(ViewerCommand::Previous));
    let commands = recorder.take();
    assert!(
        matches!(cameras(&commands).as_slice(), [Some(_)]),
        "back on the slide the camera comes again: {commands:?}"
    );
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    let commands = recorder.take();
    assert_eq!(
        cameras(&commands),
        vec![None],
        "the show's end: {commands:?}"
    );
    assert!(
        commands
            .iter()
            .all(|c| matches!(c, HostCommand::Camera { .. })),
        "the host is asked for nothing but the camera: {commands:?}"
    );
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

fn centre((x, y, w, h): (f32, f32, f32, f32)) -> Pos2 {
    let scale = SCREEN.0 / 33.867;
    pos2((x + w / 2.0) * scale, (y + h / 2.0) * scale)
}

/// The show's end stops every media that plays, a video and a sound together.
#[test]
fn the_end_of_the_show_stops_every_media_playing() {
    let dir = scratch("rules-media-end-all");
    let root = support::media::write(&dir, "deck");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let mut viewer = Viewer::new(Session::view_files(
        files,
        ENTRY,
        Some(support::common::app_fonts()),
    ));
    viewer.set_app_data(support::app_data(&dir));
    let recorder = Recorder::default();
    viewer.set_media_host(Arc::new(recorder.clone()));
    viewer.set_view(View::Show);
    let mut h = framed(viewer, Language::Korean, SCREEN);
    settle(&mut h, |s| &s.viewer);
    press(&mut h, centre(CLIP));
    press(&mut h, centre(TONE));
    assert_eq!(h.state().viewer.show_media().len(), 2, "both play");
    recorder.take();
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    let commands = recorder.take();
    let stopped = commands
        .iter()
        .filter(|c| matches!(c, HostCommand::Stop { .. }))
        .count();
    assert_eq!(stopped, 2, "both are stopped: {commands:?}");
    assert!(h.state().viewer.show_media().is_empty());
}

/// The media deck as a PPTX file in `dir` whose presentation properties hold `show_pr`, and
/// whose first slide keeps its `p:timing` unless `timing` is off.
fn media_pptx(dir: &Path, show_pr: &str, timing: bool) -> std::path::PathBuf {
    let root = support::media::write(dir, "deck");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let package = slideglance_doc::export_pptx(&files, ENTRY, Some(&support::common::app_fonts()))
        .expect("exported");
    let package = rewrite(package, |name, data| {
        if timing || name != "ppt/slides/slide1.xml" {
            return data;
        }
        let text = String::from_utf8(data).expect("utf-8");
        let from = text.find("<p:timing").expect("the slide has timing");
        let to = text.find("</p:timing>").expect("the timing ends") + "</p:timing>".len();
        format!("{}{}", &text[..from], &text[to..]).into_bytes()
    });
    let file = dir.join("media.pptx");
    std::fs::write(&file, with_presentation_properties(package, show_pr)).unwrap();
    file
}

/// The show of the media deck as a PPTX file, over a recording host.
fn media_show(name: &str, show_pr: &str, timing: bool) -> (Harness<'static, Framed>, Recorder) {
    let dir = scratch(name);
    let file = media_pptx(&dir, show_pr, timing);
    let mut viewer = viewer_in(&dir);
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

/// The media controls over a video the show plays, in a show whose properties are `show_pr`:
/// whether the 「일시 중지」 button stands over the video.
fn controls_over_the_video(name: &str, show_pr: &str) -> bool {
    let (mut h, _) = media_show(name, show_pr, true);
    press(&mut h, centre(CLIP));
    assert_eq!(h.state().viewer.show_media().len(), 1, "the video plays");
    let at = centre(CLIP);
    h.event(Event::PointerMoved(pos2(at.x - 3.0, at.y)));
    h.step();
    h.event(Event::PointerMoved(at));
    h.run_steps(4);
    use egui_kittest::kittest::Queryable;
    h.query_by_label("일시 중지").is_some()
}

/// The media controls stand over the media playing unless the presentation turns them off
/// (`p14:showMediaCtrls` with 0): one presentation, both ways.
#[test]
fn a_presentation_can_turn_the_media_controls_off() {
    let on = controls_over_the_video(
        "rules-media-controls-on",
        "<p:showPr><p:sldAll/></p:showPr>",
    );
    let off = controls_over_the_video(
        "rules-media-controls-off",
        r#"<p:showPr><p:sldAll/><p:extLst><p:ext uri="{2FDB2607-1784-4EEB-B798-7EB5836EED8A}"><p14:showMediaCtrls xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="0"/></p:ext></p:extLst></p:showPr>"#,
    );
    assert!(
        on,
        "the controls stand over the video unless they are turned off"
    );
    assert!(!off, "the presentation turned them off");
}

/// A media shape with no trigger sequence, only its `ppaction://media` hyperlink, plays on a
/// press and pauses on the next.
#[test]
fn a_media_with_no_trigger_plays_and_pauses_by_its_hyperlink() {
    let (mut h, recorder) = media_show(
        "rules-media-no-trigger",
        "<p:showPr><p:sldAll/></p:showPr>",
        false,
    );
    {
        use slideglance_playback::{SlideSound, SlideTimeline};
        let deck = h.state().viewer.presentation().expect("a deck");
        assert!(
            SlideTimeline::read(deck, 0).map_or(true, |t| t.trigger_shapes().is_empty()),
            "no trigger sequence"
        );
        let sound = SlideSound::read(deck, 0);
        assert!(
            sound.clicks.values().any(|c| c.media),
            "a ppaction://media hyperlink: {:?}",
            sound.clicks
        );
    }
    recorder.take();
    press(&mut h, centre(CLIP));
    let commands = recorder.take();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Start { .. })),
        "the press plays the video: {commands:?}"
    );
    press(&mut h, centre(CLIP));
    let commands = recorder.take();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, HostCommand::Pause { .. })),
        "the next press pauses it: {commands:?}"
    );
    assert_eq!(
        h.state().viewer.showing(),
        Some(0),
        "the presses did not step on"
    );
}
