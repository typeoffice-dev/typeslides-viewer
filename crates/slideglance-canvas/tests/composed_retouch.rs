//! A retouched picture is drawn as the build draws the picture with those pixels: the canvas in
//! edit mode showing the slide with a picture retouched shows, pixel for pixel, the slide of the
//! deck whose picture holds the corrections the pixels show, built; a retouch's crop is scaled
//! to its pixels; and each step of a drag rasters the box again. The drawing the canvas keeps
//! for a retouch and the box it rasters are the canvas's, proved by its unit tests.

mod screen;

use std::sync::Arc;

use egui::vec2;
use screen::{SCREEN_LEVELS, app, deck_files, differing, screen};
use slideglance_canvas::{DeckFonts, DrawnSlide, SlideCache};
use slideglance_doc::{DeckModel, ENTRY};
use slideglance_draw::{Alpha, ImageData, Item, NodeKey, Rect as SlideRect};
use slideglance_image::corrections::{Corrections, correct_file, encode_png};
use slideglance_render::RenderOptions;
use slideglance_session::SlidesSession;
use typecore_canvas::{PageDrawing, Retouched, Zoom};
use typecore_doc::Files;
use typecore_session::Session;

const FILE: &str = "slides/bodies.tsx";

/// The picture's size, its pixels and the corrections the committed deck holds.
const SIZE: (u32, u32) = (96, 64);

fn pixels() -> Vec<u8> {
    let (w, h) = SIZE;
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, 90, 255]);
        }
    }
    rgba
}

fn corrections() -> Corrections {
    Corrections {
        brightness: 30_000,
        ..Corrections::NEUTRAL
    }
}

/// The composing test deck with a cropped picture on its slide, corrected with `corrected`
/// when given.
fn files(corrected: Option<&str>) -> Files {
    let mut files = deck_files();
    let (w, h) = SIZE;
    files.insert(
        "img/p.png".into(),
        encode_png(w, h, &pixels()).expect("the picture encodes"),
    );
    let text = String::from_utf8(files[FILE].clone()).unwrap();
    let close = text.rfind("</Slide>").expect("the slide closes");
    let corrections = corrected.map_or(String::new(), |c| format!(r#" corrections={{{{ {c} }}}}"#));
    let picture = format!(
        r#"<Picture src="img/p.png"{corrections} crop={{{{ left: "10%", top: "5%" }}}} frame={{{{ x: "2cm", y: "12cm", width: "6cm", height: "4cm" }}}} />
    "#
    );
    files.insert(
        FILE.into(),
        format!("{}{picture}{}", &text[..close], &text[close..]).into_bytes(),
    );
    files
}

fn drawn(session: &Session) -> Arc<DrawnSlide> {
    let deck = &DeckModel::of(session.built().unwrap()).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    SlideCache::default().drawn(deck, 0, &options).unwrap()
}

/// The pixels of the corrected picture the build computes, decoded.
fn corrected_pixels() -> ImageData {
    let (w, h) = SIZE;
    let png = correct_file(&encode_png(w, h, &pixels()).unwrap(), &corrections()).unwrap();
    let decoded = image::load_from_memory(&png).unwrap().to_rgba8();
    ImageData::rgba8(w, h, Alpha::Straight, Arc::from(decoded.into_raw())).unwrap()
}

/// The picture's key: the slide's last element, as the slide names its elements by place.
fn picture_key(drawn: &DrawnSlide) -> NodeKey {
    drawn
        .boxes
        .last()
        .expect("the slide has elements")
        .key
        .clone()
}

/// The source rectangle of the first picture under the group keyed `key`.
fn source_of(items: &[Item], key: &str, inside: bool) -> Option<SlideRect> {
    items.iter().find_map(|item| match item {
        Item::Group(g) => {
            let here = inside || g.key.as_ref().is_some_and(|k| k.as_str() == key);
            source_of(&g.items, key, here)
        }
        Item::Picture(p) if inside => p.source(),
        _ => None,
    })
}

#[test]
fn a_retouched_picture_draws_what_the_build_with_its_corrections_draws() {
    let before = Session::from_files(files(None), ENTRY, Some(app()));
    let after = Session::view_files(files(Some(r#"brightness: "30%""#)), ENTRY, Some(app()));
    let key = picture_key(&drawn(&before));
    let zoom = Zoom::Scale(1.5);
    let mut shown = screen(before, 0, zoom, vec2(0.0, 0.0));
    shown.run();
    let plain = shown.render().unwrap();
    let rastered = shown.state().canvas.compose_work().rastered;
    shown.state_mut().canvas.edit.retouched = Some(Retouched {
        key,
        image: corrected_pixels(),
    });
    shown.run();
    let retouched = shown.render().unwrap();
    assert_eq!(
        shown.state().canvas.compose_work().rastered - rastered,
        1,
        "the retouched box is rastered once"
    );
    let mut built = screen(after, 0, zoom, vec2(0.0, 0.0));
    built.run();
    let want = built.render().unwrap();
    assert_eq!(
        differing(&retouched, &want, SCREEN_LEVELS),
        0,
        "pixels differing from the committed build"
    );
    assert!(differing(&retouched, &plain, 0) > 0, "the retouch shows");
    // The same retouch draws nothing again; ending it shows the build's own picture.
    shown.run();
    assert_eq!(
        shown.state().canvas.compose_work().rastered - rastered,
        1,
        "the same retouch rasters nothing again"
    );
    shown.state_mut().canvas.edit.retouched = None;
    shown.run();
    assert_eq!(differing(&shown.render().unwrap(), &plain, 0), 0);
}

/// A retouch of other pixels than the picture's own size draws the same part of them: the crop
/// is scaled to the retouch's pixels.
#[test]
fn a_retouchs_crop_is_scaled_to_its_pixels() {
    let session = Session::from_files(files(None), ENTRY, Some(app()));
    let base = drawn(&session);
    let key = picture_key(&base);
    let half = ImageData::rgba8(
        48,
        32,
        Alpha::Straight,
        Arc::from(vec![200_u8; 48 * 32 * 4]),
    )
    .unwrap();
    let made = base.with_image(key.as_str(), &half).unwrap();
    let own = source_of(&base.list().items, key.as_str(), false).expect("the crop is a source");
    let scaled = source_of(&made.list().items, key.as_str(), false).unwrap();
    assert!((scaled.x - own.x / 2.0).abs() < 1e-9, "{own:?} {scaled:?}");
    assert!((scaled.y - own.y / 2.0).abs() < 1e-9);
    assert!((scaled.width - own.width / 2.0).abs() < 1e-9);
    assert!((scaled.height - own.height / 2.0).abs() < 1e-9);
    assert_eq!(
        made.boxes, base.boxes,
        "nothing else of the drawing changes"
    );
}

/// Each step of a drag is other pixels drawn at the same image index of the drawing: the box's
/// texture is rastered again for each, never kept from the step before.
#[test]
fn each_step_of_a_retouch_rasters_its_box_again() {
    let session = Session::from_files(files(None), ENTRY, Some(app()));
    let key = picture_key(&drawn(&session));
    let mut h = screen(session, 0, Zoom::Scale(1.0), vec2(0.0, 0.0));
    h.run();
    let start = h.state().canvas.compose_work().rastered;
    let mut step = |level: u8| {
        let (pw, ph) = SIZE;
        let image = ImageData::rgba8(
            pw,
            ph,
            Alpha::Straight,
            Arc::from(vec![level; (pw * ph * 4) as usize]),
        )
        .unwrap();
        h.state_mut().canvas.edit.retouched = Some(Retouched {
            key: key.clone(),
            image,
        });
        h.run();
        h.state().canvas.compose_work().rastered - start
    };
    assert_eq!(step(40), 1);
    assert_eq!(step(200), 2, "other pixels raster the box again");
    assert_eq!(step(90), 3);
}
