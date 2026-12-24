//! Rules of document variants (viewer.md 「문서 변형」) the show follows.

use crate::support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::Context;
use support::{deck_in, framed, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::opening::OpeningCore;
use typecore_l10n::Language;
use typeslides_doc::{Axis, VariantSelection};
use typeslides_viewer::settings::ToolsBar;
use typeslides_viewer::{View, Viewer};

const CONFIG: &str = r#"{
  "variants": {
    "size": [
      { "id": "a4", "label": "A4 유인물", "width": "21cm", "height": "29.7cm" }
    ]
  }
}
"#;

fn opened(name: &str) -> Viewer {
    let dir = scratch(name);
    let deck: PathBuf = deck_in(&dir, "분기 보고");
    std::fs::create_dir_all(deck.join(".typeslides")).unwrap();
    std::fs::write(deck.join(".typeslides/config.json"), CONFIG).unwrap();
    let mut v = viewer_in(&dir);
    v.open_path(&deck);
    support::opened(&mut v);
    v
}

fn until(ctx: &Context, v: &mut Viewer, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(v) {
        assert!(Instant::now() < end, "the session never answered");
        std::thread::sleep(Duration::from_millis(5));
        v.logic(ctx);
    }
}

/// The show plays the variant viewed: with the size variant picked, the slide in the show has the
/// variant's shape, and the shape of the presentation's own size without it.
#[test]
fn the_show_plays_the_variant_viewed() {
    let ctx = Context::default();
    let shape = |variant: bool| {
        let mut v = opened(if variant {
            "rules-b-variant-show"
        } else {
            "rules-b-variant-show-plain"
        });
        if variant {
            let mut selection = VariantSelection::default();
            selection.set(Axis::Size, Some("a4".into()));
            v.set_variant(selection.clone());
            until(&ctx, &mut v, |v| v.variant() == Some(&selection));
        }
        // The show tools stand in the black beside the slide for the first seconds of a show.
        v.change_settings(|s| s.show_tools = ToolsBar::Never);
        v.set_view(View::Show);
        let mut h = framed(v, Language::Korean, (1280.0, 800.0));
        support::settle(&mut h, |s| &s.viewer);
        // The show's black is the window's background: the slide is the rest of the frame.
        let frame = h.render().expect("the frame renders");
        let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
        for (x, y, pixel) in frame.enumerate_pixels() {
            if pixel.0[..3].iter().any(|c| *c > 40) {
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
        }
        f64::from(right - left + 1) / f64::from(bottom - top + 1)
    };
    let plain = shape(false);
    let a4 = shape(true);
    assert!(
        (plain - 16.0 / 9.0).abs() < 0.05,
        "the deck's own shape: {plain}"
    );
    assert!((a4 - 21.0 / 29.7).abs() < 0.05, "the variant's shape: {a4}");
}
