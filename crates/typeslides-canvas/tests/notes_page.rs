//! The notes pages the notes page view draws: drawn once per slide, kept through an edit of
//! another slide, drawn again for the slide an edit changed alone, and all drawn again when
//! the notes master changes.

use std::path::Path;
use std::sync::Arc;

mod common;

use common::app_fonts;
use typecore_session::{Session, SourcePatch};
use typeslides_canvas::NotesPageCache;
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let mut s = Session::from_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    s.take_drawn_changes();
    s
}

fn deck(s: &Session) -> Arc<Deck> {
    Arc::clone(&DeckModel::of(s.built().unwrap()).deck)
}

/// `text` put after `after` in `file`, the change the build reports given to `cache`.
fn insert(s: &mut Session, cache: &mut NotesPageCache, file: &str, after: &str, text: &str) {
    let source = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let at = source.find(after).unwrap() + after.len();
    s.edit(&[SourcePatch {
        file: file.into(),
        range: at..at,
        text: text.into(),
    }])
    .unwrap();
    cache.invalidate(&s.take_drawn_changes());
}

fn draw(cache: &mut NotesPageCache, s: &Session, index: usize) {
    cache
        .drawn(&deck(s), index, &RenderOptions::default())
        .unwrap();
}

#[test]
fn a_page_is_drawn_once_and_again_only_for_the_slide_an_edit_changed() {
    let mut s = session();
    let mut cache = NotesPageCache::default();
    draw(&mut cache, &s, 0);
    draw(&mut cache, &s, 1);
    draw(&mut cache, &s, 0);
    assert_eq!(cache.work(), 2, "a page drawn before is kept");

    // Typing in another slide's text leaves the first slide's page as it was.
    insert(
        &mut s,
        &mut cache,
        "slides/columns.tsx",
        "Down the column",
        "x",
    );
    draw(&mut cache, &s, 0);
    assert_eq!(cache.work(), 2, "an edit of another slide keeps this page");
    draw(&mut cache, &s, 1);
    assert_eq!(cache.work(), 3, "the slide edited is drawn again");

    // Typing in the first slide's notes draws its page again alone.
    insert(
        &mut s,
        &mut cache,
        "slides/words.tsx",
        "Open with the regions",
        "!",
    );
    draw(&mut cache, &s, 0);
    draw(&mut cache, &s, 1);
    assert_eq!(
        cache.work(),
        4,
        "the notes edited draw their page again alone"
    );
}

#[test]
fn a_new_notes_master_draws_every_page_again() {
    let mut s = session();
    let mut cache = NotesPageCache::default();
    draw(&mut cache, &s, 0);
    draw(&mut cache, &s, 1);
    assert_eq!(cache.work(), 2);
    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        "import { Presentation",
        ", NotesMaster",
    );
    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        "<CorporateMaster />",
        r#"<NotesMaster><Shape key="band" geometry="rect" frame={{ x: "0cm", y: "0cm", width: "2cm", height: "2cm" }} /></NotesMaster>"#,
    );
    let source = String::from_utf8(s.files().read("deck.tsx").unwrap().to_vec()).unwrap();
    assert!(source.contains("<NotesMaster>"));
    draw(&mut cache, &s, 0);
    draw(&mut cache, &s, 1);
    assert_eq!(cache.work(), 4, "both pages are drawn under the new master");
}
