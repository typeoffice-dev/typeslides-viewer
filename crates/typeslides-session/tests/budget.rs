//! Memory and work are budgeted: repeating an edit K times keeps what the session holds flat,
//! and each edit does only the work its change needs, counted per step rather than timed.

use crate::common;

use std::cell::Cell;

use common::{Rng, blue_png, deck_copy, next_step, session};
use typecore_doc::Work;
use typecore_model::assets::AssetError;
use typecore_session::Session;
use typecore_session::SourcePatch;
use typeslides_doc::DeckModel;
use typeslides_registry::kinds::SLIDE;
use typeslides_session::AppliedCache;
use typeslides_session::SlidesSession;

const K: usize = 30;

/// Sets the title of the slide in `file` to `text`.
fn title(s: &mut Session, file: &str, text: &str) {
    let source = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let start = source.find("<Title>").unwrap() + "<Title>".len();
    let end = source.find("</Title>").unwrap();
    s.edit(&[SourcePatch {
        file: file.into(),
        range: start..end,
        text: text.into(),
    }])
    .unwrap();
}

fn since(before: Work, s: &Session) -> (u64, u64, u64) {
    let now = s.work();
    (
        now.transforms - before.transforms,
        now.evaluations - before.evaluations,
        now.builds - before.builds,
    )
}

#[test]
fn each_edit_does_the_work_its_change_needs() {
    let mut s = session();
    let modules = s.held_modules() as u64;
    assert_eq!(modules, 5, "deck, theme, master and two slides");
    assert_eq!(
        s.work().transforms,
        modules,
        "opening transforms every module once"
    );

    let w = s.work();
    title(&mut s, "slides/one.tsx", "Revenue");
    assert_eq!(
        since(w, &s),
        (1, 1, 1),
        "one module transformed, the deck built"
    );

    let w = s.work();
    let two = String::from_utf8(s.files().read("slides/two.tsx").unwrap().to_vec()).unwrap();
    let at = two.find("note").unwrap();
    s.edit(&[SourcePatch {
        file: "slides/two.tsx".into(),
        range: at..at + 4,
        text: "remark".into(),
    }])
    .unwrap();
    assert_eq!(
        since(w, &s),
        (1, 1, 0),
        "a comment evaluates to the tree already built"
    );

    let w = s.work();
    s.set_file("img/a.png", Some(blue_png())).unwrap();
    assert_eq!(
        since(w, &s),
        (0, 1, 1),
        "a picture builds again, transforming nothing"
    );

    let w = s.work();
    s.undo().unwrap();
    assert_eq!(since(w, &s), (0, 1, 1), "undoing the picture builds again");
}

#[test]
fn repeating_an_edit_k_times_keeps_what_the_session_holds_flat() {
    let mut s = session();
    s.set_history_limit(200);
    let mut cache: AppliedCache<bool> = AppliedCache::default();
    cache.show(["one".to_string()]);
    let mut held = Vec::new();
    for i in 0..K {
        title(
            &mut s,
            "slides/one.tsx",
            if i % 2 == 0 { "A" } else { "BB" },
        );
        cache.invalidate(&s.take_changes());
        let deck = &DeckModel::of(s.built().unwrap()).deck;
        for slide in 0..deck.slides.len() {
            for node in 0..3 {
                cache
                    .get(deck, slide, &[node], |scope| {
                        scope.shows_master_shapes().value
                    })
                    .unwrap();
            }
        }
        held.push((s.held_modules(), s.history().size(), cache.len()));
    }
    // The edits alternate between two titles, so the steps repeat every second edit.
    assert!(held.iter().all(|h| h.1 <= 200), "{held:?}");
    assert!(held.iter().all(|h| h.0 == 5 && h.2 == 3), "{held:?}");
    assert!(
        (K / 2..K).all(|i| held[i] == held[i - 2]),
        "what the session holds grows with repetition: {held:?}"
    );
    cache.show([]);
    assert!(cache.is_empty(), "a slide no longer shown is released");
}

#[test]
fn the_cache_drops_only_the_slides_a_build_changed() {
    let mut s = session();
    let mut cache: AppliedCache<bool> = AppliedCache::default();
    cache.show(["one".to_string(), "two".to_string()]);
    cache.invalidate(&s.take_changes());
    let computed = Cell::new(0);
    let fill = |s: &Session, cache: &mut AppliedCache<bool>| {
        let deck = &DeckModel::of(s.built().unwrap()).deck;
        for slide in 0..deck.slides.len() {
            cache
                .get(deck, slide, &[0], |scope| {
                    computed.set(computed.get() + 1);
                    scope.shows_master_shapes().value
                })
                .unwrap();
        }
    };
    fill(&s, &mut cache);
    assert_eq!((computed.get(), cache.len()), (2, 2));
    fill(&s, &mut cache);
    assert_eq!(computed.get(), 2, "served from the cache");

    title(&mut s, "slides/two.tsx", "Regions");
    let changes = s.take_changes();
    assert!(!changes.all);
    assert_eq!(changes.keys(SLIDE).collect::<Vec<_>>(), ["two"]);
    cache.invalidate(&changes);
    fill(&s, &mut cache);
    assert_eq!(computed.get(), 3, "only the edited slide computed again");

    // The master's theme: every slide inherits it.
    let theme = String::from_utf8(s.files().read("theme.ts").unwrap().to_vec()).unwrap();
    let at = theme.find("1F4E79").unwrap();
    s.edit(&[SourcePatch {
        file: "theme.ts".into(),
        range: at..at + 6,
        text: "C00000".into(),
    }])
    .unwrap();
    let changes = s.take_changes();
    assert_eq!(changes.keys(SLIDE).count(), 2, "{changes:?}");
    cache.invalidate(&changes);
    fill(&s, &mut cache);
    assert_eq!(computed.get(), 5);

    // Changes add up until taken.
    let mut rng = Rng::new(11);
    for _ in 0..5 {
        next_step(&s.files().to_files().unwrap(), &mut rng, false).run(&mut s);
    }
    title(&mut s, "slides/one.tsx", "x");
    title(&mut s, "slides/two.tsx", "y");
    let changes = s.take_changes();
    assert!(
        changes.all || changes.keys(SLIDE).count() == 2,
        "{changes:?}"
    );
    assert!(s.take_changes().is_empty());
}

#[test]
fn a_module_that_leaves_the_deck_is_released() {
    let mut s = session();
    for i in 0..K {
        let path = format!("parts/extra{}.ts", i % 3);
        s.set_file(&path, Some(b"export const x = 1;\n".to_vec()))
            .unwrap();
        assert_eq!(
            s.held_modules(),
            6,
            "the deck's five modules and the one added"
        );
        s.set_file(&path, None).unwrap();
        assert_eq!(s.held_modules(), 5, "the removed module is released");
    }
}

/// Adds a second picture, `img/b.png`, on the second slide.
fn add_second_picture(s: &mut Session) {
    s.set_file("img/b.png", Some(blue_png())).unwrap();
    let two = String::from_utf8(s.files().read("slides/two.tsx").unwrap().to_vec()).unwrap();
    let two = two
        .replacen(
            "import { P, Slide,",
            "import { P, Picture, Slide,",
            1,
        )
        .replacen(
            "    </Slide>",
            "      <Picture key=\"b\" src=\"img/b.png\" geometry=\"rect\"\n               frame={{ x: \"20cm\", y: \"6cm\", width: \"4cm\", height: \"4cm\" }} />\n    </Slide>",
            1,
        );
    s.set_file("slides/two.tsx", Some(two.into_bytes()))
        .unwrap();
    assert!(
        s.problem().is_none(),
        "{:?}",
        s.problem().map(ToString::to_string)
    );
}

#[test]
fn a_deck_opened_from_a_folder_holds_its_files_and_builds_within_one_budget() {
    let root = deck_copy("asset-budget");
    let mut s = Session::open(&root, None).unwrap();
    add_second_picture(&mut s);
    // The files, the build the memo keeps and the build the session shows share one store.
    let built = &DeckModel::of(s.built().unwrap()).deck.assets;
    assert!(built.shares_store(s.files().files()));
    assert_eq!(built.distinct(), 2, "two pictures");
    let (contents, total) = s.files().files().store_held();
    assert_eq!(
        contents, 2,
        "the pictures are the deck's only files that are not modules"
    );
    // The pictures exceed the budget: one of the two is released after every build, for the
    // files and every build alike.
    let budget = total - 1;
    s.set_asset_budget(budget);
    let mut held = Vec::new();
    for i in 0..K {
        title(
            &mut s,
            "slides/one.tsx",
            if i % 2 == 0 { "A" } else { "BB" },
        );
        let built = &DeckModel::of(s.built().unwrap()).deck.assets;
        assert!(built.shares_store(s.files().files()));
        held.push((
            s.files().files().store_held(),
            built.retained_bytes(),
            s.files().files().retained_bytes(),
        ));
    }
    assert!(
        held.iter().all(|h| h.0.0 == 2 && h.0.1 <= budget),
        "{held:?}"
    );
    assert!(held.iter().all(|h| *h == held[0]), "{held:?}");
    assert_eq!(
        held[0].1, held[0].2,
        "one release for the files and the build"
    );

    // A released picture is read again from the folder, once for every copy, and refused
    // once the file changed.
    let built = s.built().unwrap().clone();
    let deck_model = DeckModel::of(&built);
    let released: Vec<String> = deck_model
        .deck
        .assets
        .paths()
        .filter(|p| deck_model.deck.assets.get(p).is_none())
        .map(str::to_string)
        .collect();
    assert_eq!(released.len(), 1, "{released:?}");
    let path = &released[0];
    let on_disk = std::fs::read(root.join(path)).unwrap();
    assert_eq!(
        &*deck_model.deck.assets.load(path).unwrap(),
        on_disk.as_slice()
    );
    assert!(
        s.files().files().get(path).is_some(),
        "the load holds the bytes for the files too"
    );
    deck_model.deck.assets.release_to(0);
    assert_eq!(s.files().files().store_held().1, 0);
    std::fs::write(root.join(path), b"not the picture").unwrap();
    assert_eq!(
        deck_model.deck.assets.load(path).err(),
        Some(AssetError::Changed { path: path.clone() })
    );
}

#[test]
fn an_edit_to_a_released_picture_is_undone_from_the_folder() {
    let root = deck_copy("released-undo");
    let mut s = Session::open(&root, None).unwrap();
    s.set_asset_budget(0);
    assert_eq!(
        s.files().files().store_held().1,
        0,
        "every picture released"
    );
    let original = std::fs::read(root.join("img/a.png")).unwrap();
    // The old bytes are read again from the folder before they are replaced, so undo has
    // them.
    s.set_file("img/a.png", Some(blue_png())).unwrap();
    assert_eq!(std::fs::read(root.join("img/a.png")).unwrap(), blue_png());
    s.undo().unwrap();
    assert_eq!(std::fs::read(root.join("img/a.png")).unwrap(), original);
    assert_eq!(
        s.files().id("img/a.png"),
        Some(typecore_model::assets::AssetId::of(&original))
    );
}

#[test]
fn repeating_a_picture_edit_k_times_keeps_the_store_flat() {
    let root = deck_copy("picture-repeat");
    let mut s = Session::open(&root, None).unwrap();
    s.set_history_limit(1 << 20);
    let original = std::fs::read(root.join("img/a.png")).unwrap();
    // Smaller than either picture: every build releases the one it was handed.
    let budget = blue_png().len().min(original.len()) - 1;
    s.set_asset_budget(budget);
    let mut held = Vec::new();
    for i in 0..K {
        let bytes = if i % 2 == 0 {
            blue_png()
        } else {
            original.clone()
        };
        s.set_file("img/a.png", Some(bytes)).unwrap();
        held.push(s.files().files().store_held());
        assert!(s.history().size() <= 1 << 20);
    }
    assert!(held.iter().all(|h| h.0 == 1 && h.1 <= budget), "{held:?}");
    assert!(
        (K / 2..K).all(|i| held[i] == held[i - 2]),
        "what the session holds grows with repetition: {held:?}"
    );
}

#[test]
fn a_deck_in_memory_releases_nothing() {
    let mut s = session();
    let held = DeckModel::of(s.built().unwrap())
        .deck
        .assets
        .retained_bytes();
    assert!(held > 0);
    s.set_asset_budget(0);
    title(&mut s, "slides/one.tsx", "A");
    assert_eq!(
        DeckModel::of(s.built().unwrap())
            .deck
            .assets
            .retained_bytes(),
        held
    );
}

#[test]
fn a_picture_changed_under_its_path_redraws_its_slide_and_leaves_applied_values() {
    let mut s = session();
    s.take_changes();
    s.take_drawn_changes();
    s.set_file("img/a.png", Some(blue_png())).unwrap();
    let applied = s.take_changes();
    assert!(applied.is_empty(), "no part changed: {applied:?}");
    let drawn = s.take_drawn_changes();
    assert!(!drawn.all, "{drawn:?}");
    assert_eq!(drawn.keys(SLIDE).collect::<Vec<_>>(), ["one"]);
    assert!(s.take_drawn_changes().is_empty());

    // A part change is a drawing change too.
    title(&mut s, "slides/two.tsx", "Regions");
    assert_eq!(s.take_changes().keys(SLIDE).collect::<Vec<_>>(), ["two"]);
    assert_eq!(
        s.take_drawn_changes().keys(SLIDE).collect::<Vec<_>>(),
        ["two"]
    );
}
