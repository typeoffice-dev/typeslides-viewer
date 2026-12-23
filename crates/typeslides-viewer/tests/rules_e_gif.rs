//! A show draws an animated GIF at the frame the time since its slide started reaches (viewer.md
//! 「보기」 움직이는 GIF).

use crate::support;

use std::time::Duration;

use egui::{Pos2, Rect, pos2, vec2};
use support::{KITTEST_MARGIN, framed_stepping, scratch, viewer_in};
use typecore_app::opening::OpeningCore;
use typecore_l10n::Language;
use typeslides_viewer::{View, Viewer};

const SCREEN: (f32, f32) = (1280.0, 720.0);

/// A 1 by 1 pixel GIF of red then blue, half a second each, looping without end.
fn blink() -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend([1, 0, 1, 0, 0x80, 0, 0]);
    out.extend([255, 0, 0, 0, 0, 255]);
    out.extend([0x21, 0xFF, 0x0B]);
    out.extend(b"NETSCAPE2.0");
    out.extend([3, 1, 0, 0, 0]);
    for lzw in [[0x44, 0x01], [0x4C, 0x01]] {
        out.extend([0x21, 0xF9, 0x04, 0x00, 50, 0, 0, 0]);
        out.extend([0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
        out.extend([2, 2, lzw[0], lzw[1], 0]);
    }
    out.push(0x3B);
    out
}

const SLIDE: &str = r#"import { Picture, Slide, Title } from "@typeslides/components";

export default function Clip() {
  return (
    <Slide layout="title-content" key="clip">
      <Title>Blink</Title>
      <Picture key="blink" src="img/blink.gif" geometry="rect" descr="Blink"
               frame={{ x: "8cm", y: "5cm", width: "16cm", height: "9cm" }} />
    </Slide>
  );
}
"#;

/// The slide the show fits to the window, inside the margin kittest leaves.
fn show_slide() -> Rect {
    let w = SCREEN.0 - 2.0 * KITTEST_MARGIN;
    let h = SCREEN.1 - 2.0 * KITTEST_MARGIN;
    let height = (w * 9.0 / 16.0).min(h);
    let width = height * 16.0 / 9.0;
    Rect::from_center_size(pos2(SCREEN.0 / 2.0, SCREEN.1 / 2.0), vec2(width, height))
}

#[test]
fn a_show_draws_the_gif_frame_the_time_since_the_slide_started_reaches() {
    let dir = scratch("rules-e-gif");
    let root = support::media::write(&dir, "deck");
    std::fs::write(root.join("slides/clip.tsx"), SLIDE).unwrap();
    std::fs::write(root.join("img/blink.gif"), blink()).unwrap();
    let mut viewer: Viewer = viewer_in(&dir);
    viewer.open_path(&root);
    support::opened(&mut viewer);
    viewer.go_to(0);
    viewer.set_view(View::Show);
    let mut h = framed_stepping(viewer, Language::Korean, SCREEN, 0.25);
    let slide = show_slide();
    let at: Pos2 = slide.min + vec2(0.472 * slide.width(), 0.4987 * slide.height());
    let colour = |h: &mut egui_kittest::Harness<'static, support::Framed>| {
        let image = h.render().expect("the frame renders");
        let [r, _, b, _] = image.get_pixel(at.x as u32, at.y as u32).0;
        match (r > 200 && b < 60, b > 200 && r < 60) {
            (true, _) => 'r',
            (_, true) => 'b',
            _ => '?',
        }
    };
    // The picture is decoded off the frame: the frames wait for it to land, a while of the
    // machine's time and not of the show's.
    let mut landed = false;
    for _ in 0..200 {
        h.step();
        if colour(&mut h) != '?' {
            landed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(landed, "the picture lands");
    let mut seen = String::new();
    for _ in 0..16 {
        h.step();
        seen.push(colour(&mut h));
    }
    assert!(
        seen.len() >= 8 && seen.contains('r') && seen.contains('b') && !seen.contains('?'),
        "the picture is drawn in both frames' colours: {seen}"
    );
    let changes = seen.as_bytes().windows(2).filter(|w| w[0] != w[1]).count();
    assert!(changes >= 3, "the frames follow the clock, looping: {seen}");
}
