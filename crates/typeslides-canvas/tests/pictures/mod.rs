//! Picture files the tests put into a deck.

use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};

/// A 4 × 4 picture of one colour, as PNG bytes.
pub fn png(rgb: [u8; 3]) -> Vec<u8> {
    let picture = RgbImage::from_pixel(4, 4, Rgb(rgb));
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}
