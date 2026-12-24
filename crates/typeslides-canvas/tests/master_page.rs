//! The pages the slide master view draws and the pictures its list shows: a page for each
//! master and each layout, drawn once, kept through an edit of a slide, and drawn again for the
//! layout an edit changed alone or for a master and its layouts when the master changed.

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use crate::common;

use common::app_fonts;
use image::{ImageFormat, Rgb, RgbImage};
use typecore_canvas::CanvasError;
use typecore_canvas::page::{DrawnFor, PageDrawer, PageDrawing};
use typecore_canvas::surface::Surface;
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_session::{Session, SourcePatch};
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::{DeckFonts, MasterPageCache, MasterPageDrawer, SlideError};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_render::{
    MasterPage, RenderOptions, master_page_count, master_page_key, master_pages, slide_size,
};
use typeslides_session::SlidesSession;

const MASTER: &str = "masters/corporate.tsx";
const OPENING: &str = r#"<Layout id="title-content" name="제목 및 내용" type="obj">"#;
const BAND: &str = r#"fill={{ scheme: "accent2" }}"#;
const WIDTH: usize = 160;
const MARK: &str = "img/mark.png";

/// A 4 × 4 picture of one colour, as PNG bytes.
fn png(rgb: [u8; 3]) -> Vec<u8> {
    let picture = RgbImage::from_pixel(4, 4, Rgb(rgb));
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

/// The test deck with a second layout, 「빈 화면」, that draws a band and a picture of its own.
fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let mut files = typeslides_doc::read_folder(&root).unwrap();
    let master = String::from_utf8(files[MASTER].clone()).unwrap();
    assert!(master.contains(OPENING));
    let blank = format!(
        r#"<Layout id="blank" name="빈 화면" type="blank">
        <Shape key="band" geometry="rect" {BAND} line="none"
               frame={{{{ x: "0cm", y: "0cm", width: "33.87cm", height: "2cm" }}}} />
        <Picture key="mark" src="{MARK}" geometry="rect"
                 frame={{{{ x: "30cm", y: "16cm", width: "2cm", height: "2cm" }}}} />
      </Layout>
      "#
    );
    files.insert(MARK.to_string(), png([200, 30, 30]));
    files.insert(
        MASTER.to_string(),
        master
            .replace(OPENING, &format!("{blank}{OPENING}"))
            .into_bytes(),
    );
    let mut s = Session::from_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    s.take_drawn_changes();
    s
}

fn deck(s: &Session) -> Arc<Deck> {
    Arc::clone(&DeckModel::of(s.built().unwrap()).deck)
}

/// `from` replaced by `to` in `file`.
fn replace(s: &mut Session, file: &str, from: &str, to: &str) {
    let source = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let at = source.find(from).unwrap();
    s.edit(&[SourcePatch {
        file: file.into(),
        range: at..at + from.len(),
        text: to.into(),
    }])
    .unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
}

/// Draws every page of the view of `s` into `cache`.
fn draw_all(cache: &mut MasterPageCache, s: &Session) {
    let deck = deck(s);
    for row in 0..master_page_count(&deck) {
        cache.drawn(&deck, row, &RenderOptions::default()).unwrap();
    }
}

/// Draws the list's picture of every page of `s` at `width` into `cache`.
fn list_all(ctx: &egui::Context, cache: &mut MasterPageCache, s: &Session, width: usize) {
    let fonts = DeckFonts::new(
        &DeckModel::of(s.built().unwrap()).deck,
        s.files(),
        s.fonts(),
    )
    .unwrap();
    let deck = deck(s);
    for page in master_pages(&deck) {
        let (_, size) = cache
            .list_picture(ctx, &deck, page, width, &fonts.options())
            .unwrap();
        assert_eq!(size[0], width, "{page:?}: {size:?}");
    }
}

#[test]
fn the_view_has_a_page_for_the_master_and_each_layout_keyed_by_its_part() {
    let s = session();
    let deck = deck(&s);
    let options = RenderOptions::default();
    let drawer = MasterPageDrawer::new(&deck, &options);
    assert_eq!(
        master_pages(&deck),
        [
            MasterPage::Master(0),
            MasterPage::Layout(0, 0),
            MasterPage::Layout(0, 1)
        ]
    );
    assert_eq!(drawer.page_count(), 3);
    let keys: Vec<&str> = (0..3)
        .map(|row| PageDrawer::page_key(&drawer, row).unwrap())
        .collect();
    assert_eq!(keys[0], deck.masters[0].key);
    assert_eq!(keys[1], deck.masters[0].layouts[0].key);
    assert_eq!(keys[2], deck.masters[0].layouts[1].key);
    assert!(Surface::page_key(&drawer, 3).is_none());
    assert!(drawer.page_box(3).is_none());

    let mut cache = MasterPageCache::default();
    for (row, key) in keys.iter().enumerate() {
        let drawn = cache.drawn(&deck, row, &options).unwrap();
        assert_eq!(drawn.key(), *key);
        assert_eq!(drawn.index(), row);
        assert_eq!(drawn.size(), slide_size(&deck));
        // Every element of the page's own part is keyed under it.
        assert!(
            drawn
                .boxes
                .iter()
                .any(|b| b.key.as_str().starts_with(&format!("{key}/"))),
            "{key}: {:?}",
            drawn
                .boxes
                .iter()
                .map(|b| b.key.as_str())
                .collect::<Vec<_>>()
        );
    }
    assert!(matches!(
        cache.drawn(&deck, 3, &options),
        Err(CanvasError::NoPage(3))
    ));
}

#[test]
fn a_page_is_drawn_once_and_kept_through_an_edit_of_a_slide() {
    let mut s = session();
    let mut cache = MasterPageCache::default();
    draw_all(&mut cache, &s);
    draw_all(&mut cache, &s);
    assert_eq!(cache.work().drawn, 3, "a page drawn before is kept");
    let mut last = deck(&s);
    for round in 0..5 {
        replace(&mut s, "slides/words.tsx", "Costs held.", "Costs held.a");
        let built = deck(&s);
        assert!(!Arc::ptr_eq(&built, &last), "round {round}: a new build");
        last = built;
        draw_all(&mut cache, &s);
        assert_eq!(cache.work().drawn, 3, "round {round}");
    }
}

#[test]
fn an_edit_of_a_layout_draws_that_layouts_page_again_alone() {
    let mut s = session();
    let mut cache = MasterPageCache::default();
    draw_all(&mut cache, &s);
    assert_eq!(cache.work().drawn, 3);
    replace(&mut s, MASTER, BAND, r#"fill={{ scheme: "accent1" }}"#);
    draw_all(&mut cache, &s);
    assert_eq!(
        cache.work().drawn,
        4,
        "「빈 화면」 drawn again, the master and 「제목 및 내용」 kept"
    );
}

#[test]
fn an_edit_of_the_master_draws_its_page_and_its_layouts_pages_again() {
    let mut s = session();
    let mut cache = MasterPageCache::default();
    draw_all(&mut cache, &s);
    replace(&mut s, MASTER, r#"size: "40pt""#, r#"size: "36pt""#);
    draw_all(&mut cache, &s);
    assert_eq!(cache.work().drawn, 6, "the master and both layouts");
}

/// A picture of a layout replaced under the same name draws that layout's page again alone.
#[test]
fn a_picture_replaced_under_its_name_draws_its_layouts_page_again() {
    let mut s = session();
    let mut cache = MasterPageCache::default();
    draw_all(&mut cache, &s);
    s.set_file(MARK, Some(png([30, 30, 200]))).unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
    draw_all(&mut cache, &s);
    assert_eq!(cache.work().drawn, 4, "「빈 화면」 alone");
}

/// The canvas reads the picture cache itself: once the view has held the cache to a build,
/// the cache serves no page that build changed, and every page it did not.
#[test]
fn the_cache_held_to_a_build_serves_no_page_the_build_changed() {
    let mut s = session();
    let mut cache = MasterPageCache::default();
    draw_all(&mut cache, &s);
    let keys = |deck: &Deck| -> Vec<String> {
        master_pages(deck)
            .into_iter()
            .map(|page| master_page_key(deck, page).unwrap().to_owned())
            .collect()
    };
    let kept = |cache: &MasterPageCache, deck: &Deck| -> Vec<bool> {
        keys(deck)
            .iter()
            .enumerate()
            .map(|(row, key)| cache.kept(key, row).is_some())
            .collect()
    };

    replace(&mut s, "slides/words.tsx", "Costs held.", "Costs held.a");
    let built = deck(&s);
    cache.follow(&built);
    assert_eq!(kept(&cache, &built), [true, true, true], "a slide's edit");

    replace(&mut s, MASTER, BAND, r#"fill={{ scheme: "accent1" }}"#);
    let built = deck(&s);
    cache.follow(&built);
    assert_eq!(kept(&cache, &built), [true, false, true], "a layout's edit");
    draw_all(&mut cache, &s);

    s.set_file(MARK, Some(png([30, 30, 200]))).unwrap();
    let built = deck(&s);
    cache.follow(&built);
    assert_eq!(
        kept(&cache, &built),
        [true, false, true],
        "a layout's picture"
    );
    draw_all(&mut cache, &s);

    replace(&mut s, MASTER, r#"size: "40pt""#, r#"size: "36pt""#);
    let built = deck(&s);
    cache.follow(&built);
    assert_eq!(
        kept(&cache, &built),
        [false, false, false],
        "the master's edit"
    );
}

#[test]
fn the_lists_pictures_are_drawn_once_per_page_and_follow_the_same_edits() {
    let mut s = session();
    let ctx = egui::Context::default();
    let mut cache = MasterPageCache::default();
    let built = deck(&s);
    // Looking draws nothing.
    let none = cache
        .kept_list_picture(&ctx, &built, MasterPage::Master(0), WIDTH)
        .unwrap();
    assert!(none.is_none());
    assert_eq!(cache.list_work().drawn, 0);
    list_all(&ctx, &mut cache, &s, WIDTH);
    list_all(&ctx, &mut cache, &s, WIDTH);
    assert_eq!(cache.list_work().drawn, 3, "the second pass draws none");
    assert_eq!(cache.list_kept(), 3);
    let kept = cache
        .kept_list_picture(&ctx, &built, MasterPage::Layout(0, 1), WIDTH)
        .unwrap();
    assert_eq!(kept.map(|(_, size)| size[0]), Some(WIDTH));
    assert_eq!(
        cache.work().drawn,
        0,
        "the list draws no page of the canvas"
    );

    // A letter typed on a slide keeps every picture.
    replace(&mut s, "slides/words.tsx", "Costs held.", "Costs held.a");
    list_all(&ctx, &mut cache, &s, WIDTH);
    assert_eq!(cache.list_work().drawn, 3);

    // An edit of one layout drops that layout's picture alone, and draws it again alone.
    replace(&mut s, MASTER, BAND, r#"fill={{ scheme: "accent1" }}"#);
    let built = deck(&s);
    let shown = |cache: &mut MasterPageCache, deck: &Arc<Deck>| -> Vec<bool> {
        master_pages(deck)
            .into_iter()
            .map(|page| {
                cache
                    .kept_list_picture(&ctx, deck, page, WIDTH)
                    .unwrap()
                    .is_some()
            })
            .collect()
    };
    assert_eq!(shown(&mut cache, &built), [true, false, true]);
    list_all(&ctx, &mut cache, &s, WIDTH);
    assert_eq!(cache.list_work().drawn, 4);

    // So does a picture of the layout replaced under the same name.
    s.set_file(MARK, Some(png([30, 30, 200]))).unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let built = deck(&s);
    assert_eq!(shown(&mut cache, &built), [true, false, true]);
    list_all(&ctx, &mut cache, &s, WIDTH);
    assert_eq!(cache.list_work().drawn, 5);

    // An edit of the master drops all three.
    replace(&mut s, MASTER, r#"size: "40pt""#, r#"size: "36pt""#);
    let built = deck(&s);
    assert_eq!(shown(&mut cache, &built), [false, false, false]);
    list_all(&ctx, &mut cache, &s, WIDTH);
    assert_eq!(cache.list_work().drawn, 8);

    let built = deck(&s);
    let missing = cache.kept_list_picture(&ctx, &built, MasterPage::Layout(0, 9), WIDTH);
    assert!(
        matches!(
            &missing,
            Err(CanvasError::Product(e))
                if matches!(e.downcast_ref::<SlideError>(), Some(SlideError::NoLayout(0, 9)))
        ),
        "{missing:?}"
    );
    let missing = cache.kept_list_picture(&ctx, &built, MasterPage::Master(4), WIDTH);
    assert!(
        matches!(
            &missing,
            Err(CanvasError::Product(e))
                if matches!(e.downcast_ref::<SlideError>(), Some(SlideError::NoMaster(4)))
        ),
        "{missing:?}"
    );
}

#[test]
fn closing_the_view_lets_go_of_its_pages_and_pictures() {
    let s = session();
    let ctx = egui::Context::default();
    let mut cache = MasterPageCache::default();
    draw_all(&mut cache, &s);
    list_all(&ctx, &mut cache, &s, WIDTH);
    assert_eq!(cache.drawn_count(), 3);
    cache.release();
    assert_eq!(cache.drawn_count(), 0);
    assert_eq!(cache.list_kept(), 0);
    draw_all(&mut cache, &s);
    assert_eq!(cache.work().drawn, 6, "drawn again when the view opens");
}

#[test]
fn the_words_being_typed_in_the_masters_title_are_drawn_alone_on_its_page() {
    let s = session();
    let deck = deck(&s);
    let fonts = DeckFonts::new(&deck, s.files(), s.fonts()).unwrap();
    let options = fonts.options();
    let drawer = MasterPageDrawer::new(&deck, &options);
    let key = format!("{}/0", deck.masters[0].key);
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 0),
            end: TextPos::new(0, 0),
        },
        text: "제목",
    }];
    let composing = Composing {
        key: &key,
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    // Page 0 is the master's own.
    let alone = drawer
        .compose(0, &composing, DrawnFor::default())
        .unwrap()
        .expect("the master's title drawn alone");
    let words: String = alone
        .text
        .iter()
        .filter(|t| t.key == key)
        .flat_map(|t| t.boxes.iter().map(|b| b.text))
        .collect();
    assert_eq!(words, "제목");
    // A layout's page holds no element of the master's to compose.
    assert!(
        drawer
            .compose(1, &composing, DrawnFor::default())
            .unwrap()
            .is_none()
    );
}
