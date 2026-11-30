//! The embedding of an app in a browser page, for every product: the app run without its frame
//! on a `<canvas>` of the page and driven by calls. The product's crate holds the exported view
//! and answers what only it knows ([`frame::EmbedProduct`]).

#[cfg(target_arch = "wasm32")]
pub mod calls;
#[cfg(target_arch = "wasm32")]
pub mod convert;
#[cfg(target_arch = "wasm32")]
pub mod frame;
#[cfg(target_arch = "wasm32")]
pub mod fullscreen;
