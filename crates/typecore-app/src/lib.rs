//! What an app built on the shared library holds besides its document: its long jobs and the
//! window they wake ([`jobs`]), the end of a scroll gesture held to the next frame ([`wheel`]) and
//! which online videos a page lets play ([`online_video`]).

#[cfg(not(target_arch = "wasm32"))]
pub mod jobs;
pub mod online_video;
pub mod wheel;
