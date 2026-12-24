//! Elements another drawing stands in for are drawn as the build draws the deck with those other
//! elements written in their place: the canvas in edit mode showing the slide of
//! `tests/composing` with one text box standing in for two of its own shows, pixel for pixel,
//! the slide of the deck that holds that box instead, under the elements drawn after them; and
//! the slide answers for its own elements meanwhile.

use crate::screen;

use std::sync::Arc;

use egui::vec2;
use screen::{SCREEN_LEVELS, app, deck_files, differing, screen, session};
use typecore_canvas::{PageDrawing, StandIn, Zoom};
use typecore_doc::Files;
use typecore_draw::NodeKey;
use typecore_session::Session;
use typeslides_canvas::{DeckFonts, SlideCache};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_render::{RenderOptions, Rendered, render_slide};
use typeslides_session::SlidesSession;

const FILE: &str = "slides/bodies.tsx";

/// The box standing in: past the two it stands in for on every side, and under the vertical
/// text box drawn after them.
const OTHER: &str = r#"<TextBox key="other" fill={{ scheme: "accent2" }}
               frame={{ x: "10cm", y: "0.5cm", width: "16cm", height: "4cm" }}>
        <P>Drawn instead of the two</P>
      </TextBox>
      "#;

/// The deck with the source of its slide from `from` to `to` replaced by [`OTHER`].
fn files(from: &str, to: &str) -> Files {
    let mut files = deck_files();
    let text = String::from_utf8(files[FILE].clone()).unwrap();
    let start = text.find(from).expect("the slide holds the start");
    let end = text.rfind(to).expect("the slide holds the end");
    files.insert(
        FILE.into(),
        format!("{}{OTHER}{}", &text[..start], &text[end..]).into_bytes(),
    );
    files
}

fn viewed(files: Files) -> Session {
    Session::view_files(files, ENTRY, Some(app()))
}

/// The slide of `session` drawn alone, as the owner of a stand-in draws it.
fn drawn(session: &Session) -> Rendered {
    let deck = &DeckModel::of(session.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    render_slide(deck, 0, &fonts.options()).unwrap()
}

/// The two text boxes [`OTHER`] stands in for: the second and third element of the slide.
fn stand_in() -> StandIn {
    let alone = viewed(files("<TextBox key=\"free\"", "</Slide>"));
    StandIn {
        keys: ["bodies/1", "bodies/2"]
            .map(|key| NodeKey::new(key).unwrap())
            .to_vec(),
        drawn: Arc::new(drawn(&alone)),
    }
}

#[test]
fn a_stand_in_draws_what_the_build_with_the_other_element_draws() {
    let after = viewed(files("<TextBox key=\"shrink\"", "<TextBox key=\"eavert\""));
    let zoom = Zoom::Scale(1.5);
    let mut shown = screen(session(), 0, zoom, vec2(0.0, 0.0));
    shown.run();
    let plain = shown.render().unwrap();
    let rastered = shown.state().canvas.compose_work().rastered;
    let StandIn { keys, drawn } = stand_in();
    shown.state_mut().canvas.edit.draw_instead(keys, drawn);
    shown.run();
    let instead = shown.render().unwrap();
    shown.run();
    assert_eq!(
        shown.state().canvas.compose_work().rastered - rastered,
        1,
        "the box both reach is rastered once"
    );
    let mut built = screen(after, 0, zoom, vec2(0.0, 0.0));
    built.run();
    let want = built.render().unwrap();
    assert_eq!(
        differing(&instead, &want, SCREEN_LEVELS),
        0,
        "pixels differing from the build with the other element"
    );
    assert!(differing(&instead, &plain, 0) > 0, "the stand-in shows");
    assert!(shown.state_mut().canvas.edit.end_instead());
    shown.run();
    assert_eq!(differing(&shown.render().unwrap(), &plain, 0), 0);
}

#[test]
fn a_slide_with_a_stand_in_answers_for_its_own_elements() {
    let session = session();
    let deck = &DeckModel::of(session.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let base = SlideCache::default().drawn(deck, 0, &options).unwrap();
    let made = base.with_stand_in(&stand_in()).unwrap();
    assert_ne!(made.list().items, base.list().items);
    assert_eq!(made.boxes, base.boxes);
    assert_eq!(made.rendered.elements, base.rendered.elements);
}
