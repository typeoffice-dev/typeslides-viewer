//! The handle of a text transform: drawn on the paths the words are bent onto, dragged as the
//! paths its new values draw, handed back as the warp's values, and left out where the shape
//! locks its adjust handles.

use crate::common;

use std::path::Path;
use std::sync::Arc;

use common::app_fonts;
use egui::{Modifiers, pos2};
use typecore_canvas::{Answers, Dragged, EditState, Handle, Intent, Overlay, PageTransform};
use typecore_draw::{NodeKey, Point};
use typecore_session::Session;
use typeslides_canvas::{DeckFonts, DrawnSlide, SlideCache};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

const SCALE: f64 = 1.0;
const PAGE: (f64, f64) = (1280.0, 720.0);

/// Two boxes 4 in by 2 in whose words arch over the box, the second locked against its adjust
/// handles.
const SLIDE: &str = r##"import { P, Shape, Slide } from "@typeslides/components";

const arch = { prst: "textArchUp", avLst: true };

export default function Locks() {
  return (
    <Slide layout="blank" key="locks">
      <Shape key="arch" geometry="rect" line="none" body={{ prstTxWarp: arch }}
             frame={{ x: "1in", y: "1in", width: "4in", height: "2in" }}><P>Arched words</P></Shape>
      <Shape key="held" geometry="rect" line="none" body={{ prstTxWarp: arch }}
             nvSpPr={{ cNvSpPr: { spLocks: { noAdjustHandles: true } } }}
             frame={{ x: "6in", y: "1in", width: "4in", height: "2in" }}><P>Held words</P></Shape>
    </Slide>
  );
}
"##;

/// The slide drawn for edit mode, and its two boxes.
fn drawn() -> (Arc<DrawnSlide>, [NodeKey; 2]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hits");
    let mut files = typeslides_doc::read_folder(&root).unwrap();
    files.insert("slides/locks.tsx".into(), SLIDE.as_bytes().to_vec());
    let s = Session::view_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, s.files(), s.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let drawn = SlideCache::default().drawn(deck, 2, &options).unwrap();
    let keys: Vec<NodeKey> = drawn
        .elements()
        .iter()
        .filter(|e| e.own_part)
        .map(|e| NodeKey::new(e.key.clone()).unwrap())
        .collect();
    let keys = keys.try_into().unwrap();
    (drawn, keys)
}

fn transform() -> PageTransform {
    PageTransform {
        origin: pos2(0.0, 0.0),
        scale: SCALE as f32,
    }
}

fn selecting(key: &NodeKey) -> EditState {
    EditState {
        selected: vec![key.clone()],
        ..EditState::default()
    }
}

#[test]
fn a_warps_handle_is_drawn_unless_the_shape_locks_its_adjust_handles() {
    let (slide, [arch, held]) = drawn();
    let handles = |key: &NodeKey| -> Vec<Handle> {
        Overlay::of(&selecting(key), &*slide, &transform(), PAGE, None)
            .handles
            .into_iter()
            .map(|(h, _)| h)
            .collect()
    };
    assert_eq!(handles(&arch).last(), Some(&Handle::Warp(0)));
    assert!(!handles(&held).contains(&Handle::Warp(0)));
}

#[test]
fn a_warps_handle_dragged_previews_its_paths_and_hands_back_its_values() {
    let (slide, [arch, _]) = drawn();
    let e = slide.element(&arch).unwrap();
    let from = e.warp_handles()[0].at;
    // To the middle of the box's top edge: the arch starts a quarter turn on, at 270 degrees.
    let top = (3.0 * 96.0, 96.0);
    let values = e.warp_adjust_to(0, Point::new(top.0, top.1)).unwrap();
    assert!((values["adj"] - 16_200_000.0).abs() < 2.0, "{values:?}");

    let mut s = selecting(&arch);
    s.press(
        &*slide,
        None,
        (from.x, from.y),
        Some(Handle::Warp(0)),
        Modifiers::NONE,
    );
    let dragged = s.dragged(&*slide, top, SCALE, false);
    let Some(Dragged::Adjust {
        handle: Handle::Warp(0),
        outline,
        ..
    }) = &dragged
    else {
        panic!("{dragged:?}")
    };
    assert_eq!(outline, &e.warp_outline_with(&values));
    let overlay = Overlay::of(&s, &*slide, &transform(), PAGE, dragged.as_ref());
    assert_eq!(overlay.adjusted.len(), outline.len());
    let (_, at) = overlay
        .handles
        .iter()
        .find(|(h, _)| *h == Handle::Warp(0))
        .unwrap();
    assert!(
        (at.center() - pos2(top.0 as f32, top.1 as f32)).length() < 0.1,
        "the handle follows the pointer: {at:?}"
    );
    assert_eq!(
        s.release(&*slide, top, SCALE, false),
        Some(Intent::Warp { key: arch, values })
    );
}

#[test]
fn a_warps_handle_let_go_where_it_was_pressed_asks_for_nothing() {
    let (slide, [arch, _]) = drawn();
    let from = slide.element(&arch).unwrap().warp_handles()[0].at;
    let mut s = selecting(&arch);
    let at = (from.x, from.y);
    s.press(&*slide, None, at, Some(Handle::Warp(0)), Modifiers::NONE);
    assert_eq!(s.release(&*slide, at, SCALE, false), None);
}
