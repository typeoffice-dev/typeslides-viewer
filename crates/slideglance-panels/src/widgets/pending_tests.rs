//! The stripes of a preview not drawn yet and the preview's height stay bounded whatever slide
//! size the deck states.

use egui::{Rect, pos2, vec2};

use super::{MAX_STRIPES, pending_stripes, thumbnail_height};

#[test]
fn the_stripes_cover_the_picture_and_stay_bounded() {
    let picture = Rect::from_min_size(pos2(10.0, 20.0), vec2(204.0, 114.75));
    let stripes = pending_stripes(picture);
    assert!(!stripes.is_empty());
    assert!(stripes.len() < 40, "{}", stripes.len());
}

#[test]
fn a_picture_of_any_size_answers_at_most_the_cap() {
    for height in [1.0e4_f32, 1.0e9, f32::MAX / 4.0] {
        let picture = Rect::from_min_size(pos2(0.0, 0.0), vec2(204.0, height));
        assert!(pending_stripes(picture).len() <= MAX_STRIPES, "{height}");
    }
    for picture in [
        Rect::from_min_size(pos2(0.0, 0.0), vec2(204.0, f32::NAN)),
        Rect::from_min_size(pos2(f32::NAN, 0.0), vec2(204.0, 100.0)),
        Rect::from_min_size(pos2(0.0, 0.0), vec2(204.0, f32::INFINITY)),
        Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 100.0)),
    ] {
        assert!(pending_stripes(picture).is_empty(), "{picture:?}");
    }
}

#[test]
fn the_preview_height_keeps_to_the_slide_sizes_the_schema_allows() {
    let width = 204.0;
    assert!((thumbnail_height(width, 1280.0, 720.0) - 114.75).abs() < 1e-3);
    // The tallest and the widest `p:sldSz` allows, and past them.
    assert!((thumbnail_height(width, 914_400.0, 51_206_400.0) - width * 56.0).abs() < 1e-2);
    assert!((thumbnail_height(width, 1.0, 1.0e12) - width * 56.0).abs() < 1e-2);
    assert!((thumbnail_height(width, 1.0e12, 1.0) - width / 56.0).abs() < 1e-3);
    for (w, h) in [
        (0.0, 720.0),
        (f64::NAN, 720.0),
        (1280.0, f64::NAN),
        (1280.0, 0.0),
        (f64::INFINITY, 1.0),
        (-1.0, 720.0),
    ] {
        assert!(
            (thumbnail_height(width, w, h) - width * 0.75).abs() < 1e-3,
            "{w} {h}"
        );
    }
}
