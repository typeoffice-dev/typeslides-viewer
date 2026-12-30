//! The notes pages the notes page view draws: drawn once per slide, kept through an edit of
//! another slide, drawn again for the slide an edit changed alone, and all drawn again when
//! the notes master changes. A page answers edit mode over its body placeholder alone: the
//! slide image is a picture, and the body's words not built yet are drawn alone.

use std::path::Path;
use std::sync::Arc;

use crate::common;
use crate::pictures::png;

use common::app_fonts;
use typecore_canvas::hit::Answers;
use typecore_canvas::page::{PageDrawer, PageDrawing};
use typecore_draw::NodeKey;
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_session::{Session, SourcePatch};
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::{DeckFonts, NotesPageCache, NotesPageDrawer};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

const MARK: &str = "img/mark.png";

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
    assert_eq!(cache.work().drawn, 2, "a page drawn before is kept");

    // Typing in another slide's text leaves the first slide's page as it was.
    insert(
        &mut s,
        &mut cache,
        "slides/columns.tsx",
        "Down the column",
        "x",
    );
    draw(&mut cache, &s, 0);
    assert_eq!(
        cache.work().drawn,
        2,
        "an edit of another slide keeps this page"
    );
    draw(&mut cache, &s, 1);
    assert_eq!(cache.work().drawn, 3, "the slide edited is drawn again");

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
        cache.work().drawn,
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
    assert_eq!(cache.work().drawn, 2);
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
    assert_eq!(
        cache.work().drawn,
        4,
        "both pages are drawn under the new master"
    );
}

/// A picture the notes master shows given other bytes under its name draws every page again,
/// though no slide and no word of the master changed.
#[test]
fn a_picture_of_the_notes_master_replaced_under_its_name_draws_every_page_again() {
    let mut s = session();
    let mut cache = NotesPageCache::default();
    s.set_file(MARK, Some(png([200, 30, 30]))).unwrap();
    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        "import { Presentation",
        ", NotesMaster, Picture",
    );
    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        "<CorporateMaster />",
        r#"<NotesMaster><Picture key="mark" src="img/mark.png" geometry="rect" frame={{ x: "0cm", y: "0cm", width: "2cm", height: "2cm" }} /></NotesMaster>"#,
    );
    assert!(s.problem().is_none(), "{:?}", s.problem());
    draw(&mut cache, &s, 0);
    draw(&mut cache, &s, 1);
    assert_eq!(cache.work().drawn, 2);

    s.set_file(MARK, Some(png([30, 30, 200]))).unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
    cache.invalidate(&s.take_drawn_changes());
    draw(&mut cache, &s, 0);
    draw(&mut cache, &s, 1);
    assert_eq!(cache.work().drawn, 4, "both pages show the new picture");
    draw(&mut cache, &s, 0);
    assert_eq!(cache.work().drawn, 4, "and are kept");
}

#[test]
fn another_size_of_the_notes_pages_draws_every_page_again() {
    let mut s = session();
    let mut cache = NotesPageCache::default();
    draw(&mut cache, &s, 0);
    draw(&mut cache, &s, 1);
    assert_eq!(cache.work().drawn, 2);
    insert(
        &mut s,
        &mut cache,
        "deck.tsx",
        r#"height: "19.05cm" }}"#,
        r#" notesSize={{ width: "25.4cm", height: "19.05cm" }}"#,
    );
    let turned = cache
        .drawn(&deck(&s), 0, &RenderOptions::default())
        .unwrap();
    assert_eq!(turned.rendered.list.bounds().width, 960.0);
    draw(&mut cache, &s, 1);
    assert_eq!(
        cache.work().drawn,
        4,
        "both pages are drawn at the size the presentation states"
    );
}

#[test]
fn a_page_answers_edit_mode_over_its_body_alone() {
    let s = session();
    let deck = deck(&s);
    let fonts = DeckFonts::new(&deck, s.files(), s.fonts()).unwrap();
    let options = fonts.edit_options();
    let mut cache = NotesPageCache::default();
    let page = cache.drawn(&deck, 0, &options).unwrap();
    let slide = format!("{}/", deck.slides[0].key);
    let body = NodeKey::new(format!("notes:{slide}1")).unwrap();
    assert!(page.holds_text(&body), "the body's words take a caret");
    for element in page.elements() {
        assert!(
            !element.key.as_str().starts_with(&slide),
            "{} is the slide's",
            element.key.as_str()
        );
    }

    // A letter not built yet is drawn into the body alone.
    let drawer = NotesPageDrawer::new(&deck, &options);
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
    let asked = page.drawn_for();
    let alone = drawer.compose(0, &composing, asked).unwrap().unwrap();
    let composed = page
        .with_elements(&[(body.as_str().to_owned(), alone)])
        .unwrap();
    assert!(composed.holds_text(&body));
    assert_ne!(composed.list(), page.list());
}
