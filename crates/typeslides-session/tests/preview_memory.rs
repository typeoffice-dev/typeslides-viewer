//! A preview of the session's files with one module replaced ([`Session::preview_row`]) holds
//! nothing once it is dropped: after the rounds that fill what the session and the process keep,
//! the allocations alive are the same however often a preview is opened, shown other rows and
//! closed.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use typecore_alloc_count::{Counting, alive};
use typecore_doc::Files;
use typecore_session::Session;
use typeslides_doc::{ENTRY, VariantSelection};
use typeslides_session::SlidesSession;

use common::deck_of;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The module a row's values are written in.
const ROW: &str = "row.ts";

/// The rounds that fill what is kept, and the rounds after them that are held to it.
const FILLING: usize = 4;
const ROUNDS: usize = 12;

fn row(client: &str) -> Vec<u8> {
    format!("export const client = \"{client}\";\n").into_bytes()
}

/// A deck of eight slides, one of them titled by the module [`ROW`].
fn deck() -> Files {
    let mut files = deck_of(8);
    let file = "slides/s3.tsx";
    let source = String::from_utf8(files[file].clone()).expect("the source is text");
    let titled = source.replace("Slide 3</Title>", "{client}</Title>");
    assert_ne!(source, titled, "the slide has its title");
    let titled = format!("import {{ client }} from \"../row\";\n{titled}");
    files.insert(file.into(), titled.into_bytes());
    files.insert(ROW.into(), row("Document"));
    files
}

#[test]
fn the_allocations_held_stay_level_over_previews_opened_and_closed() {
    let session = Session::from_files(deck(), ENTRY, None);
    let mut held = Vec::new();
    for round in 0..FILLING + ROUNDS {
        let first = row(&format!("Client {round}"));
        let mut preview = session
            .preview_row(ROW, first, VariantSelection::default())
            .unwrap_or_else(|e| panic!("the first row builds: {e}"));
        for next in 0..3 {
            preview
                .show(&session, row(&format!("Client {round}, {next}")))
                .unwrap_or_else(|e| panic!("the next row builds: {e}"));
        }
        drop(preview);
        held.push(alive());
    }
    // A preview that left one allocation of its own behind would leave one a round.
    let grown = held[FILLING + ROUNDS - 1] - held[FILLING - 1];
    assert!(
        grown < ROUNDS as isize,
        "allocations alive after each round: {held:?}"
    );
}
