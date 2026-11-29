//! A deck measured over an app font set whose files arrive while it is shown, as the web
//! viewer fetches them: a slide whose faces have not arrived waits rather than draw in another
//! face (viewer.md D11), an arrival draws again only the slides that waited, and once every face
//! its builds asked for has arrived, every slide's pixels are the ones the eager set's session
//! draws.

use slideglance_session::SlidesSession;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use slideglance_canvas::{DeckFonts, SlideCache};
use slideglance_doc::read_folder;
use slideglance_doc::{DeckModel, ENTRY};
use slideglance_font::{AppFonts, ArrivingSource, DirectorySource};
use slideglance_registry::kinds::SLIDE;
use typecore_doc::Files;
use typecore_render::RenderError;
use typecore_session::Session;

fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    )
}

/// The canvas's test deck set in Calibri (Carlito in the app set) instead of its own face,
/// with a Korean run the last-resort CJK face draws.
fn deck() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let mut files = read_folder(&root).unwrap();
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

/// Each slide of the session's build drawn at one device pixel a slide px, premultiplied, or
/// `None` while its text waits for a face that has not arrived.
fn pixels(session: &Session) -> Vec<Option<Vec<u8>>> {
    let deck = &DeckModel::of(session.built().expect("the deck builds")).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    (0..deck.slides.len())
        .map(
            |index| match slideglance_render::render_slide(deck, index, &fonts.options()) {
                Ok(rendered) => Some(
                    slideglance_raster::render(&rendered.list, rendered.faces.as_slice(), 1.0)
                        .unwrap()
                        .premultiplied()
                        .to_vec(),
                ),
                Err(RenderError::Waiting(groups)) => {
                    assert!(!groups.is_empty(), "slide {index} waits for no group");
                    None
                }
                Err(e) => panic!("slide {index}: {e}"),
            },
        )
        .collect()
}

/// The keys of the slides of the session's build that `waiting` marks.
fn keys(session: &Session, waiting: &[bool]) -> BTreeSet<String> {
    let deck = &DeckModel::of(session.built().expect("the deck builds")).deck;
    deck.slides
        .iter()
        .zip(waiting)
        .filter(|(_, w)| **w)
        .map(|(s, _)| s.key.clone())
        .collect()
}

/// Draws every slide of the session's build through `cache`, as a view does after an edit;
/// how many slides the cache drew anew.
fn draw_through(session: &Session, cache: &mut SlideCache) -> u64 {
    let deck = &DeckModel::of(session.built().expect("the deck builds")).deck;
    let fonts = DeckFonts::new(deck, session.files(), session.fonts()).unwrap();
    let before = cache.work().drawn;
    for index in 0..deck.slides.len() {
        // A waiting slide answers its wait; the count is of the slides drawn.
        let _ = cache.drawn(deck, index, &fonts.options());
    }
    cache.work().drawn - before
}

/// Under D11 a slide whose text asks for a face that has not arrived waits: it is never drawn
/// in another face. Every slide drawn before the faces arrive is drawn as the whole set draws
/// it; each arrival draws again only the slides that waited (counted through the canvas's
/// cache), and once every face has arrived every slide's pixels are the eager set's.
#[test]
fn faces_arriving_while_a_deck_is_shown_end_in_the_eager_pixels() {
    let dir = font_dir();
    let eager = Arc::new(AppFonts::new(DirectorySource::new(&dir)).unwrap());
    let expected: Vec<Vec<u8>> = pixels(&Session::view_files(deck(), ENTRY, Some(eager)))
        .into_iter()
        .map(|p| p.expect("the eager set waits for nothing"))
        .collect();

    let source = ArrivingSource::new();
    let first = "LiberationSans-Regular.ttf";
    source.insert(first, Arc::new(std::fs::read(dir.join(first)).unwrap()));
    let lazy = Arc::new(AppFonts::new(source.clone()).unwrap());
    let mut session = Session::view_files(deck(), ENTRY, Some(Arc::clone(&lazy)));
    assert!(session.problem().is_none(), "{:?}", session.problem());
    let mut cache = SlideCache::default();
    session.take_drawn_changes();
    let mut drawn = pixels(&session);
    draw_through(&session, &mut cache);
    assert!(
        drawn.iter().any(Option::is_none),
        "the deck's Calibri waits for Carlito"
    );
    let asked = lazy.pending();
    assert!(
        asked.iter().any(|f| f.starts_with("Carlito")),
        "the deck's Calibri asks for Carlito: {asked:?}"
    );
    let mut rounds = 0;
    while !lazy.pending().is_empty() {
        rounds += 1;
        assert!(
            rounds < 10,
            "faces keep being asked for: {:?}",
            lazy.pending()
        );
        // A slide drawn before the arrival is drawn as the whole set draws it, never in a
        // face standing in for one that has not arrived.
        for (index, pixels) in drawn.iter().enumerate() {
            if let Some(pixels) = pixels {
                assert!(
                    *pixels == expected[index],
                    "slide {index} drawn in another face"
                );
            }
        }
        let waiting: Vec<bool> = drawn.iter().map(Option::is_none).collect();
        let waited = keys(&session, &waiting);
        for file in lazy.pending() {
            source.insert(
                file.clone(),
                Arc::new(std::fs::read(dir.join(&file)).unwrap()),
            );
        }
        session.faces_arrived();
        let changes = session.take_drawn_changes();
        assert!(!changes.all, "an arrival draws every slide again");
        assert!(
            changes.keys(SLIDE).all(|key| waited.contains(key)),
            "an arrival draws again {:?}, which did not wait ({waited:?})",
            changes.keys(SLIDE).collect::<Vec<_>>()
        );
        cache.invalidate(&changes);
        let redrawn = draw_through(&session, &mut cache);
        drawn = pixels(&session);
        let now_drawn = drawn
            .iter()
            .zip(&waiting)
            .filter(|(p, w)| **w && p.is_some())
            .count() as u64;
        assert_eq!(
            redrawn, now_drawn,
            "the arrival drew {redrawn} slides; {now_drawn} of the waiting slides could be drawn"
        );
    }
    assert!(lazy.failures().is_empty(), "{:?}", lazy.failures());
    let drawn: Vec<Vec<u8>> = drawn
        .into_iter()
        .map(|p| p.expect("every face arrived"))
        .collect();
    assert!(
        drawn == expected,
        "after the faces arrived the slides differ from the eager set's"
    );
}
