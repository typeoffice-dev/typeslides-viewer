//! The icons drawn in wasm32 give the pixels the native run records (`tests/icon-pixels.txt`,
//! compared natively in `tests/icons.rs`). Run with
//! `wasm-pack test --node crates/slideglance-look -- --test wasm`.
#![cfg(target_arch = "wasm32")]

mod common;

use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
fn the_wasm_pixels_are_the_recorded_ones() {
    let lines = common::icon_pixel_lines();
    let recorded: Vec<&str> = common::ICON_PIXELS.lines().collect();
    assert_eq!(lines.len(), recorded.len(), "the record has another set");
    let differ: Vec<String> = lines
        .iter()
        .zip(&recorded)
        .filter(|(now, then)| now != *then)
        .map(|(now, then)| format!("{then} -> {now}"))
        .collect();
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}
