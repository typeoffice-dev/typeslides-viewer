//! The pictures of the slide layouts the galleries of 「새 슬라이드」 and 「레이아웃」 show: drawn
//! once per layout and size, kept through an edit of a slide, and drawn again for the layout an
//! edit changed alone.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use crate::common;
use crate::pictures::png;

use common::app_fonts;
use typecore_canvas::CanvasError;
use typecore_model::parts::ThemeOverride;
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_session::Session;
use typecore_session::SourcePatch;
use typeslides_canvas::{DeckFonts, LAYOUT_SIZES_KEPT, SlideCache, SlideError};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

const MASTER: &str = "masters/corporate.tsx";
const OPENING: &str = r#"<Layout id="title-content" name="제목 및 내용" type="obj">"#;
const WIDTH: usize = 160;
const MARK: &str = "img/mark.png";

/// The test deck with a second layout, 「빈 화면」, that draws a band of its own.
fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let mut files = typeslides_doc::read_folder(&root).unwrap();
    let master = String::from_utf8(files[MASTER].clone()).unwrap();
    assert!(master.contains(OPENING));
    let blank = r#"<Layout id="blank" name="빈 화면" type="blank">
        <Shape key="band" geometry="rect" fill={{ scheme: "accent2" }} line="none"
               frame={{ x: "0cm", y: "0cm", width: "33.87cm", height: "2cm" }} />
        <Picture key="mark" src="img/mark.png" geometry="rect"
                 frame={{ x: "30cm", y: "16cm", width: "2cm", height: "2cm" }} />
      </Layout>
      "#;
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

/// Where the layout `key` is: its master's index and its own.
fn at(deck: &Deck, key: &str) -> (usize, usize) {
    deck.masters
        .iter()
        .enumerate()
        .find_map(|(m, master)| {
            master
                .layouts
                .iter()
                .position(|l| l.key == key)
                .map(|l| (m, l))
        })
        .unwrap_or_else(|| {
            let keys: Vec<_> = deck
                .masters
                .iter()
                .flat_map(|m| m.layouts.iter().map(|l| l.key.clone()))
                .collect();
            panic!("no layout {key} among {keys:?}")
        })
}

/// Draws every layout of `s` at `width` into `cache`.
fn draw_all(ctx: &egui::Context, s: &Session, cache: &mut SlideCache, width: usize) {
    let fonts = DeckFonts::new(
        &DeckModel::of(s.built().unwrap()).deck,
        s.files(),
        s.fonts(),
    )
    .unwrap();
    let deck = deck(s);
    for (m, master) in deck.masters.iter().enumerate() {
        for l in 0..master.layouts.len() {
            let (_, size) = cache
                .layout_picture(ctx, &deck, m, l, width, &fonts.options())
                .unwrap();
            assert_eq!(size[0], width, "{m} {l}: {size:?}");
            assert!(size[1] > 0 && size[1] < width, "{m} {l}: {size:?}");
        }
    }
}

fn type_letter(s: &mut Session, round: usize) {
    let source = String::from_utf8(s.files().read("slides/words.tsx").unwrap().to_vec()).unwrap();
    let at = source.find("Costs held.").unwrap() + "Costs held.".len() + round;
    s.edit(&[SourcePatch {
        file: "slides/words.tsx".into(),
        range: at..at,
        text: "a".into(),
    }])
    .unwrap();
}

#[test]
fn every_layout_is_drawn_once_per_size_and_released_with_the_galleries() {
    let s = session();
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    let layouts: usize = deck(&s).masters.iter().map(|m| m.layouts.len()).sum();
    assert_eq!(layouts, 2);
    draw_all(&ctx, &s, &mut cache, WIDTH);
    draw_all(&ctx, &s, &mut cache, WIDTH);
    assert_eq!(
        cache.layouts().work().drawn,
        2,
        "the second pass draws none"
    );
    assert_eq!(cache.layouts().kept(), 2);
    draw_all(&ctx, &s, &mut cache, WIDTH * 2);
    assert_eq!(
        cache.layouts().work().drawn,
        4,
        "another size is drawn anew"
    );
    assert_eq!(cache.layouts().kept(), 4);
    draw_all(&ctx, &s, &mut cache, WIDTH * 3);
    assert_eq!(cache.layouts().work().drawn, 6);
    assert_eq!(
        cache.layouts().kept(),
        2 * LAYOUT_SIZES_KEPT,
        "the size used longest ago is dropped"
    );
    draw_all(&ctx, &s, &mut cache, WIDTH * 2);
    assert_eq!(
        cache.layouts().work().drawn,
        6,
        "the size used last is kept"
    );
    // The kept pictures are found without drawing; one not drawn at a size is none.
    let built = deck(&s);
    let blank = at(&built, "blank");
    let kept = cache
        .kept_layout_picture(&ctx, &built, blank.0, blank.1, WIDTH * 2)
        .unwrap();
    assert_eq!(kept.map(|(_, size)| size[0]), Some(WIDTH * 2));
    let none = cache
        .kept_layout_picture(&ctx, &built, blank.0, blank.1, WIDTH * 5)
        .unwrap();
    assert!(none.is_none());
    assert_eq!(cache.layouts().work().drawn, 6, "looking draws nothing");
    cache.release_layouts();
    assert_eq!(cache.layouts().kept(), 0);
    let fonts = DeckFonts::new(
        &DeckModel::of(s.built().unwrap()).deck,
        s.files(),
        s.fonts(),
    )
    .unwrap();
    let missing = cache.layout_picture(&ctx, &deck(&s), 0, 9, WIDTH, &fonts.options());
    assert!(
        matches!(
            &missing,
            Err(CanvasError::Product(e))
                if matches!(e.downcast_ref::<SlideError>(), Some(SlideError::NoLayout(0, 9)))
        ),
        "{missing:?}"
    );
}

/// A letter typed on a slide is a build of its own; the layouts' parts are the same, so every
/// picture is kept and none is drawn, however many letters come.
#[test]
fn a_typed_letter_keeps_every_layout_picture() {
    let mut s = session();
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    draw_all(&ctx, &s, &mut cache, WIDTH);
    let mut last = deck(&s);
    for round in 0..10 {
        type_letter(&mut s, round);
        let built = deck(&s);
        assert!(!Arc::ptr_eq(&built, &last), "round {round}: a new build");
        last = built;
        let shown = Instant::now();
        draw_all(&ctx, &s, &mut cache, WIDTH);
        let took = shown.elapsed();
        assert_eq!(cache.layouts().work().drawn, 2, "round {round}");
        assert_eq!(cache.layouts().kept(), 2, "round {round}");
        eprintln!("letter {round}: layouts shown again in {took:?}");
    }
}

/// An edit of one layout draws that layout again and keeps the other.
#[test]
fn an_edit_of_a_layout_redraws_that_layout_alone() {
    let mut s = session();
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    draw_all(&ctx, &s, &mut cache, WIDTH);
    let source = String::from_utf8(s.files().read(MASTER).unwrap().to_vec()).unwrap();
    let band = r#"fill={{ scheme: "accent2" }}"#;
    let from = source.find(band).unwrap();
    s.edit(&[SourcePatch {
        file: MASTER.into(),
        range: from..from + band.len(),
        text: r#"fill={{ scheme: "accent1" }}"#.into(),
    }])
    .unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let deck = deck(&s);
    assert_eq!(at(&deck, "blank").0, at(&deck, "title-content").0);
    draw_all(&ctx, &s, &mut cache, WIDTH);
    assert_eq!(
        cache.layouts().work().drawn,
        3,
        "「빈 화면」 drawn again, 「제목 및 내용」 kept"
    );
    assert_eq!(cache.layouts().kept(), 2);
}

/// A picture of a layout replaced under the same name draws that layout again.
#[test]
fn a_picture_replaced_under_its_name_redraws_its_layout() {
    let mut s = session();
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    draw_all(&ctx, &s, &mut cache, WIDTH);
    s.set_file(MARK, Some(png([30, 30, 200]))).unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
    draw_all(&ctx, &s, &mut cache, WIDTH);
    assert_eq!(
        cache.layouts().work().drawn,
        3,
        "「빈 화면」 drawn again, 「제목 및 내용」 kept"
    );
}

/// A picture the theme override of a layout names is part of what the layout is drawn from:
/// other bytes under its name draw the layout again, and the same bytes do not.
#[test]
fn a_picture_of_a_theme_override_replaced_under_its_name_redraws_its_layout() {
    let s = session();
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    let mut drawn = |bytes: &[u8]| {
        let path = "ppt/media/override.png".to_owned();
        let mut deck = Arc::unwrap_or_clone(deck(&s));
        let (master, layout) = at(&deck, "blank");
        deck.masters[master].layouts[layout].theme_override = Some(ThemeOverride {
            rels: vec![Relationship {
                id: "rId1".to_owned(),
                kind: RelKind::Image,
                target: RelTarget::Asset(path.clone()),
            }],
            ..ThemeOverride::default()
        });
        deck.assets.insert(path, bytes.to_vec());
        let deck = Arc::new(deck);
        cache
            .layout_picture(
                &ctx,
                &deck,
                master,
                layout,
                WIDTH,
                &RenderOptions::default(),
            )
            .unwrap();
        cache.layouts().work().drawn
    };
    assert_eq!(drawn(b"one"), 1);
    assert_eq!(drawn(b"one"), 1, "the same picture");
    assert_eq!(drawn(b"other"), 2, "another picture under the name");
}
