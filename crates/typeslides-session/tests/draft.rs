//! A draft: a value dragged on a slider is built as it moves, through the fast path, and
//! becomes one step of the history only when it is let go.

use crate::common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::{compare, deck_copy, session};
use typecore_session::Session;
use typecore_session::{Change, SourcePatch};
use typeslides_session::SlidesSession;

const FILE: &str = "slides/one.tsx";

fn text(s: &Session) -> String {
    String::from_utf8(s.files().read(FILE).unwrap().to_vec()).unwrap()
}

/// The patch that writes `to` over the first `from` of the slide's source as it stands.
fn replace(s: &Session, from: &str, to: &str) -> Change {
    let source = text(s);
    let start = source.find(from).unwrap();
    Change::Patch(SourcePatch {
        file: FILE.into(),
        range: start..start + from.len(),
        text: to.into(),
    })
}

#[test]
fn a_dragged_value_is_built_at_each_step_and_kept_as_one_step() {
    let mut s = session();
    let original = text(&s);
    // Three steps of a drag, each written over the value the step before it wrote.
    for (from, to) in [
        ("매출 증가", "매출 증가 1"),
        ("매출 증가 1", "매출 증가 12"),
        ("매출 증가 12", "매출 증가 123"),
    ] {
        let change = replace(&s, from, to);
        s.draft(&[change]).unwrap();
        assert!(s.has_draft());
        assert!(text(&s).contains(to));
        compare(&s).unwrap();
    }
    assert_eq!(
        s.history().depth(),
        (0, 0),
        "a draft records no step while it moves"
    );
    assert!(s.keep_draft().unwrap());
    assert!(!s.has_draft());
    assert_eq!(s.history().depth(), (1, 0), "a kept draft is one step");
    assert!(text(&s).contains("매출 증가 123"));
    compare(&s).unwrap();
    assert!(s.undo().unwrap());
    assert_eq!(text(&s), original, "one undo takes the whole drag back");
    compare(&s).unwrap();
    assert!(s.redo().unwrap());
    assert!(text(&s).contains("매출 증가 123"));
}

#[test]
fn a_dropped_draft_leaves_the_files_and_the_history_as_they_were() {
    let mut s = session();
    let original = text(&s);
    let built = s.built().cloned();
    let change = replace(&s, "매출 증가", "매출 감소");
    s.draft(&[change]).unwrap();
    assert_ne!(text(&s), original);
    assert!(s.drop_draft().unwrap());
    assert_eq!(text(&s), original);
    assert_eq!(s.history().depth(), (0, 0));
    assert_eq!(
        s.built().cloned(),
        built,
        "the build is the one before the draft"
    );
    assert!(!s.drop_draft().unwrap(), "no draft is open any more");
}

#[test]
fn a_draft_answers_what_its_files_held_before_its_first_step() {
    let mut s = session();
    let original = text(&s);
    assert!(s.before_draft(FILE).is_none(), "no draft is open");
    for (from, to) in [("매출 증가", "매출 감소"), ("매출 감소", "매출 유지")] {
        let change = replace(&s, from, to);
        s.draft(&[change]).unwrap();
        assert_eq!(s.before_draft(FILE), Some(original.as_bytes()));
        assert!(s.before_draft("deck.tsx").is_none(), "a file left alone");
    }
    assert!(s.keep_draft().unwrap());
    assert!(s.before_draft(FILE).is_none());
}

#[test]
fn a_draft_answers_the_model_it_was_opened_over_until_it_ends() {
    let mut s = session();
    assert!(s.model_before_draft().is_none(), "no draft is open");
    let model = |s: &Session| Arc::clone(&s.built().unwrap().model);
    let before = model(&s);
    for (from, to) in [("매출 증가", "매출 감소"), ("매출 감소", "매출 유지")] {
        let change = replace(&s, from, to);
        s.draft(&[change]).unwrap();
        assert!(Arc::ptr_eq(s.model_before_draft().unwrap(), &before));
        assert!(!Arc::ptr_eq(&model(&s), &before));
    }
    assert!(s.keep_draft().unwrap());
    assert!(s.model_before_draft().is_none());
    let kept = model(&s);
    let change = replace(&s, "매출 유지", "매출 증가");
    s.draft(&[change]).unwrap();
    assert!(Arc::ptr_eq(s.model_before_draft().unwrap(), &kept));
    assert!(s.drop_draft().unwrap());
    assert!(s.model_before_draft().is_none());
}

#[test]
fn a_draft_back_to_its_start_keeps_no_step() {
    let mut s = session();
    let there = replace(&s, "매출 증가", "매출 감소");
    s.draft(&[there]).unwrap();
    let back = replace(&s, "매출 감소", "매출 증가");
    s.draft(&[back]).unwrap();
    assert!(!s.keep_draft().unwrap(), "nothing changed in the end");
    assert_eq!(s.history().depth(), (0, 0));
}

#[test]
fn another_edit_keeps_an_open_draft_first() {
    let mut s = session();
    let original = text(&s);
    let dragged = replace(&s, "매출 증가", "매출 감소");
    s.draft(&[dragged]).unwrap();
    let typed = replace(&s, "매출 감소", "매출 감소함");
    let Change::Patch(typed) = typed else {
        unreachable!()
    };
    s.edit(&[typed]).unwrap();
    assert!(!s.has_draft());
    assert_eq!(s.history().depth(), (2, 0), "the draft, then the edit");
    s.undo().unwrap();
    assert!(text(&s).contains("매출 감소") && !text(&s).contains("매출 감소함"));
    s.undo().unwrap();
    assert_eq!(text(&s), original);
}

#[test]
fn an_agents_change_keeps_an_open_draft_first() {
    let root = deck_copy("draft-agent");
    let mut s = Session::open(&root, None).unwrap();
    let original = text(&s);
    let dragged = replace(&s, "매출 증가", "매출 감소");
    s.draft(&[dragged]).unwrap();
    let agents = replace(&s, "분기 보고", "연간 보고서");
    let refused = s
        .agent_changes("Claude", vec![agents], Vec::new(), |_| None::<()>)
        .unwrap();
    assert!(refused.is_none());
    assert!(!s.has_draft());
    assert_eq!(
        s.history().depth(),
        (2, 0),
        "the draft, then the agent's step"
    );
    assert!(!s.drop_draft().unwrap(), "no draft is left to take back");
    let held = text(&s);
    assert!(held.contains("매출 감소") && held.contains("연간 보고서"));
    assert_eq!(std::fs::read_to_string(root.join(FILE)).unwrap(), held);
    compare(&s).unwrap();
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(text(&s), original);
}

#[test]
fn writes_the_folder_refused_take_an_open_draft_back() {
    let two = "slides/two.tsx";
    let mut s = session();
    let original = text(&s);
    let folder = s.files().read(two).unwrap().to_vec();
    // An edit of each slide that did not reach the folder, then a draft over the first.
    let typed = replace(&s, "분기 보고", "연간 보고서");
    s.edit_changes(&[typed]).unwrap();
    let retitled = String::from_utf8(folder.clone())
        .unwrap()
        .replace("지역별 현황", "Unwritten");
    s.set_file(two, Some(retitled.into_bytes())).unwrap();
    let edited = text(&s);
    let dragged = replace(&s, "매출 증가", "매출 감소");
    s.draft(&[dragged]).unwrap();
    s.refuse_writes(BTreeMap::from([(two.to_owned(), Some(folder.clone()))]))
        .unwrap();
    assert!(!s.has_draft());
    assert_eq!(
        text(&s),
        edited,
        "the draft's file holds what it held before"
    );
    assert_eq!(s.files().read(two).unwrap().to_vec(), folder);
    compare(&s).unwrap();
    // The file both the refused write and a draft touched holds what the folder does.
    let dragged = replace(&s, "매출 증가", "매출 감소");
    s.draft(&[dragged]).unwrap();
    let refused = BTreeMap::from([(FILE.to_owned(), Some(original.clone().into_bytes()))]);
    s.refuse_writes(refused).unwrap();
    assert!(!s.drop_draft().unwrap());
    assert_eq!(text(&s), original);
    compare(&s).unwrap();
}

#[test]
fn a_draft_is_written_into_the_folder_only_when_it_is_kept() {
    let root = deck_copy("draft-written");
    let mut s = Session::open(&root, None).unwrap();
    let on_disk = || std::fs::read_to_string(root.join(FILE)).unwrap();
    let before = on_disk();
    let change = replace(&s, "매출 증가", "매출 감소");
    s.draft(&[change]).unwrap();
    assert_eq!(on_disk(), before, "a draft writes nothing");
    s.keep_draft().unwrap();
    assert!(on_disk().contains("매출 감소"), "a kept draft is written");
}

#[test]
fn a_viewing_session_takes_no_draft() {
    let mut s = Session::view_files(common::deck_files(), typeslides_doc::ENTRY, None);
    let change = replace(&s, "매출 증가", "매출 감소");
    assert!(s.draft(&[change]).is_err());
    assert!(!s.has_draft());
}
