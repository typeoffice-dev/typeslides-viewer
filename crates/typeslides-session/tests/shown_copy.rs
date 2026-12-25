//! A copy of a deck shown and edited in the deck's place (`Session::show_copy`): the deck behind
//! it stays as it was in its folder, takes what changes there and what its owner makes hold, and
//! the window sees each of the two as a build of the one session it has.

use crate::common;
use crate::supposed::{MODULE, a_slide, slides};

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::deck_copy;
use typecore_doc::Sources;
use typecore_registry::steps::block_on;
use typecore_session::{Applied, Change, Origin, Recorder, Session, SessionError, SourcePatch};
use typeslides_doc::{ENTRY, VariantSelection, build_variant};
use typeslides_session::SlidesSession;

const ONE: &str = "slides/one.tsx";

/// Has the copy hold `words` in the place of `was` of the slide, whatever the deck changes
/// elsewhere, and counts what it is told.
struct Replaces {
    was: String,
    words: String,
    told: usize,
}

impl Replaces {
    fn files(&self, document: &Sources) -> BTreeMap<String, Option<Vec<u8>>> {
        let text = String::from_utf8(document.read(ONE).unwrap().to_vec()).unwrap();
        let text = text.replacen(&self.was, &self.words, 1);
        [(ONE.to_owned(), Some(text.into_bytes()))].into()
    }
}

impl Recorder for Replaces {
    fn record(&mut self, _: &Applied<'_>, _: &Sources) {
        self.told += 1;
    }

    fn follow(
        &mut self,
        document: &Sources,
        changes: &[Change],
    ) -> BTreeMap<String, Option<Vec<u8>>> {
        assert!(!changes.is_empty());
        self.files(document)
    }
}

fn text(s: &Session) -> String {
    String::from_utf8(s.files().read(ONE).unwrap().to_vec()).unwrap()
}

fn on_disk(root: &Path) -> String {
    fs::read_to_string(root.join(ONE)).unwrap()
}

fn patch(s: &Session, find: &str, with: &str) -> SourcePatch {
    let at = text(s).find(find).unwrap_or_else(|| panic!("{find:?}"));
    SourcePatch {
        file: ONE.into(),
        range: at..at + find.len(),
        text: with.into(),
    }
}

/// The session shows what its files build to alone.
fn builds_as_its_files(s: &Session) {
    let files = s.files().to_files().unwrap();
    let alone = build_variant(&files, ENTRY, None, &VariantSelection::default()).unwrap();
    assert!(s.built() == Some(&alone));
}

/// The first words of a title of the slide.
fn title(s: &Session) -> String {
    let text = text(s);
    let (_, rest) = text.split_once("<Title").expect("the slide has a title");
    let words = rest.split_once('>').unwrap().1.split('<').next().unwrap();
    words.to_owned()
}

#[test]
fn a_copy_is_edited_in_the_place_of_its_deck() {
    let root = deck_copy("shown-copy");
    let mut s = Session::open(&root, None).unwrap();
    let deck = text(&s);
    let was = title(&s);
    let replaces = |words: &str| Replaces {
        was: was.clone(),
        words: words.to_owned(),
        told: 0,
    };
    let shown = replaces("Proposed");
    let builds = s.build_number();
    s.take_drawn_changes();
    s.show_copy(shown.files(s.files()), Box::new(shown))
        .unwrap();
    assert!(s.build_number() > builds);
    assert!(!s.take_drawn_changes().is_empty(), "the slide is drawn");
    builds_as_its_files(&s);
    assert!(text(&s).contains("Proposed") && on_disk(&root) == deck);
    let again = s.show_copy(BTreeMap::new(), Box::new(replaces("")));
    assert!(matches!(again, Err(SessionError::Viewing)));

    // An edit and its undo are the copy's alone.
    s.edit(&[patch(&s, "Proposed", "Edited")]).unwrap();
    assert_eq!(s.recorder::<Replaces>().unwrap().told, 1);
    assert!(s.undo().unwrap() && text(&s).contains("Proposed"));
    assert_eq!(on_disk(&root), deck);

    // What its owner makes hold is a step of the deck, written into its folder.
    let step = Change::Patch(patch(s.behind().unwrap(), &was, "Accepted"));
    s.edit_behind::<Replaces>(&[step], Origin::Edit, |r| r.was = "Accepted".into())
        .unwrap();
    assert_eq!(on_disk(&root), deck.replacen(&was, "Accepted", 1));
    assert!(text(&s).contains("Proposed"));
    builds_as_its_files(&s);

    // The deck again, with its own history.
    let builds = s.build_number();
    s.take_drawn_changes();
    assert!(s.show_document() && !s.show_document());
    assert!(s.build_number() > builds && !s.take_drawn_changes().is_empty());
    assert!(s.behind().is_none() && text(&s) == on_disk(&root));
    builds_as_its_files(&s);
    assert!(s.undo().unwrap());
    assert_eq!(on_disk(&root), deck);
}

#[test]
fn a_copy_takes_what_changes_in_the_folder_of_its_deck() {
    let root = deck_copy("shown-copy-outside");
    let mut s = Session::open(&root, None).unwrap();
    let was = title(&s);
    let shown = Replaces {
        was: was.clone(),
        words: "Proposed".to_owned(),
        told: 0,
    };
    s.show_copy(shown.files(s.files()), Box::new(shown))
        .unwrap();
    let outside = format!("// Outside\n{}", on_disk(&root));
    assert!(
        s.take_outside([(ONE.to_owned(), Some(outside.clone().into_bytes()))].into())
            .unwrap()
    );
    assert_eq!(text(&s), outside.replacen(&was, "Proposed", 1));
    assert_eq!(text(s.behind().unwrap()), outside);
    builds_as_its_files(&s);
}

/// An owner that makes the builds in steps makes the copy's first one so too.
#[test]
fn the_first_build_of_a_copy_waits_where_builds_are_put_off() {
    let root = deck_copy("shown-copy-steps");
    let mut s = Session::open(&root, None).unwrap();
    s.put_off_builds(true);
    let shown = Replaces {
        was: title(&s),
        words: "Proposed".to_owned(),
        told: 0,
    };
    s.show_copy(shown.files(s.files()), Box::new(shown))
        .unwrap();
    assert!(s.build_waits());
    block_on(s.build_put_off());
    builds_as_its_files(&s);
}

/// What the session supposes is no part of the deck: a copy leaves it out, and so does the deck
/// behind the copy, while the copy supposes for itself.
#[test]
fn a_copy_is_of_the_deck_as_it_was_made() {
    let root = deck_copy("shown-copy-supposed");
    let mut s = Session::open(&root, None).unwrap();
    let (deck, made) = (on_disk(&root), s.files().to_files().unwrap());
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    let mut apart = s.copy_apart(BTreeMap::new());
    assert_eq!(apart.files().to_files().unwrap(), made);
    block_on(apart.build_put_off());
    assert_eq!(slides(&apart), 2);
    builds_as_its_files(&apart);
    assert!(s.supposes() && slides(&s) == 3, "the deck keeps its own");

    let was = title(&s);
    let shown = Replaces {
        was: was.clone(),
        words: "Proposed".to_owned(),
        told: 0,
    };
    s.show_copy(shown.files(s.files()), Box::new(shown))
        .unwrap();
    assert!(!s.supposes() && slides(&s) == 2);
    let behind = s.behind().unwrap();
    assert!(!behind.supposes() && behind.files().to_files().unwrap() == made);

    // A step of the deck leaves what the copy supposes out of the deck and of the copy.
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    assert_eq!(slides(&s), 3);
    let step = Change::Patch(patch(s.behind().unwrap(), &was, "Accepted"));
    s.edit_behind::<Replaces>(&[step], Origin::Edit, |r| r.was = "Accepted".into())
        .unwrap();
    assert!(!s.behind().unwrap().files().contains_key(MODULE) && !root.join(MODULE).exists());
    assert_eq!(on_disk(&root), deck.replacen(&was, "Accepted", 1));
    builds_as_its_files(&s);

    assert!(s.show_document() && !s.supposes());
    assert_eq!(slides(&s), 2);
    builds_as_its_files(&s);
}
