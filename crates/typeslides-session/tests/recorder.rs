//! Who is told of a session's changes (`Session::set_recorder`). Every way the files of a
//! writing session change is told with what takes the change back: applied to the files the
//! session began with, the changes told give the files it holds, byte for byte, and what takes
//! them back gives those files again. What does not stay is told to nobody.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::slice;
use std::time::Duration;

use common::{blue_png, deck_copy, session};
use typecore_doc::{Files, Sources};
use typecore_session::{
    Applied, Change, ComposedText, ComposedWords, ElementPatches, Part, Recorder, Session,
    SessionError, SourcePatch, Typing,
};
use typeslides_session::SlidesSession;

const ONE: &str = "slides/one.tsx";
const PICTURE: &str = "img/a.png";

/// One change as it was told.
pub(crate) struct Told {
    pub(crate) step: String,
    changes: Vec<Change>,
    back: Vec<Change>,
    lost: BTreeSet<String>,
}

/// Keeps all it is told.
#[derive(Default)]
pub(crate) struct Kept(Vec<Told>);

impl Recorder for Kept {
    fn record(&mut self, applied: &Applied<'_>, files: &Sources) {
        for (n, change) in applied.changes.iter().enumerate() {
            let last = applied.changes[n + 1..]
                .iter()
                .all(|after| after.file() != change.file());
            if let Change::Write { file, bytes } = change
                && last
            {
                let held = files.read(file).ok().map(|b| b.to_vec());
                assert_eq!(&held, bytes, "{file} is held as the change told wrote it");
            }
        }
        for (change, back) in applied.pairs() {
            assert_eq!(back.is_none(), applied.lost.contains(change.file()));
            assert!(back.is_none_or(|b| b.file() == change.file()));
        }
        self.0.push(Told {
            step: format!("{:?}", applied.step),
            changes: applied.changes.to_vec(),
            back: applied.back.to_vec(),
            lost: applied.lost.clone(),
        });
    }
}

pub(crate) fn told(s: &Session) -> &[Told] {
    &s.recorder::<Kept>().expect("the recorder is held").0
}

fn files_of(s: &Session) -> Files {
    s.files().to_files().unwrap()
}

fn text(s: &Session, file: &str) -> String {
    String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap()
}

fn patch(s: &Session, file: &str, find: &str, with: &str) -> SourcePatch {
    let source = text(s, file);
    let at = source.find(find).unwrap_or_else(|| panic!("{find:?}"));
    SourcePatch {
        file: file.into(),
        range: at..at + find.len(),
        text: with.into(),
    }
}

fn applied<'a>(files: Files, changes: impl Iterator<Item = &'a Change>) -> Files {
    let mut files = Sources::from_files(files);
    for change in changes {
        change.apply(&mut files).unwrap();
    }
    files.to_files().unwrap()
}

/// The changes told give `now` from `start`, and what takes them back gives `start` again.
pub(crate) fn replays(s: &Session, start: &Files) {
    let now = files_of(s);
    let there = applied(start.clone(), told(s).iter().flat_map(|t| &t.changes));
    assert!(there == now, "the changes told do not give the files held");
    let back = applied(now, told(s).iter().rev().flat_map(|t| &t.back));
    assert!(
        &back == start,
        "what takes the changes back does not give the files before"
    );
}

/// Types `letter` after the first `after` of the slide.
fn letter(s: &mut Session, after: &str, letter: &str, at: u64) {
    let source = text(s, ONE);
    let to = source.find(after).unwrap() + after.len();
    let typed = SourcePatch {
        file: ONE.into(),
        range: to..to,
        text: letter.into(),
    };
    s.type_text(&typed, "one/title", Duration::from_millis(at))
        .unwrap();
}

#[test]
fn every_change_of_the_files_is_told_with_what_takes_it_back() {
    let root = deck_copy("recorder-every-change");
    let mut s = Session::open(&root, None).unwrap();
    let start = files_of(&s);
    s.set_recorder(Box::new(Kept::default())).unwrap();
    let mut steps = 0;
    let mut one_more = |s: &Session, step: &str| {
        steps += 1;
        assert_eq!(told(s).len(), steps, "after {step}");
        assert_eq!(told(s)[steps - 1].step, step);
        replays(s, &start);
    };

    let retitled = patch(&s, ONE, "분기 보고", "연간 보고");
    s.edit(&[retitled]).unwrap();
    one_more(&s, "Made(Edit)");

    let note = patch(&s, ONE, "매출 증가", "매출 감소");
    s.edit_changes(&[
        Change::Write {
            file: "data/added.csv".into(),
            bytes: Some(b"a,b\n1,2\n".to_vec()),
        },
        Change::Patch(note),
        Change::Write {
            file: PICTURE.into(),
            bytes: Some(blue_png()),
        },
    ])
    .unwrap();
    one_more(&s, "Made(Edit)");

    letter(&mut s, "연간 보고", "서", 0);
    one_more(&s, "Typed { node: \"one/title\" }");
    letter(&mut s, "연간 보고서", "!", 100);
    one_more(&s, "Typed { node: \"one/title\" }");

    // Two patches of one key, the later text first and the second in the text the first left.
    let far = patch(&s, ONE, "매출 감소", "매출 유지");
    let near = patch(&s, ONE, "연간 보고서!", "연간 보고서");
    let caret = near.range.end;
    s.type_patches(
        &[far, near],
        &Typing {
            node: "one/title",
            file: ONE,
            from: caret,
            caret,
            deletes: false,
            at: Duration::from_millis(200),
        },
    )
    .unwrap();
    one_more(&s, "Typed { node: \"one/title\" }");

    let end = {
        let source = text(&s, ONE);
        source.find("연간 보고서").unwrap() + "연간 보고서".len()
    };
    let shown: Vec<ComposedText> = ["ㅎ", "하", "한"]
        .iter()
        .map(|t| ComposedText {
            patch: SourcePatch {
                file: ONE.into(),
                range: end..end,
                text: (*t).into(),
            },
            chars: 1,
        })
        .collect();
    s.type_composed(&ComposedWords {
        key: "one/0",
        cell: None,
        node: "one/title",
        at: Duration::from_millis(300),
        paragraph: 0,
        offset: 6,
        replaced: 0,
        texts: &shown,
        joins: false,
        splits: false,
    })
    .unwrap();
    one_more(&s, "Typed { node: \"one/title\" }");

    let agents = patch(&s, ONE, "매출 유지", "매출 보합");
    s.agent_edit(
        "Claude",
        &[ElementPatches {
            element: "one/note".into(),
            patches: vec![agents],
        }],
    )
    .unwrap();
    one_more(&s, "Made(Agent { name: \"Claude\" })");
    s.revert_part(0, 0).unwrap();
    one_more(
        &s,
        "Made(Revert { agent: \"Claude\", element: \"one/note\" })",
    );

    let judged = vec![Change::Patch(patch(&s, ONE, "매출 유지", "매출 급증"))];
    let part = Part {
        element: "one/note".into(),
        changes: vec![0],
    };
    let refused = s
        .agent_changes("Codex", judged, vec![part], |_| None::<()>)
        .unwrap();
    assert!(refused.is_none());
    one_more(&s, "Made(Agent { name: \"Codex\" })");

    s.set_file("data/added.csv", None).unwrap();
    one_more(&s, "Made(Edit)");

    // A drag is told once, as it is let go.
    for (from, to) in [
        ("매출 급증", "매출 급증 1"),
        ("매출 급증 1", "매출 급증 12"),
    ] {
        let dragged = Change::Patch(patch(&s, ONE, from, to));
        s.draft(&[dragged]).unwrap();
    }
    assert!(s.keep_draft().unwrap());
    one_more(&s, "Made(Edit)");

    assert!(s.undo().unwrap());
    one_more(&s, "Undone(Edit)");
    assert!(s.undo().unwrap());
    one_more(&s, "Undone(Edit)");
    assert!(s.undo().unwrap());
    one_more(&s, "Undone(Agent { name: \"Codex\" })");
    assert!(s.redo().unwrap());
    one_more(&s, "Redone(Agent { name: \"Codex\" })");

    // Another program writes a module, adds a file and takes one out.
    let outside = text(&s, ONE).replace("매출 급증", "매출 outside");
    std::fs::write(root.join(ONE), &outside).unwrap();
    std::fs::write(root.join("notes.txt"), "a note").unwrap();
    std::fs::remove_file(root.join(PICTURE)).unwrap();
    let paths = [ONE, "notes.txt", PICTURE].map(String::from).into();
    assert!(s.sync(&paths).unwrap());
    one_more(&s, "Made(External)");
    let given = BTreeMap::from([(
        ONE.to_string(),
        Some(outside.replace("outside", "given").into_bytes()),
    )]);
    assert!(s.take_outside(given).unwrap());
    one_more(&s, "Made(External)");

    let folder = BTreeMap::from([
        (ONE.to_string(), Some(outside.into_bytes())),
        ("notes.txt".to_string(), None),
    ]);
    s.refuse_writes(folder).unwrap();
    one_more(&s, "Refused");
    assert!(told(&s).iter().all(|t| t.lost.is_empty()));
}

#[test]
fn writes_the_folder_refused_are_told_without_the_draft_taken_back_with_them() {
    let mut s = session();
    let start = files_of(&s);
    let folder = text(&s, ONE);
    s.set_recorder(Box::new(Kept::default())).unwrap();
    let typed = patch(&s, ONE, "분기 보고", "연간 보고");
    s.edit(&[typed]).unwrap();
    let dragged = Change::Patch(patch(&s, ONE, "매출 증가", "매출 감소"));
    s.draft(&[dragged]).unwrap();
    let refused = BTreeMap::from([(ONE.to_owned(), Some(folder.clone().into_bytes()))]);
    s.refuse_writes(refused).unwrap();
    assert_eq!(text(&s, ONE), folder);
    let steps: Vec<&str> = told(&s).iter().map(|t| t.step.as_str()).collect();
    assert_eq!(steps, ["Made(Edit)", "Refused"]);
    replays(&s, &start);
}

#[test]
fn a_draft_settled_by_the_next_change_is_told_before_it() {
    let mut s = session();
    let start = files_of(&s);
    s.set_recorder(Box::new(Kept::default())).unwrap();
    let dragged = Change::Patch(patch(&s, ONE, "매출 증가", "매출 감소"));
    s.draft(&[dragged]).unwrap();
    assert!(
        told(&s).is_empty(),
        "a value still dragged is told to nobody"
    );
    let after = patch(&s, ONE, "분기 보고", "연간 보고");
    s.edit(&[after]).unwrap();
    let steps: Vec<&str> = told(&s).iter().map(|t| t.step.as_str()).collect();
    assert_eq!(steps, ["Made(Edit)", "Made(Edit)"]);
    replays(&s, &start);
}

#[test]
fn a_file_whose_bytes_are_gone_is_told_lost() {
    let root = deck_copy("recorder-lost");
    let mut s = Session::open(&root, None).unwrap();
    s.set_recorder(Box::new(Kept::default())).unwrap();
    s.set_asset_budget(0);
    std::fs::write(root.join(PICTURE), blue_png()).unwrap();
    assert!(s.sync(&BTreeSet::from([PICTURE.to_string()])).unwrap());
    let [only] = told(&s) else {
        panic!("one change");
    };
    assert_eq!(only.lost, BTreeSet::from([PICTURE.to_string()]));
    assert_eq!(
        only.changes,
        [Change::Write {
            file: PICTURE.into(),
            bytes: Some(blue_png())
        }]
    );
    assert!(only.back.is_empty(), "nothing brings the bytes before back");
}

#[test]
fn what_does_not_stay_is_told_to_nobody() {
    let mut s = session();
    s.set_recorder(Box::new(Kept::default())).unwrap();
    let outside_the_file = SourcePatch {
        file: ONE.into(),
        range: 0..usize::MAX,
        text: String::new(),
    };
    assert!(s.edit(slice::from_ref(&outside_the_file)).is_err());
    assert!(
        s.type_text(&outside_the_file, "one/title", Duration::ZERO)
            .is_err()
    );
    let judged = vec![Change::Patch(patch(&s, ONE, "분기 보고", "연간 보고"))];
    let refused = s
        .agent_changes("Claude", judged, Vec::new(), |_| Some("no"))
        .unwrap();
    assert_eq!(refused, Some("no"));
    let dragged = Change::Patch(patch(&s, ONE, "매출 증가", "매출 감소"));
    s.draft(&[dragged]).unwrap();
    assert!(s.drop_draft().unwrap());
    assert!(!s.undo().unwrap());
    let same = s.files().read(ONE).unwrap().to_vec();
    assert!(
        !s.take_outside(BTreeMap::from([(ONE.to_string(), Some(same))]))
            .unwrap()
    );
    assert!(told(&s).is_empty());
}

#[cfg(unix)]
#[test]
fn an_edit_the_folder_refuses_is_told_to_nobody() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::PathBuf;

    /// A folder that takes no file, until the test ends.
    struct Closed(PathBuf);
    impl Drop for Closed {
        fn drop(&mut self) {
            let _ = set_permissions(&self.0, Permissions::from_mode(0o755));
        }
    }

    let root = deck_copy("recorder-refused-write");
    let mut s = Session::open(&root, None).unwrap();
    s.set_recorder(Box::new(Kept::default())).unwrap();
    let slides = root.join("slides");
    set_permissions(&slides, Permissions::from_mode(0o555)).unwrap();
    let _closed = Closed(slides);
    let before = files_of(&s);
    let retitled = patch(&s, ONE, "분기 보고", "연간 보고");
    assert!(s.edit(slice::from_ref(&retitled)).is_err());
    assert!(s.type_text(&retitled, "one/title", Duration::ZERO).is_err());
    let judged = vec![Change::Patch(retitled)];
    assert!(
        s.agent_changes("Claude", judged, Vec::new(), |_| None::<()>)
            .is_err()
    );
    assert!(files_of(&s) == before);
    assert!(told(&s).is_empty());
}

#[test]
fn a_session_that_views_takes_no_recorder() {
    let root = deck_copy("recorder-viewing");
    let mut s = Session::view(&root, None).unwrap();
    assert!(matches!(
        s.set_recorder(Box::new(Kept::default())),
        Err(SessionError::Viewing)
    ));
    assert!(s.recorder::<Kept>().is_none());
}
