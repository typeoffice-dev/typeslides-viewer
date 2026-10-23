//! Times the slide show's frames on this machine: the viewer drawn headless at a screen of
//! `--width` by `--height` points and `--ppp` pixels a point, the show started on a PPTX and
//! stepped every `--every` ms of input time for `--presses` presses, each frame 16 ms of input
//! time after the last, then pressed back `--back` times as often. Prints the frames' times by
//! the show's position, the first frame of each press back, and what the played cache
//! rasterised and composed.
//!
//!   SLIDEGLANCE_FONTS=<app font set> cargo run --release -p slideglance-viewer \
//!     --example show_frames -- <deck.pptx> [--ppp 2] [--presses 12] [--every 1600] [--back 0]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use egui::{Context, Event, Key, Modifiers, RawInput, Rect, ViewportId, pos2, vec2};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_playback::Position;
use slideglance_pptx::PackageOrigin;
use slideglance_session::Session;
use slideglance_viewer::{READ_LIMITS, View, Viewer};

fn arg(name: &str, default: f64) -> f64 {
    let all: Vec<String> = std::env::args().collect();
    all.iter()
        .position(|a| a == name)
        .and_then(|i| all.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn spread(mut xs: Vec<f64>) -> String {
    xs.sort_by(f64::total_cmp);
    let at = |q: f64| xs[((q * xs.len() as f64) as usize).min(xs.len() - 1)];
    format!(
        "n {} median {:.1} p90 {:.1} max {:.1} ms; over 16.7: {}",
        xs.len(),
        at(0.5),
        at(0.9),
        xs[xs.len() - 1],
        xs.iter().filter(|x| **x > 16.7).count()
    )
}

fn main() {
    let deck = PathBuf::from(std::env::args().nth(1).expect("a PPTX file"));
    let fonts = std::env::var_os("SLIDEGLANCE_FONTS").expect("SLIDEGLANCE_FONTS");
    let fonts = Arc::new(AppFonts::new(DirectorySource::new(PathBuf::from(fonts))).expect("fonts"));
    let session =
        Session::view_pptx(PackageOrigin::File(deck), &READ_LIMITS, Some(fonts)).expect("deck");
    let mut v = Viewer::new(session);
    let (w, h, ppp) = (
        arg("--width", 1280.0),
        arg("--height", 800.0),
        arg("--ppp", 2.0),
    );
    let presses = arg("--presses", 12.0) as u32;
    let every = arg("--every", 1600.0);
    let ctx = Context::default();
    let mut time = 0.0;
    let frame = |v: &mut Viewer, events: Vec<Event>, time: f64| {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(w as f32, h as f32),
            )),
            time: Some(time / 1000.0),
            events,
            ..RawInput::default()
        };
        input
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(ppp as f32);
        let start = Instant::now();
        let mut out = ctx.run_ui(input, |ui| v.show(ui));
        out.textures_delta.clear();
        start.elapsed().as_secs_f64() * 1000.0
    };
    v.set_view(View::Show);
    for _ in 0..10 {
        time += 16.0;
        frame(&mut v, Vec::new(), time);
    }
    let key = |pressed| Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let mut times = Vec::new();
    // Each frame's time with where the show stood: the slide and whether it was coming in.
    let mut by: BTreeMap<String, Vec<f64>> = Default::default();
    // The layers and items rasterised at each position, summed over its frames.
    let mut drawn: BTreeMap<String, (u64, u64)> = Default::default();
    let place = |v: &Viewer| match v.show_position() {
        Some(Position::Transition { slide, .. }) => format!("into {}", slide + 1),
        Some(Position::Step { slide, step, .. }) => format!("{} step {step}", slide + 1),
        _ => "end".to_owned(),
    };
    for _ in 0..presses {
        time += 16.0;
        let at = place(&v);
        let was = v.canvas().played().work();
        let ms = frame(&mut v, vec![key(true), key(false)], time);
        let now = v.canvas().played().work();
        let d = drawn.entry(at.clone()).or_default();
        (d.0, d.1) = (d.0 + now.layers - was.layers, d.1 + now.items - was.items);
        times.push(ms);
        by.entry(at).or_default().push(ms);
        let until = time + every;
        while time < until {
            time += 16.0;
            let at = place(&v);
            let was = v.canvas().played().work();
            let ms = frame(&mut v, Vec::new(), time);
            let now = v.canvas().played().work();
            let d = drawn.entry(at.clone()).or_default();
            (d.0, d.1) = (d.0 + now.layers - was.layers, d.1 + now.items - was.items);
            times.push(ms);
            by.entry(at).or_default().push(ms);
        }
    }
    // Then a press back every `--every` ms, `--back` times: the first frame of each.
    let mut back = Vec::new();
    for _ in 0..arg("--back", 0.0) as u32 {
        let until = time + every;
        while time < until {
            time += 16.0;
            frame(&mut v, Vec::new(), time);
        }
        time += 16.0;
        let left = |pressed| Event::Key {
            key: Key::ArrowLeft,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let (pw, cw) = (v.canvas().played().work(), v.canvas().cache().work());
        let ms = frame(&mut v, vec![left(true), left(false)], time);
        let (pa, ca) = (v.canvas().played().work(), v.canvas().cache().work());
        eprintln!(
            "BACK {:?} {ms:.0} ms played layers {} prepared-before {} cache drawn {} rastered {}",
            v.show_position(),
            pa.layers - pw.layers,
            pw.prepared,
            ca.drawn - cw.drawn,
            ca.rastered - cw.rastered
        );
        back.push(ms);
    }
    if !back.is_empty() {
        println!("first frames back: {}", spread(back));
    }
    for (at, ms) in &by {
        if at.starts_with("into") || ms.iter().any(|m| *m > 8.0) {
            let (layers, items) = drawn.get(at).copied().unwrap_or_default();
            println!(
                "{at}: {}; rasterised {layers} layers, {items} items",
                spread(ms.clone())
            );
        }
    }
    let work = v.canvas().played().work();
    println!("frames at {w}x{h} pt, {ppp} px/pt: {}", spread(times));
    println!(
        "played positions {}, layers rasterised {}, items in them {}, layers composed {}",
        work.played, work.layers, work.items, work.composed
    );
}
