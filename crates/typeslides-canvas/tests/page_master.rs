//! The pages the notes master view and the handout master view draw: each drawn once, kept
//! through an edit of a slide, drawn again when its page master changes or the first slide master
//! it shows does. Every element on it is the page's own and answers edit mode, and the words of a
//! placeholder not built yet are drawn alone.

use std::path::Path;
use std::sync::Arc;

use crate::common;

use common::app_fonts;
use typecore_canvas::hit::Answers;
use typecore_canvas::page::{PageDrawer, PageDrawing};
use typecore_draw::NodeKey;
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_session::{Session, SourcePatch};
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::{DeckFonts, PageMasterCache, PageMasterDrawer};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_registry::kinds::PageMaster;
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
fn insert(s: &mut Session, cache: &mut PageMasterCache, file: &str, after: &str, text: &str) {
    let source = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let at = source.find(after).unwrap() + after.len();
    s.edit(&[SourcePatch {
        file: file.into(),
        range: at..at,
        text: text.into(),
    }])
    .unwrap();
    assert!(s.problem().is_none(), "{file}: {:?}", s.problem());
    cache.invalidate(&s.take_drawn_changes());
}

fn draw(cache: &mut PageMasterCache, s: &Session, master: PageMaster) {
    cache
        .drawn(&deck(s), master, &RenderOptions::default())
        .unwrap();
}

/// The deck's own notes master: a band and an empty body.
const NOTES_MASTER: &str = r#"<NotesMaster><Shape key="band" geometry="rect" frame={{ x: "0cm", y: "0cm", width: "2cm", height: "2cm" }} /></NotesMaster>"#;

#[test]
fn the_page_is_drawn_once_kept_through_a_slide_edit_and_drawn_again_for_a_new_master() {
    let mut s = session();
    let mut cache = PageMasterCache::default();
    let notes = PageMaster::Notes;
    draw(&mut cache, &s, notes);
    draw(&mut cache, &s, notes);
    assert_eq!(cache.work().drawn, 1, "the page drawn before is kept");

    insert(
        &mut s,
        &mut cache,
        "slides/columns.tsx",
        "Down the column",
        "x",
    );
    draw(&mut cache, &s, notes);
    assert_eq!(cache.work().drawn, 1, "a slide's edit keeps the page");

    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        "import { Presentation",
        ", NotesMaster, Shape",
    );
    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        "<CorporateMaster />",
        NOTES_MASTER,
    );
    draw(&mut cache, &s, notes);
    assert_eq!(cache.work().drawn, 2, "the new notes master is drawn");

    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        r#"key="band" geometry="rect" frame={{ x: "0cm", y: "0cm", width: ""#,
        "1",
    );
    draw(&mut cache, &s, notes);
    assert_eq!(cache.work().drawn, 3, "the notes master's edit is drawn");
}

/// The deck's own handout master: a band alone.
const HANDOUT_MASTER: &str = r#"<HandoutMaster><Shape key="band" geometry="rect" frame={{ x: "0cm", y: "0cm", width: "2cm", height: "2cm" }} /></HandoutMaster>"#;

/// The slide image of the notes master shows the first slide master, so an edit of it draws that
/// page again; a handout master the deck writes shows nothing of a slide master and is kept.
#[test]
fn an_edit_of_the_first_slide_master_draws_the_pages_that_show_it_again() {
    let mut s = session();
    let mut cache = PageMasterCache::default();
    draw(&mut cache, &s, PageMaster::Notes);
    draw(&mut cache, &s, PageMaster::Handout);
    assert_eq!(cache.work().drawn, 2, "each page once");

    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        "import { Presentation",
        ", HandoutMaster, Shape",
    );
    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        "<CorporateMaster />",
        HANDOUT_MASTER,
    );
    draw(&mut cache, &s, PageMaster::Notes);
    draw(&mut cache, &s, PageMaster::Handout);
    assert_eq!(cache.work().drawn, 3, "the handout master alone is new");

    insert(
        &mut s,
        &mut cache,
        "masters/corporate.tsx",
        "<Master ",
        "preserve={true} ",
    );
    draw(&mut cache, &s, PageMaster::Notes);
    draw(&mut cache, &s, PageMaster::Handout);
    assert_eq!(
        cache.work().drawn,
        4,
        "the notes master's page alone shows the slide master"
    );
}

#[test]
fn every_element_of_the_page_is_its_own_and_a_placeholders_words_are_composed_alone() {
    let s = session();
    let deck = deck(&s);
    let fonts = DeckFonts::new(&deck, s.files(), s.fonts()).unwrap();
    // Drawn as edit mode asks it: with the record of every element.
    let options = RenderOptions {
        edit_geometry: true,
        ..fonts.edit_options()
    };
    let mut cache = PageMasterCache::default();
    for (master, own) in [
        (PageMaster::Handout, "handoutMaster/"),
        (PageMaster::Notes, "notesMaster/"),
    ] {
        let page = cache.drawn(&deck, master, &options).unwrap();
        let elements = page.elements();
        assert!(!elements.is_empty());
        for element in elements {
            assert!(
                element.key.as_str().starts_with(own) && element.own_part,
                "{} is the page master's own",
                element.key.as_str()
            );
        }
    }
    let page = cache.drawn(&deck, PageMaster::Notes, &options).unwrap();

    // The body of PowerPoint's default notes master, the fourth shape of its tree.
    let body = NodeKey::new("notesMaster/3").unwrap();
    assert!(page.holds_text(&body), "the body takes a caret");
    let drawer = PageMasterDrawer::new(&deck, PageMaster::Notes, &options);
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 0),
            end: TextPos::new(0, 0),
        },
        text: "가",
    }];
    let composing = Composing {
        key: body.as_str(),
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let alone = drawer
        .compose(0, &composing, page.drawn_for())
        .unwrap()
        .unwrap();
    let composed = page
        .with_elements(&[(body.as_str().to_owned(), alone)])
        .unwrap();
    assert!(composed.holds_text(&body));
    assert_ne!(composed.list(), page.list());
}
