//! What a frame drew, read back from its output for the tests that check the words on screen.
#![allow(
    clippy::disallowed_types,
    reason = "reads the shapes a frame painted and paints none"
)]

use egui::{FullOutput, Shape};

/// Every text the frame lays out.
pub fn texts(output: &FullOutput) -> Vec<String> {
    fn walk(shape: &Shape, out: &mut Vec<String>) {
        match shape {
            Shape::Text(t) => out.push(t.galley.text().to_string()),
            Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}
