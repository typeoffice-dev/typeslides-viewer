//! A shape with a glow in a morph by object, on the screen of a show: its outline moves over the glow it
//! casts, as in a shape without one, and is not mixed with the glow from its two ends.

use std::sync::Arc;

use egui::vec2;
use egui_kittest::Harness;
use typecore_canvas::Mode;
use typeslides_canvas::{Canvas, PlayedScene, Playing, SlideDrawer};
use typeslides_doc::DeckModel;
use typeslides_playback::SlideTimeline;

use crate::harness::{State, state_edited};

/// A slide of a green shape without words that casts a blue glow, on a black ground.
fn slide(key: &str, geometry: &str, transition: &str) -> Vec<u8> {
    format!(
        r##"import {{ Shape, Slide }} from "@typeslides/components";

export default function Glowing() {{
  return (
    <Slide layout="title-content" key="{key}"{transition}>
      <Shape key="ground" morph="ground" frame={{{{ x: "0cm", y: "0cm", width: "33.867cm", height: "19.05cm" }}}}
             geometry="rect" fill="#000000" line="none" />
      <Shape key="lit" morph="lit" frame={{{{ x: "8cm", y: "4cm", width: "16cm", height: "10cm" }}}} geometry="{geometry}"
             fill="#00FF00" line="none"
             effects={{{{ glow: {{ rad: "20pt", srgbClr: {{ val: "0000FF" }} }} }}}} />
    </Slide>
  );
}}
"##
    )
    .into_bytes()
}

#[test]
fn an_outline_moves_over_the_glow_it_casts() {
    let state = state_edited("tests/deck", Mode::View, 0, false, |files| {
        files.insert("slides/words.tsx".into(), slide("before", "rect", ""));
        files.insert(
            "slides/columns.tsx".into(),
            slide(
                "after",
                "ellipse",
                r#" transition={{ spd: "slow", morph: { option: "byObject" } }}"#,
            ),
        );
    });
    assert!(
        state.session.problem().is_none(),
        "{:?}",
        state.session.problem()
    );
    let deck = Arc::clone(&DeckModel::of(state.session.built().unwrap()).deck);
    let timelines = [0, 1].map(|i| SlideTimeline::read(&deck, i).unwrap());
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut State| {
                let deck = Arc::clone(&DeckModel::of(s.session.built().unwrap()).deck);
                let options = s.fonts.options();
                let (page, played) = s.canvas.split();
                // A third of the slow transition's second, half of the way.
                let change = Playing::Transition {
                    from: Some(0),
                    from_timeline: &timelines[0],
                    timeline: &timelines[1],
                    t: 333,
                };
                let scene = PlayedScene::new(change, played);
                let out = Canvas::new(SlideDrawer::new(&deck, &options), 1)
                    .scene(&scene)
                    .show(ui, page);
                assert!(out.error.is_none(), "{:?}", out.error);
            },
            state,
        );
    h.run();
    let screen = h.render().unwrap();
    let green = |x: f64, y: f64| {
        // Shares of the shape's box, on a page as wide as the screen.
        let px = |cm: f64| (cm / 33.867 * 1280.0) as u32;
        screen.get_pixel(px(8.0 + 16.0 * x), px(4.0 + 10.0 * y))[1]
    };
    assert_eq!(green(0.5, 0.5), 255, "the middle of the shape");
    // The outline between the two is outside of the rectangle's upper right corner.
    assert_eq!(green(0.97, 0.03), 0, "the corner of the rectangle");
}
