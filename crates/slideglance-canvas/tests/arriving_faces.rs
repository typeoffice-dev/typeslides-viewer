//! A deck measured over an app font set whose files arrive while it is shown, as the web
//! viewer fetches them, ends drawn as the whole set draws it: once every face its builds asked
//! for has arrived, every slide's pixels are the ones the eager set's session draws.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use slideglance_canvas::DeckFonts;
use slideglance_doc::{ENTRY, Files};
use slideglance_font::{AppFonts, ArrivingSource, DirectorySource};
use slideglance_session::Session;

fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    )
}

/// The canvas's test deck set in Calibri (Carlito in the app set) instead of its own face,
/// with a Korean run the last-resort CJK face draws.
fn deck() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let mut files = slideglance_doc::read_folder(&root).unwrap();
    files.retain(|path, _| !path.starts_with("fonts/"));
    for (path, from, to) in [
        ("theme.ts", "Slideglance Test Mtx Sample", "Calibri"),
        ("slides/words.tsx", "One line", "한 줄 One line"),
    ] {
        let text = String::from_utf8(files[path].clone()).unwrap();
        assert!(text.contains(from), "{path} holds no {from}");
        files.insert(path.to_string(), text.replace(from, to).into_bytes());
    }
    files
}

/// Every slide of the session's build drawn at one device pixel a slide px, premultiplied.
fn pixels(session: &Session) -> Vec<Vec<u8>> {
    let deck = &session.built().expect("the deck builds").deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    (0..deck.slides.len())
        .map(|index| {
            let rendered = slideglance_render::render_slide(deck, index, &fonts.options()).unwrap();
            slideglance_raster::render(&rendered.list, rendered.faces.as_slice(), 1.0)
                .unwrap()
                .premultiplied()
                .to_vec()
        })
        .collect()
}

#[test]
fn faces_arriving_while_a_deck_is_shown_end_in_the_eager_pixels() {
    let dir = font_dir();
    let eager = Arc::new(AppFonts::new(DirectorySource::new(&dir)).unwrap());
    let expected = pixels(&Session::view_files(deck(), ENTRY, Some(eager)));

    let source = ArrivingSource::new();
    let first = "LiberationSans-Regular.ttf";
    source.insert(first, Arc::new(std::fs::read(dir.join(first)).unwrap()));
    let lazy = Arc::new(AppFonts::new(source.clone()).unwrap());
    let mut session = Session::view_files(deck(), ENTRY, Some(Arc::clone(&lazy)));
    assert!(session.problem().is_none(), "{:?}", session.problem());
    // Drawing asks for the faces the words are drawn in, measuring for the ones they are
    // measured in.
    assert_ne!(
        pixels(&session),
        expected,
        "the stand-in faces draw the deck as the whole set does"
    );
    let asked = lazy.pending();
    assert!(
        asked.iter().any(|f| f.starts_with("Carlito")),
        "the deck's Calibri asks for Carlito: {asked:?}"
    );
    session.take_drawn_changes();
    let mut rounds = 0;
    while !lazy.pending().is_empty() {
        rounds += 1;
        assert!(
            rounds < 10,
            "faces keep being asked for: {:?}",
            lazy.pending()
        );
        for file in lazy.pending() {
            source.insert(
                file.clone(),
                Arc::new(std::fs::read(dir.join(&file)).unwrap()),
            );
        }
        session.faces_arrived();
        assert!(
            session.take_drawn_changes().all,
            "an arrival draws every slide again"
        );
        pixels(&session);
    }
    assert!(lazy.failures().is_empty(), "{:?}", lazy.failures());
    assert_eq!(
        pixels(&session),
        expected,
        "after the faces arrived the slides differ from the eager set's"
    );
}
