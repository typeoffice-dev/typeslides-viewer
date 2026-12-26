//! A slide whose effects bring in parts of a shape, on the screen of a show: the paragraphs and the
//! letters of a text and the series of a chart are not there before their press and are after it,
//! whatever else the slide plays, and a part that comes in draws the shape it is of again and
//! nothing else. Each part has a colour of its own, which the pixels are looked through for.

use std::sync::Arc;

use egui::vec2;
use egui_kittest::Harness;
use typecore_canvas::Mode;
use typeslides_canvas::{Canvas, PlayedScene, Playing, SlideDrawer};
use typeslides_doc::DeckModel;
use typeslides_playback::{At, SlideTimeline};

use crate::harness::{State, state_edited};

/// The colours of the first, the second and the third part.
const PARTS: [[u8; 3]; 3] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];

/// A time past the end of every step.
const END: u32 = 60_000;

/// A text of three paragraphs brought in one a press, under a shape no effect targets.
const PARAGRAPHS: &str = r##"import { Animate, Fade, P, R, Shape, Slide, TextBox } from "@typeslides/components";

export default function Words() {
  return (
    <Slide layout="title-content" key="words">
      <Shape key="still" frame={{ x: "2cm", y: "2cm", width: "4cm", height: "2cm" }} geometry="rect" fill="#808080" />
      <TextBox key="list" frame={{ x: "2cm", y: "5cm", width: "28cm", height: "12cm" }}>
        <P><R size="54pt" color="#FF0000">First</R></P>
        <P><R size="54pt" color="#00FF00">Second</R></P>
        <P><R size="54pt" color="#0000FF">Third</R></P>
      </TextBox>
      <Animate>
        <Fade target="list" build="paragraph" />
      </Animate>
    </Slide>
  );
}
"##;

/// A text of three letters, one a second from its press on.
const LETTERS: &str = r##"import { Animate, Fade, P, R, Slide, TextBox } from "@typeslides/components";

export default function Words() {
  return (
    <Slide layout="title-content" key="words">
      <TextBox key="list" frame={{ x: "2cm", y: "5cm", width: "28cm", height: "6cm" }}>
        <P><R size="96pt" color="#FF0000">H</R><R size="96pt" color="#00FF00">H</R><R size="96pt" color="#0000FF">H</R></P>
      </TextBox>
      <Animate>
        <Fade target="list" build="letter" duration={1} gap={1} />
      </Animate>
    </Slide>
  );
}
"##;

/// A chart of three series brought in one a press, its axes there from the start. It has no legend,
/// which would show the colours of the series beside them.
const SERIES: &str = r##"import { BarChart, Slide } from "@typeslides/components";

const press = (series) => ({ cTn: {
  id: 10 * series + 10, fill: "hold", stCondLst: { cond: [{ delay: "indefinite" }] },
  childTnLst: { par: [{ cTn: {
    id: 10 * series + 11, fill: "hold", stCondLst: { cond: [{ delay: "0" }] },
    childTnLst: { par: [{ cTn: {
      id: 10 * series + 12, presetClass: "entr", presetId: 1, presetSubtype: 0, fill: "hold", grpId: 0, nodeType: "clickEffect",
      stCondLst: { cond: [{ delay: "0" }] },
      childTnLst: { set: [{
        cBhvr: {
          cTn: { id: 10 * series + 13, dur: "1", fill: "hold", stCondLst: { cond: [{ delay: "0" }] } },
          tgtEl: { spTgt: { spid: "chart", graphicEl: { chart: { seriesIdx: series, categoryIdx: -4, bldStep: "series" } } } },
          attrNameLst: { attrName: ["style.visibility"] },
        },
        to: { strVal: { val: "visible" } },
      }] },
    } }] },
  } }] },
} });

export default function Words() {
  return (
    <Slide layout="title-content" key="words" timing={{
      tnLst: { par: [{ cTn: { id: 1, dur: "indefinite", restart: "never", nodeType: "tmRoot", childTnLst: { seq: [{
        concurrent: true, nextAc: "seek",
        cTn: { id: 2, dur: "indefinite", nodeType: "mainSeq", childTnLst: { par: [press(0), press(1), press(2)] } },
        prevCondLst: { cond: [{ evt: "onPrev", delay: "0", tgtEl: { sldTgt: true } }] },
        nextCondLst: { cond: [{ evt: "onNext", delay: "0", tgtEl: { sldTgt: true } }] },
      }] } } }] },
    }}>
      <BarChart key="chart" frame={{ x: "2cm", y: "3cm", width: "28cm", height: "14cm" }} legend={false} categories={["A", "B"]}
                series={[{ name: "R", values: [3, 4], color: "#FF0000" }, { name: "G", values: [5, 2], color: "#00FF00" }, { name: "B", values: [4, 4], color: "#0000FF" }]} />
    </Slide>
  );
}
"##;

/// A show's screen of one slide at a position.
struct Show {
    state: State,
    timeline: SlideTimeline,
    at: At,
}

/// The screen of a show at step `step`, `t` ms into it, of the slide `slide` states.
fn show(slide: &str, step: usize, t: u32) -> Harness<'static, Show> {
    let state = state_edited("tests/deck", Mode::View, 0, false, |files| {
        files.insert("slides/words.tsx".into(), slide.as_bytes().to_vec());
    });
    assert!(
        state.session.problem().is_none(),
        "{:?}",
        state.session.problem()
    );
    let deck = Arc::clone(&DeckModel::of(state.session.built().unwrap()).deck);
    let timeline = SlideTimeline::read(&deck, 0).unwrap();
    assert!(timeline.unplayed().is_empty(), "{:?}", timeline.unplayed());
    let show = Show {
        state,
        timeline,
        at: At::step(step, t),
    };
    Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut Show| {
                let deck = Arc::clone(&DeckModel::of(s.state.session.built().unwrap()).deck);
                let options = s.state.fonts.options();
                let (page, played) = s.state.canvas.split();
                let step = Playing::Step {
                    timeline: &s.timeline,
                    at: &s.at,
                };
                let scene = PlayedScene::new(step, played);
                let out = Canvas::new(SlideDrawer::new(&deck, &options), 0)
                    .scene(&scene)
                    .show(ui, page);
                assert!(out.error.is_none(), "{:?}", out.error);
                assert!(scene.skipped().is_empty());
            },
            show,
        )
}

/// Which parts the screen shows at step `step`, `t` ms into it.
fn parts_at(h: &mut Harness<'static, Show>, step: usize, t: u32) -> [bool; 3] {
    h.state_mut().at = At::step(step, t);
    h.run();
    let screen = h.render().unwrap();
    PARTS.map(|part| {
        screen
            .pixels()
            .any(|p| (0..3).all(|c| p[c].abs_diff(part[c]) < 8))
    })
}

/// The layers rasterised for the show so far, and the places holding any.
fn layers(h: &mut Harness<'static, Show>) -> (u64, usize) {
    let played = h.state_mut().state.canvas.played_mut();
    (played.work().layers, played.held().0)
}

#[test]
fn each_press_of_a_build_by_paragraph_brings_its_paragraph_in() {
    let mut h = show(PARAGRAPHS, 0, 0);
    assert_eq!(parts_at(&mut h, 0, 0), [false, false, false]);
    assert_eq!(parts_at(&mut h, 1, END), [true, false, false]);
    assert_eq!(parts_at(&mut h, 2, END), [true, true, false]);
    assert_eq!(parts_at(&mut h, 3, END), [true, true, true]);
    assert_eq!(parts_at(&mut h, 1, END), [true, false, false], "back");
}

#[test]
fn a_press_draws_the_shape_its_paragraph_is_of_and_no_other() {
    let mut h = show(PARAGRAPHS, 0, 0);
    parts_at(&mut h, 0, 0);
    let (before, _) = layers(&mut h);
    parts_at(&mut h, 1, END);
    assert_eq!(layers(&mut h).0 - before, 1);
}

#[test]
fn a_slide_come_back_to_with_every_paragraph_in_is_its_picture_at_rest() {
    let mut h = show(PARAGRAPHS, 3, END);
    assert_eq!(parts_at(&mut h, 3, END), [true, true, true]);
    assert_eq!(layers(&mut h), (0, 0));
}

#[test]
fn a_paragraph_stays_hidden_where_every_whole_shape_rests() {
    // Another shape, and the box the paragraphs are in.
    for whole in ["still", "list"] {
        let slide = PARAGRAPHS.replace(
            "<Animate>\n",
            &format!("<Animate>\n        <Fade target=\"{whole}\" />\n"),
        );
        assert_ne!(slide, PARAGRAPHS);
        let mut h = show(&slide, 1, END);
        assert_eq!(parts_at(&mut h, 1, END), [false, false, false], "{whole}");
        assert_eq!(parts_at(&mut h, 2, END), [true, false, false], "{whole}");
    }
}

#[test]
fn a_build_by_letter_brings_one_letter_after_another_in() {
    let mut h = show(LETTERS, 0, 0);
    assert_eq!(parts_at(&mut h, 0, 0), [false, false, false]);
    assert_eq!(parts_at(&mut h, 1, 1000), [true, false, false]);
    assert_eq!(parts_at(&mut h, 1, 2000), [true, true, false]);
    assert_eq!(parts_at(&mut h, 1, END), [true, true, true]);
}

#[test]
fn each_press_of_a_chart_built_by_series_brings_its_series_in() {
    let mut h = show(SERIES, 0, 0);
    assert_eq!(parts_at(&mut h, 0, 0), [false, false, false]);
    assert_eq!(parts_at(&mut h, 1, END), [true, false, false]);
    assert_eq!(parts_at(&mut h, 2, END), [true, true, false]);
    assert_eq!(parts_at(&mut h, 3, END), [true, true, true]);
}
