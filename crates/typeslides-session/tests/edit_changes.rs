//! File changes of every kind apply as one step of the history (`Session::edit_changes`): a new
//! slide is its module and the deck module's import and call, a deleted slide the reverse, a
//! pasted picture the file and the reference to it. The step is atomic, built once through the
//! fast path (equal to the full path), taken back by one undo, and does the work of the modules
//! it touches alone. The tree a build evaluated is read by borrow (`Session::evaluated`).

use crate::common;

use common::{blue_png, compare, deck_copy, deck_files, session};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_registry::part::PartChanges;
use typecore_session::Session;
use typecore_session::SessionError;
use typecore_session::{Change, Origin, SourcePatch};
use typeslides_doc::evaluate;
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_registry::kinds::SLIDE;
use typeslides_session::SlidesSession;

const K: usize = 30;

const THREE: &str = r#"import { P, Slide, TextBox, Title } from "@typeslides/components";

export default function Three() {
  return (
    <Slide layout="title-content" key="three">
      <Title>전망</Title>
      <TextBox key="outlook" frame={{ x: "3cm", y: "6cm", width: "12cm", height: "6cm" }}>
        <P>다음 분기</P>
      </TextBox>
    </Slide>
  );
}
"#;

fn text(s: &Session, file: &str) -> String {
    String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap()
}

fn patch(file: &str, source: &str, find: &str, with: &str) -> Change {
    let at = source.find(find).unwrap_or_else(|| panic!("{find:?}"));
    Change::Patch(SourcePatch {
        file: file.into(),
        range: at..at + find.len(),
        text: with.into(),
    })
}

/// The changes that add a third slide: its module, and the deck module's import and call.
fn add_slide(s: &Session) -> Vec<Change> {
    let deck = text(s, "deck.tsx");
    vec![
        Change::Write {
            file: "slides/three.tsx".into(),
            bytes: Some(THREE.as_bytes().to_vec()),
        },
        patch(
            "deck.tsx",
            &deck,
            "    <Two />\n",
            "    <Two />\n    <Three />\n",
        ),
        patch(
            "deck.tsx",
            &deck,
            "import Two from \"./slides/two\";\n",
            "import Two from \"./slides/two\";\nimport Three from \"./slides/three\";\n",
        ),
    ]
}

/// The changes that remove the third slide again.
fn remove_slide(s: &Session) -> Vec<Change> {
    let deck = text(s, "deck.tsx");
    vec![
        patch("deck.tsx", &deck, "    <Three />\n", ""),
        patch(
            "deck.tsx",
            &deck,
            "import Three from \"./slides/three\";\n",
            "",
        ),
        Change::Write {
            file: "slides/three.tsx".into(),
            bytes: None,
        },
    ]
}

fn slides(s: &Session) -> usize {
    DeckModel::of(s.built().unwrap()).deck.slides.len()
}

fn files_of(s: &Session) -> Files {
    s.files().to_files().unwrap()
}

fn built_slides(before: Work, s: &Session) -> (u64, u64) {
    let now = s.work();
    (
        now.parts.parts_built - before.parts.parts_built,
        now.parts.parts_reused - before.parts.parts_reused,
    )
}

#[test]
fn a_new_slide_is_one_step_that_builds_that_slide_alone() {
    let mut s = session();
    let original = files_of(&s);
    let steps = s.history().entries().len();
    let work = s.work();
    s.edit_changes(&add_slide(&s)).unwrap();
    compare(&s).unwrap();
    assert_eq!(slides(&s), 3);
    assert_eq!(s.history().entries().len(), steps + 1, "one step");
    let after = s.work();
    assert_eq!(after.evaluations - work.evaluations, 1, "one build");
    assert_eq!(after.builds - work.builds, 1, "{after:?}");
    assert_eq!(after.transforms - work.transforms, 2, "deck and new slide");
    assert_eq!(built_slides(work, &s), (1, 2), "{after:?}");

    assert!(s.undo().unwrap());
    compare(&s).unwrap();
    assert_eq!(slides(&s), 2);
    assert_eq!(files_of(&s), original, "one undo takes the whole step back");
    assert_eq!(s.history().entries().len(), steps);

    assert!(s.redo().unwrap());
    compare(&s).unwrap();
    assert_eq!(slides(&s), 3);
    assert_eq!(text(&s, "slides/three.tsx"), THREE);
}

#[test]
fn a_step_the_app_names_keeps_its_name_through_undo_and_redo() {
    let mut s = session();
    let steps = s.history().entries().len();
    let named = Origin::Named {
        name: "Put back".to_string(),
    };
    s.named_changes(&add_slide(&s), "Put back").unwrap();
    assert!(s.undo().unwrap());
    assert!(s.redo().unwrap());
    compare(&s).unwrap();
    let entries = s.history().entries();
    assert_eq!(entries.len(), steps + 1);
    assert_eq!(entries.last().map(|e| &e.origin), Some(&named));
}

#[test]
fn a_removed_slide_is_one_step_and_one_undo_gives_back_its_bytes() {
    let mut s = session();
    s.edit_changes(&add_slide(&s)).unwrap();
    let with = files_of(&s);
    let steps = s.history().entries().len();
    s.edit_changes(&remove_slide(&s)).unwrap();
    compare(&s).unwrap();
    assert_eq!(slides(&s), 2);
    assert!(s.files().read("slides/three.tsx").is_err());
    assert_eq!(s.history().entries().len(), steps + 1);
    assert!(s.undo().unwrap());
    compare(&s).unwrap();
    assert_eq!(files_of(&s), with);
    assert!(s.redo().unwrap());
    compare(&s).unwrap();
    assert_eq!(slides(&s), 2);
}

#[test]
fn a_picture_and_the_reference_to_it_are_one_step() {
    let mut s = session();
    let original = files_of(&s);
    let one = text(&s, "slides/one.tsx");
    s.edit_changes(&[
        Change::Write {
            file: "img/b.png".into(),
            bytes: Some(blue_png()),
        },
        patch("slides/one.tsx", &one, "img/a.png", "img/b.png"),
    ])
    .unwrap();
    compare(&s).unwrap();
    assert!(text(&s, "slides/one.tsx").contains("img/b.png"));
    assert!(s.undo().unwrap());
    compare(&s).unwrap();
    assert_eq!(files_of(&s), original);
}

#[test]
fn a_combination_of_creations_deletions_and_patches_equals_the_full_build_and_undoes() {
    let mut s = session();
    let original = files_of(&s);
    let one = text(&s, "slides/one.tsx");
    let two = text(&s, "slides/two.tsx");
    // Creates a module, patches two, writes a picture, removes a picture and a module:
    // each kind in one step, the second patch to a file the first reached.
    s.edit_changes(&add_slide(&s)).unwrap();
    let before = files_of(&s);
    s.edit_changes(&[
        patch("slides/one.tsx", &one, "분기 보고", "연간 보고"),
        patch("slides/two.tsx", &two, "지역별 현황", "제품별 현황"),
        Change::Write {
            file: "img/b.png".into(),
            bytes: Some(blue_png()),
        },
        Change::Write {
            file: "img/a.png".into(),
            bytes: None,
        },
        Change::Write {
            file: "slides/three.tsx".into(),
            bytes: Some(THREE.replace("전망", "계획").into_bytes()),
        },
    ])
    .unwrap();
    // The picture the first slide shows is gone: the full path and the fast path agree on it.
    compare(&s).unwrap();
    assert!(s.undo().unwrap());
    compare(&s).unwrap();
    assert_eq!(files_of(&s), before);
    assert!(s.redo().unwrap());
    compare(&s).unwrap();
    while s.undo().unwrap() {
        compare(&s).unwrap();
    }
    assert_eq!(files_of(&s), original);
}

#[test]
fn an_edit_whose_change_does_not_apply_changes_nothing() {
    let mut s = session();
    s.take_changes();
    let original = files_of(&s);
    let built: Built = s.built().cloned().unwrap();
    let work = s.work();
    let deck = text(&s, "deck.tsx");
    let outside = Change::Patch(SourcePatch {
        file: "slides/one.tsx".into(),
        range: 1 << 20..(1 << 20) + 1,
        text: "x".into(),
    });
    let mut changes = add_slide(&s);
    changes.push(outside);
    let e = s.edit_changes(&changes).unwrap_err();
    assert!(matches!(e, SessionError::Patch(_)), "{e}");
    assert_eq!(files_of(&s), original);
    assert!(s.history().entries().is_empty());
    assert_eq!(s.work(), work, "nothing was built");
    assert!(s.built() == Some(&built));

    let mut changes = vec![patch("deck.tsx", &deck, "<One />", "<One /> ")];
    changes.push(Change::Write {
        file: "../outside.tsx".into(),
        bytes: Some(Vec::new()),
    });
    let e = s.edit_changes(&changes).unwrap_err();
    assert!(matches!(e, SessionError::BadPath(_)), "{e}");
    assert_eq!(files_of(&s), original);
    assert!(s.history().entries().is_empty());
    assert_eq!(s.work(), work);
    assert_eq!(s.take_changes(), PartChanges::default(), "no slide changed");
}

#[test]
fn an_edit_the_folder_refuses_leaves_the_folder_and_the_deck_as_they_were() {
    let root = deck_copy("edit-changes-refused");
    // A directory where the new slide's file would go: writing the file fails after the deck
    // module, which is written first, was.
    std::fs::create_dir_all(root.join("slides/three.tsx")).unwrap();
    let disk = std::fs::read(root.join("deck.tsx")).unwrap();
    let mut s = Session::open(&root, None).unwrap();
    let original = files_of(&s);
    let work = s.work();
    let e = s.edit_changes(&add_slide(&s)).unwrap_err();
    assert!(matches!(e, SessionError::Io { .. }), "{e}");
    assert_eq!(files_of(&s), original);
    assert_eq!(std::fs::read(root.join("deck.tsx")).unwrap(), disk);
    assert!(s.history().entries().is_empty());
    assert_eq!(s.work(), work);
}

#[test]
fn a_session_that_only_views_its_deck_refuses_the_edit() {
    let root = deck_copy("edit-changes-viewing");
    let mut s = Session::view(&root, None).unwrap();
    let e = s.edit_changes(&add_slide(&s)).unwrap_err();
    assert!(matches!(e, SessionError::Viewing), "{e}");
    assert!(s.files().read("slides/three.tsx").is_err());
}

#[test]
fn an_empty_edit_is_no_step() {
    let mut s = session();
    let work = s.work();
    s.edit_changes(&[]).unwrap();
    assert!(s.history().entries().is_empty());
    assert_eq!(s.work(), work);
}

#[test]
fn one_step_builds_only_the_slides_whose_modules_changed() {
    let mut s = session();
    s.edit_changes(&add_slide(&s)).unwrap();
    s.take_changes();
    let one = text(&s, "slides/one.tsx");
    let three = text(&s, "slides/three.tsx");

    // Two patches to one module: one slide.
    let work = s.work();
    s.edit_changes(&[
        // The later range first: each range is read from the text before the step.
        patch("slides/one.tsx", &one, "매출 증가", "B"),
        patch("slides/one.tsx", &one, "분기 보고", "A"),
    ])
    .unwrap();
    compare(&s).unwrap();
    let after = s.work();
    assert_eq!(built_slides(work, &s), (1, 2), "{after:?}");
    assert_eq!(after.transforms - work.transforms, 1);
    assert_eq!(after.evaluations - work.evaluations, 1);

    // Two modules: two slides, the third reused.
    let one = text(&s, "slides/one.tsx");
    let work = s.work();
    s.edit_changes(&[
        patch("slides/one.tsx", &one, "A", "C"),
        patch("slides/three.tsx", &three, "전망", "계획"),
    ])
    .unwrap();
    compare(&s).unwrap();
    let after = s.work();
    assert_eq!(built_slides(work, &s), (2, 1), "{after:?}");
    assert_eq!(after.transforms - work.transforms, 2);
    assert_eq!(after.evaluations - work.evaluations, 1);
    let changed = s.take_changes();
    assert!(!changed.all, "{changed:?}");
    assert_eq!(changed.keys(SLIDE).collect::<Vec<_>>(), ["one", "three"]);
}

#[test]
fn repeating_the_step_k_times_keeps_what_the_session_holds_flat() {
    let mut s = session();
    s.set_history_limit(4096);
    let mut held = Vec::new();
    for _ in 0..K {
        s.edit_changes(&add_slide(&s)).unwrap();
        assert!(s.undo().unwrap());
        assert!(s.redo().unwrap());
        s.edit_changes(&remove_slide(&s)).unwrap();
        compare(&s).unwrap();
        held.push((s.held_modules(), s.history().size(), s.files().len()));
    }
    assert!(held.iter().all(|h| h.1 <= 4096), "{held:?}");
    assert!(
        (K / 2..K).all(|i| held[i] == held[i - 1]),
        "what the session holds grows with repetition: {held:?}"
    );
    assert_eq!(held[K - 1].0, 5);
    assert_eq!(files_of(&s), deck_files());
}

#[test]
fn the_history_of_the_step_is_bounded() {
    let mut s = session();
    s.set_history_limit(1024);
    for _ in 0..K {
        s.edit_changes(&add_slide(&s)).unwrap();
        s.edit_changes(&remove_slide(&s)).unwrap();
        assert!(s.history().size() <= 1024, "{}", s.history().size());
    }
    assert!(s.history().entries().len() < 2 * K);
}

#[test]
fn the_evaluated_tree_is_the_last_builds_read_by_borrow() {
    let mut s = session();
    let full = evaluate(s.files(), ENTRY).unwrap();
    assert!(s.evaluated().unwrap() == &full);
    let work = s.work();
    let first = s.evaluated().unwrap() as *const _;
    let second = s.evaluated().unwrap() as *const _;
    assert_eq!(first, second, "no copy");
    assert_eq!(s.work(), work, "reading evaluates nothing");

    s.edit_changes(&add_slide(&s)).unwrap();
    let full = evaluate(s.files(), ENTRY).unwrap();
    assert!(s.evaluated().unwrap() == &full, "an edit replaces the tree");
    assert_eq!(s.work().evaluations - work.evaluations, 1);

    // Files that fail before evaluation leave only an older tree: none is given.
    let one = text(&s, "slides/one.tsx");
    s.edit(&[SourcePatch {
        file: "slides/one.tsx".into(),
        range: one.find("<Title>").unwrap()..one.find("<Title>").unwrap() + 1,
        text: String::new(),
    }])
    .unwrap();
    assert!(s.problem().is_some());
    assert!(s.evaluated().is_none());
    assert!(s.undo().unwrap());
    assert!(s.problem().is_none());
    let full = evaluate(s.files(), ENTRY).unwrap();
    assert!(s.evaluated().unwrap() == &full);
}
