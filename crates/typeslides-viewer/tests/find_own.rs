//! The find counts a slide's own words alone (viewer.md 「찾기」): the words a slide master or a
//! slide layout draws on every slide using it are not the slide's, so a slide never holds a hit
//! in them. The viewer has no master view to show such a hit in.

use std::path::PathBuf;
use std::sync::Arc;

use typecore_doc::Files;
use typecore_font::{AppFonts, DirectorySource};
use typecore_panels::shown::Shown;
use typecore_render::UiLanguage;
use typecore_session::{Session, Snapshot};
use typeslides_doc::{ENTRY, read_folder};
use typeslides_panels::{DeckView, FindPage, SlidesShownOf};
use typeslides_session::SlidesSession;
use typeslides_viewer::reason::doc_error;

/// The app font set the slides are measured and drawn in (`TYPECORE_FONTS`).
fn font_dir() -> PathBuf {
    typecore_font::env::FONTS
        .get()
        .map(PathBuf::from)
        .expect("TYPECORE_FONTS names the app font set")
}

/// The session's test deck with a shape on its slide master drawing 「Mark」 on every slide, and
/// the first slide's own text box holding 「Mark」 too.
fn deck() -> Files {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../typeslides-session/tests/deck");
    let mut files = read_folder(&root).expect("the session's test deck reads");
    let master = String::from_utf8(files["masters/corporate.tsx"].clone())
        .unwrap()
        .replace(
            "import { Layout, Master, Shape, Theme }",
            "import { Layout, Master, P, Shape, Theme }",
        )
        .replace(
            "<Theme {...corporateTheme} />",
            r#"<Theme {...corporateTheme} />
      <Shape key="mark" geometry="rect" frame={{ x: "28cm", y: "0.2cm", width: "5cm", height: "1cm" }}><P>Mark</P></Shape>"#,
        );
    files.insert("masters/corporate.tsx".to_owned(), master.into_bytes());
    let one = String::from_utf8(files["slides/one.tsx"].clone())
        .unwrap()
        .replace("<P>매출 증가</P>", "<P>매출 Mark</P>");
    files.insert("slides/one.tsx".to_owned(), one.into_bytes());
    files
}

#[test]
fn a_masters_words_drawn_on_every_slide_are_no_slides_hit() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    let mut s = Session::from_files(deck(), ENTRY, Some(fonts));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
    let mut view = DeckView::default();
    let changes = shown.take_drawn_changes();
    view.rebuilt(&shown, &changes);
    assert!(view.search(Some(&shown), "Mark").is_empty());
    let hits: Vec<(FindPage, &str)> = view
        .find
        .hits()
        .iter()
        .map(|h| (h.page, &*h.key.key))
        .collect();
    assert_eq!(
        hits,
        [(FindPage::Slide(0), "one")],
        "the first slide's own words alone; the master's are no slide's"
    );
}
