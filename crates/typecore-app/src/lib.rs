//! What an app built on the shared library holds besides its document: its long jobs and the
//! window they wake ([`jobs`]), the app font set it reads ([`font_store`]) and fetches on the
//! user's confirmation ([`font_fetch`]), the window's form ([`form`]), the end of a scroll
//! gesture held to the next frame ([`wheel`]), which online videos a page lets play
//! ([`online_video`]), where a document chosen in a window opens ([`windows`]), the places of
//! its windows ([`window_place`]) and its log ([`app_log`]).

#[cfg(not(target_arch = "wasm32"))]
pub mod app_log;
pub mod font_fetch;
pub mod font_store;
pub mod form;
#[cfg(not(target_arch = "wasm32"))]
pub mod jobs;
pub mod online_video;
pub mod wheel;
#[cfg(not(target_arch = "wasm32"))]
pub mod window_place;
pub mod windows;
