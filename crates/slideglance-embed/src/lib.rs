//! The viewer embedded in another app's web page: the viewer run without its frame on a
//! `<canvas>` of the page, driven by calls (`docs/design/embedding.md` in slideglance-builder,
//! 「프레임 없는 뷰어」). The module is `frame`; a native build of the crate holds nothing.

#![recursion_limit = "256"]

#[cfg(target_arch = "wasm32")]
pub mod frame;
#[cfg(target_arch = "wasm32")]
pub mod protocol;
