//! The integration tests of the crate, linked as one binary: each test file is a module here.

#[path = "common/mod.rs"]
mod common;
#[path = "common/tables.rs"]
mod tables;
#[path = "../../typeslides-viewer/tests/typecore/mod.rs"]
mod typecore;
#[path = "../../typeslides-viewer/tests/support/viewer_md.rs"]
mod viewer_md;

mod boundary;
mod show_settings;
mod show_widgets;
mod slide_title;
mod tokens;
