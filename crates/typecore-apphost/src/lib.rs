//! What the apps of a product host the same way, written once: the identity they are known by
//! ([`identity`]), the app data they read and write ([`app_data`]), the display language and
//! the recent list they share in it ([`language`], [`recent`]), the theme their settings choose
//! ([`appearance`]), the names they show and give
//! files ([`names`]) and the runner of their long jobs ([`jobs`]).
//!
//! The crate draws nothing and holds no document: it depends on no app, on no UI library and on
//! no crate that owns a document. An app words what the crate reports (a document read as its
//! defaults, a list that could not be stored) with its own screen text, and hands a job the
//! closure that asks its window for a frame.
//!
//! Nothing here runs on an edit: the app data is read when a window opens and written when a
//! setting, a window's place or the recent list changes, and a job runs on its own thread.

pub mod app_data;
pub mod appearance;
pub mod identity;
#[cfg(not(target_arch = "wasm32"))]
pub mod jobs;
pub mod language;
pub mod names;
pub mod recent;
#[cfg(test)]
mod test_app;
