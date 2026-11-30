//! The embedding of an app in a browser page, for every product: the app run without its frame
//! on a `<canvas>` of the page and driven by calls. The product's crate holds the exported view
//! and answers what only it knows ([`frame::EmbedProduct`]).

pub mod calls;
pub mod convert;
pub mod frame;
pub mod fullscreen;
