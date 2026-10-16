//! Memory and work are budgeted: repeating an edit K times keeps what the session holds flat,
//! and each edit does only the work its change needs, counted per step rather than timed.

mod common;

use std::cell::Cell;

use common::{Rng, blue_png, next_step, session};
use slideglance_session::{AppliedCache, Session, SourcePatch, Work};

const K: usize = 30;

/// Sets the title of the slide in `file` to `text`.
fn title(s: &mut Session, file: &str, text: &str) {
    let source = std::str::from_utf8(&s.files()[file]).unwrap();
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
    let two = std::str::from_utf8(&s.files()["slides/two.tsx"]).unwrap();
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
        let deck = &s.built().unwrap().deck;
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
        let deck = &s.built().unwrap().deck;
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
    assert_eq!(changes.slides.iter().collect::<Vec<_>>(), ["two"]);
    cache.invalidate(&changes);
    fill(&s, &mut cache);
    assert_eq!(computed.get(), 3, "only the edited slide computed again");

    // The master's theme: every slide inherits it.
    let theme = std::str::from_utf8(&s.files()["theme.ts"]).unwrap();
    let at = theme.find("1F4E79").unwrap();
    s.edit(&[SourcePatch {
        file: "theme.ts".into(),
        range: at..at + 6,
        text: "C00000".into(),
    }])
    .unwrap();
    let changes = s.take_changes();
    assert_eq!(changes.slides.len(), 2, "{changes:?}");
    cache.invalidate(&changes);
    fill(&s, &mut cache);
    assert_eq!(computed.get(), 5);

    // Changes add up until taken.
    let mut rng = Rng::new(11);
    for _ in 0..5 {
        next_step(s.files(), &mut rng, false).run(&mut s);
    }
    title(&mut s, "slides/one.tsx", "x");
    title(&mut s, "slides/two.tsx", "y");
    let changes = s.take_changes();
    assert!(changes.all || changes.slides.len() == 2, "{changes:?}");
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
