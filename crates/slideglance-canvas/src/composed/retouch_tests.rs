//! A retouched picture is drawn as the build draws the picture with those pixels: the slide's
//! picture with the retouched box laid over it equals, pixel for pixel, the slide of the deck
//! whose picture holds the corrections the pixels show, built.

use std::sync::Arc;

use slideglance_doc::{DeckModel, ENTRY};
use slideglance_draw::{Alpha, ImageData, Item, NodeKey, Rect as SlideRect};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_image::corrections::{Corrections, correct_file, encode_png};
use slideglance_raster::{ImageCache, render_cached};
use slideglance_render::RenderOptions;
use slideglance_session::SlidesSession;
use typecore_doc::Files;
use typecore_session::Session;

use super::tests::{deck_files, font_dir};
use super::{ComposedSlide, device_box, raster_box};
use crate::edit::Retouched;
use crate::fonts::DeckFonts;
use crate::slide_drawn::{DrawnSlide, SlideDrawer, draw_slide, drawn_for};
use typecore_canvas::page::PageDrawing;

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
    Arc::new(draw_slide(deck, 0, &options).unwrap())
}

fn fonts() -> Arc<AppFonts> {
    Arc::new(AppFonts::new(DirectorySource::new(font_dir())).unwrap())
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
    let app = fonts();
    let before = Session::from_files(files(None), ENTRY, Some(Arc::clone(&app)));
    let after = Session::view_files(files(Some(r#"brightness: "30%""#)), ENTRY, Some(app));
    let base = drawn(&before);
    let committed = drawn(&after);
    let deck = Arc::clone(&DeckModel::of(before.built().unwrap()).deck);
    let fonts = DeckFonts::new(&deck, before.files(), before.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let retouched = Retouched {
        key: picture_key(&base),
        image: corrected_pixels(),
    };
    let mut composed = ComposedSlide::default();
    let made = composed
        .drawn(
            &SlideDrawer::new(&deck, &options),
            0,
            &base,
            drawn_for(&options),
            (Vec::new(), None, Some(&retouched)),
        )
        .unwrap();
    let scale = 1.5;
    let raster = |d: &DrawnSlide| {
        let r = render_cached(d.list(), d.rendered.faces.as_slice(), scale, None).unwrap();
        (
            r.premultiplied().to_vec(),
            [r.width() as usize, r.height() as usize],
        )
    };
    let (mut shown, size) = raster(&base);
    let (want, want_size) = raster(&committed);
    assert_eq!(size, want_size);
    let reach = composed.made.as_ref().and_then(|m| m.reach).unwrap();
    let target = device_box(reach, scale, size).unwrap();
    let patch = raster_box(
        made.list(),
        &*made,
        scale,
        target,
        &ImageCache::new(1 << 24),
    )
    .unwrap();
    let width = target[2] - target[0];
    for y in target[1]..target[3] {
        for x in target[0]..target[2] {
            let to = (y * size[0] + x) * 4;
            let p = patch.pixels[(y - target[1]) * width + x - target[0]];
            shown[to..to + 4].copy_from_slice(&p.to_array());
        }
    }
    let differing = shown
        .chunks(4)
        .zip(want.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differing, 0, "pixels differing from the committed build");
    assert_ne!(shown, raster(&base).0, "the retouch shows");
    // The same retouch is the drawing made before; ending it gives the build's own.
    let again = composed
        .drawn(
            &SlideDrawer::new(&deck, &options),
            0,
            &base,
            drawn_for(&options),
            (Vec::new(), None, Some(&retouched)),
        )
        .unwrap();
    assert!(Arc::ptr_eq(&again, &made));
    let ended = composed
        .drawn(
            &SlideDrawer::new(&deck, &options),
            0,
            &base,
            drawn_for(&options),
            (Vec::new(), None, None),
        )
        .unwrap();
    assert!(Arc::ptr_eq(&ended, &base));
}

/// A retouch of other pixels than the picture's own size draws the same part of them: the crop
/// is scaled to the retouch's pixels.
#[test]
fn a_retouchs_crop_is_scaled_to_its_pixels() {
    let session = Session::from_files(files(None), ENTRY, Some(fonts()));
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
    let session = Session::from_files(files(None), ENTRY, Some(fonts()));
    let base = drawn(&session);
    let deck = Arc::clone(&DeckModel::of(session.built().unwrap()).deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.options()
    };
    let key = picture_key(&base);
    let ctx = egui::Context::default();
    let cache = ImageCache::new(1 << 24);
    let (w, h) = base.size();
    let scale = 1.0;
    let size = [w.ceil() as usize, h.ceil() as usize];
    let mut composed = ComposedSlide::default();
    let mut step = |level: u8| {
        let (pw, ph) = SIZE;
        let image = ImageData::rgba8(
            pw,
            ph,
            Alpha::Straight,
            Arc::from(vec![level; (pw * ph * 4) as usize]),
        )
        .unwrap();
        let retouched = Retouched {
            key: key.clone(),
            image,
        };
        composed
            .drawn(
                &SlideDrawer::new(&deck, &options),
                0,
                &base,
                drawn_for(&options),
                (Vec::new(), None, Some(&retouched)),
            )
            .unwrap();
        let (_texture, place) = composed
            .picture(&ctx, (scale, size), SlideRect::new(0.0, 0.0, w, h), &cache)
            .unwrap()
            .expect("the retouched box is laid over the picture");
        assert!(place.width() > 0.0);
        composed.work().rastered
    };
    assert_eq!(step(40), 1);
    assert_eq!(step(200), 2, "other pixels raster the box again");
    assert_eq!(step(90), 3);
}
