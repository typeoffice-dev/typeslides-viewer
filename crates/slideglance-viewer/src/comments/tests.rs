//! The comments read from the deck: the element a moniker names and the key it is drawn by.

use std::path::{Path, PathBuf};

use slideglance_canvas::{DeckFonts, SlideCache};
use slideglance_doc::ENTRY;
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_session::Session;

use super::*;

/// The app font set the tests measure text in (`SLIDEGLANCE_FONTS`).
fn app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads"))
}

#[test]
fn a_moniker_list_names_the_element_after_the_document_and_the_slide() {
    let list = [
        r#"<pc:docMk xmlns:pc="urn:pc"/>"#,
        r#"<pc:sldMk xmlns:pc="urn:pc" cId="0" sldId="256"/>"#,
        r#"<ac:spMk xmlns:ac="urn:ac" id="7" creationId="{A1}"/>"#,
    ];
    assert_eq!(element_id(list.into_iter()), Some(7));
    assert_eq!(element_id([list[0], list[1]].into_iter()), None);
    assert_eq!(attribute(r#"ac:spMk cId="3" id="12""#, "id"), Some("12"));
}

/// The key [`element_key`] gives an element is the one the renderer gives its group, so a
/// thread's element is found among the drawn slide's boxes.
#[test]
fn an_element_s_key_is_the_one_its_drawing_carries() {
    let deck_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let files = slideglance_doc::read_folder(&deck_dir).unwrap();
    let fonts = app_fonts();
    let session = Session::view_files(files, ENTRY, Some(Arc::clone(&fonts)));
    let built = session.built().unwrap();
    let deck = Arc::clone(&built.deck);
    let deck_fonts = DeckFonts::new(&deck, session.files(), Some(&fonts)).unwrap();
    let slide = &deck.slides[1];
    let tree = slide
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap();
    let ids: Vec<i64> = tree
        .choice
        .iter()
        .filter_map(|c| match c {
            p::GroupShapeChoiceChoice::Sp(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref()?.id,
            _ => None,
        })
        .collect();
    assert!(!ids.is_empty());
    let drawn = SlideCache::default()
        .drawn(&deck, 1, &deck_fonts.options())
        .unwrap();
    for id in ids {
        let (key, _) = element_key(slide, id).unwrap();
        assert!(
            drawn.element_box(&key).is_some_and(|b| b.rect.is_some()),
            "{key:?} among the drawn boxes"
        );
    }
}
