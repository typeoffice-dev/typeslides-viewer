//! The panels every document app places, the parts that hold no product's document: what an
//! app hands its panels every frame besides the build and the view state ([`PanelEnv`]), a build
//! run in steps between the frames of a window with no thread to spare ([`stepping`]), and the
//! checks a file link ([`link_target`]) and a web address ([`web_address`]) pass before anything
//! opens them.

mod env;
pub mod link_target;
pub mod stepping;
pub mod web_address;

pub use env::{FontWaits, PanelEnv};
