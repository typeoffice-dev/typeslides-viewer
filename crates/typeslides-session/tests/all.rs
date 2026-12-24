//! The integration tests of the crate, linked as one binary: each test file is a module here.

mod common;
#[path = "common/signed.rs"]
mod signed;

mod agent_changes;
mod background;
mod baking;
mod budget;
mod completion;
mod counting;
mod differential;
mod draft;
mod edit_changes;
mod effects;
mod export;
mod folder;
mod follow;
mod font_set;
mod hidden;
mod history;
mod ink;
mod outside;
mod package_slides;
mod pptx;
mod preview_build;
mod progress;
mod put_off;
mod recent_file;
mod recorder;
mod saved_at;
mod shown_copy;
mod source_index;
mod supposed;
mod variants;
mod watch;
mod writing;
