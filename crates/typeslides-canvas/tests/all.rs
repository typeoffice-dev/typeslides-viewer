//! The integration tests of the crate, linked as one binary: each test file is a module here.

#![recursion_limit = "256"]

mod common;
mod harness;
mod pictures;
mod screen;

mod accents;
mod ahead;
mod answers;
mod arriving_faces;
mod candidates;
mod cells;
mod composed;
mod composed_memo;
mod composed_retouch;
mod composing;
mod crop;
mod deletion;
mod drawn;
mod group_frame;
mod hits;
mod host_pixels;
mod installed_memo;
mod keys_apart;
mod layout;
mod layouts;
mod master_page;
mod notes_page;
mod notes_pane;
mod outline;
mod overlay_reference;
mod overlay_style;
mod page_master;
mod played_morph;
mod played_parts;
mod read;
mod several;
mod stand_in;
mod typing;
mod warp_handles;
mod widget;
mod words;
mod words_mode;
