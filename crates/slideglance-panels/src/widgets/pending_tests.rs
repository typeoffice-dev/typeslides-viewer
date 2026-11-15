//! The preview's height stays bounded whatever slide size the deck states.

use super::thumbnail_height;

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
