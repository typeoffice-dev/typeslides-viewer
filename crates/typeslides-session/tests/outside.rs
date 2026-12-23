//! A change made from outside, handed to the session as the files' bytes now
//! ([`Session::take_outside`], what the browser's poll of a local folder gives it), enters a
//! writing session's history as one step and builds the slides it changed alone, as the fast
//! path a full build equals; writes the folder refused are taken back
//! ([`Session::refuse_writes`]).

use crate::common;

use std::collections::BTreeMap;

use typecore_session::Origin;
use typecore_session::Session;
use typecore_session::SessionError;
use typeslides_registry::kinds::SLIDE;

fn two_retitled(s: &Session, title: &str) -> Vec<u8> {
    let text = String::from_utf8(s.files().read("slides/two.tsx").unwrap().to_vec()).unwrap();
    text.replace("지역별 현황", title).into_bytes()
}

#[test]
fn a_change_from_outside_is_one_step_and_rebuilds_its_slide() {
    let mut s = common::session();
    s.take_drawn_changes();
    let changed = BTreeMap::from([(
        "slides/two.tsx".to_owned(),
        Some(two_retitled(&s, "Outside")),
    )]);
    assert!(s.take_outside(changed).unwrap());
    assert_eq!(
        s.take_drawn_changes().keys(SLIDE).collect::<Vec<_>>(),
        ["two"]
    );
    let origins: Vec<Origin> = s
        .history()
        .entries()
        .iter()
        .map(|e| e.origin.clone())
        .collect();
    assert_eq!(origins, [Origin::External]);
    common::compare(&s).unwrap();
    assert!(s.undo().unwrap(), "a writing session undoes it");
    common::compare(&s).unwrap();
}

#[test]
fn the_bytes_the_session_holds_are_no_change() {
    let mut s = common::session();
    let work = s.work();
    let same = BTreeMap::from([(
        "slides/two.tsx".to_owned(),
        Some(s.files().read("slides/two.tsx").unwrap().to_vec()),
    )]);
    assert!(!s.take_outside(same).unwrap());
    assert_eq!(s.work().builds, work.builds, "nothing built");
    assert!(s.history().entries().is_empty());
}

#[test]
fn a_path_outside_the_deck_is_refused() {
    let mut s = common::session();
    let bad = BTreeMap::from([("../escape.tsx".to_owned(), Some(Vec::new()))]);
    assert!(matches!(s.take_outside(bad), Err(SessionError::BadPath(_))));
}

#[test]
fn writes_the_folder_refused_take_back_what_it_holds_and_drop_the_history() {
    let mut s = common::session();
    let before = s.files().read("slides/two.tsx").unwrap().to_vec();
    s.set_file("slides/two.tsx", Some(two_retitled(&s, "Unwritten")))
        .unwrap();
    assert_eq!(s.history().entries().len(), 1);
    s.take_drawn_changes();
    s.refuse_writes(BTreeMap::from([(
        "slides/two.tsx".to_owned(),
        Some(before.clone()),
    )]))
    .unwrap();
    assert_eq!(s.files().read("slides/two.tsx").unwrap().to_vec(), before);
    assert!(s.history().entries().is_empty());
    assert_eq!(
        s.take_drawn_changes().keys(SLIDE).collect::<Vec<_>>(),
        ["two"]
    );
    common::compare(&s).unwrap();
}
