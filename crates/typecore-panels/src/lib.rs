//! The panels every document app places, the parts that hold no product's document: what an
//! app hands its panels every frame besides the build and the view state ([`PanelEnv`]), a build
//! run in steps between the frames of a window with no thread to spare ([`stepping`]), the
//! checks a file link ([`link_target`]) and a web address ([`web_address`]) pass before anything
//! opens them, and the questions an open asks before a package it cannot read as it is
//! ([`unlocking`]).
//!
//! **Screen text.** Every text these panels show is a key of their `strings/<language>/*.ftl`
//! ([`RESOURCES`]), which each app's localizer loads beside its own; a text that names the
//! product's documents is a key of the product's strings, handed in by the product.

pub mod build_errors;
pub mod changed;
pub mod comments;
mod env;
pub mod find;
pub mod link_target;
mod platform;
pub mod reason;
pub mod shown;
pub mod status;
pub mod stepping;
pub mod unlocking;
pub mod web_address;
pub mod widgets;

mod l10n {
    include!(concat!(env!("OUT_DIR"), "/l10n.rs"));
}

pub use env::{FontWaits, PanelEnv};
pub use l10n::{RESOURCES, keys};
