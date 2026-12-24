//! An agent's changes are built before they are written (`Session::agent_changes`): a change
//! the judge refuses leaves the files held, the deck folder and the history as they were and
//! the build the full path's; a kept one is one step of the history labelled with the agent,
//! with a part per element, written to the folder and taken back by one undo. A value the
//! person drags stays theirs beside it. The work of one agent change does not grow with the deck.

use crate::common;

use common::{compare, deck_copy, deck_of, session};
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_session::Session;
use typecore_session::SessionError;
use typecore_session::{Change, Origin, Part, PartError, SourcePatch};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_session::SlidesSession;

fn text(s: &Session, file: &str) -> String {
    String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap()
}

fn files_of(s: &Session) -> Files {
    s.files().to_files().unwrap()
}

fn patch(s: &Session, file: &str, find: &str, with: &str) -> Change {
    let source = text(s, file);
    let at = source.find(find).unwrap_or_else(|| panic!("{find:?}"));
    Change::Patch(SourcePatch {
        file: file.into(),
        range: at..at + find.len(),
        text: with.into(),
    })
}

/// The title and the note of slide one retitled, one part each.
fn two_elements(s: &Session) -> (Vec<Change>, Vec<Part>) {
    // The later text first, so the earlier patch's range stands in the file it applies to.
    let changes = vec![
        patch(s, "slides/one.tsx", "매출 증가", "매출 감소"),
        patch(s, "slides/one.tsx", "분기 보고", "연간 보고서"),
    ];
    let parts = vec![
        Part {
            element: "one/title".into(),
            changes: vec![1],
        },
        Part {
            element: "one/note".into(),
            changes: vec![0],
        },
    ];
    (changes, parts)
}

/// A change that does not build: the slide module loses its closing tag.
fn broken(s: &Session) -> Vec<Change> {
    vec![patch(s, "slides/one.tsx", "</Slide>", "")]
}

#[test]
fn a_kept_change_is_one_step_named_after_the_agent_and_written() {
    let root = deck_copy("agent-changes-kept");
    let mut s = Session::open(&root, None).unwrap();
    let disk = std::fs::read(root.join("slides/one.tsx")).unwrap();
    let (changes, parts) = two_elements(&s);
    let refused = s
        .agent_changes("Claude", changes, parts, |_| None::<()>)
        .unwrap();
    assert!(refused.is_none());
    compare(&s).unwrap();
    let written = std::fs::read_to_string(root.join("slides/one.tsx")).unwrap();
    assert!(written.contains("연간 보고서") && written.contains("매출 감소"));
    assert_eq!(s.history().depth(), (1, 0));
    let entry = &s.history().entries()[0];
    assert_eq!(
        entry.origin,
        Origin::Agent {
            name: "Claude".into()
        }
    );
    let elements: Vec<_> = entry.parts.iter().map(|p| p.element.as_str()).collect();
    assert_eq!(elements, ["one/title", "one/note"]);
    s.revert_part(0, 0).unwrap();
    assert!(text(&s, "slides/one.tsx").contains("분기 보고"));
    assert!(text(&s, "slides/one.tsx").contains("매출 감소"));
    s.undo().unwrap();
    s.undo().unwrap();
    compare(&s).unwrap();
    assert_eq!(std::fs::read(root.join("slides/one.tsx")).unwrap(), disk);
}

#[test]
fn a_refused_change_leaves_the_files_the_folder_and_the_history() {
    let root = deck_copy("agent-changes-refused");
    let mut s = Session::open(&root, None).unwrap();
    // A step to undo and one to redo, so the refusal is seen to keep both stacks.
    s.edit(&[match patch(&s, "slides/one.tsx", "분기 보고", "분기") {
        Change::Patch(p) => p,
        Change::Write { .. } => unreachable!(),
    }])
    .unwrap();
    s.edit(&[match patch(&s, "slides/one.tsx", "매출 증가", "매출") {
        Change::Patch(p) => p,
        Change::Write { .. } => unreachable!(),
    }])
    .unwrap();
    s.undo().unwrap();
    let held = files_of(&s);
    let disk = std::fs::read(root.join("slides/one.tsx")).unwrap();
    let depth = s.history().depth();
    let mut seen = None;
    let refused = s
        .agent_changes("Claude", broken(&s), Vec::new(), |after| {
            seen = Some(after.problem().is_some());
            after.problem().map(|p| p.to_string())
        })
        .unwrap();
    assert_eq!(seen, Some(true), "the judge read the change built");
    assert!(refused.is_some());
    assert_eq!(files_of(&s), held, "the files held are as they were");
    assert_eq!(std::fs::read(root.join("slides/one.tsx")).unwrap(), disk);
    assert_eq!(
        s.history().depth(),
        depth,
        "no step recorded, the redo kept"
    );
    assert!(s.problem().is_none(), "built back");
    compare(&s).unwrap();
    assert!(s.redo().unwrap(), "the redo stack still holds its step");
}

#[test]
fn a_change_creating_and_removing_files_is_one_step() {
    let mut s = session();
    let before = files_of(&s);
    let deck = text(&s, "deck.tsx");
    let three = "import { Slide, Title } from \"@typeslides/components\";\n\n\
                 export default function Three() {\n  return (\n    <Slide layout=\"title-content\" key=\"three\">\n      \
                 <Title>전망</Title>\n    </Slide>\n  );\n}\n";
    let at = deck.find("    <Two />\n").unwrap() + "    <Two />\n".len();
    let import = deck.find("import Two from \"./slides/two\";\n").unwrap()
        + "import Two from \"./slides/two\";\n".len();
    let changes = vec![
        Change::Write {
            file: "slides/three.tsx".into(),
            bytes: Some(three.as_bytes().to_vec()),
        },
        Change::Patch(SourcePatch {
            file: "deck.tsx".into(),
            range: at..at,
            text: "    <Three />\n".into(),
        }),
        Change::Patch(SourcePatch {
            file: "deck.tsx".into(),
            range: import..import,
            text: "import Three from \"./slides/three\";\n".into(),
        }),
    ];
    let parts = vec![Part {
        element: "three".into(),
        changes: vec![0, 1],
    }];
    assert!(
        s.agent_changes("Codex", changes, parts, |_| None::<()>)
            .unwrap()
            .is_none()
    );
    compare(&s).unwrap();
    assert_eq!(DeckModel::of(s.built().unwrap()).deck.slides.len(), 3);
    s.undo().unwrap();
    assert_eq!(files_of(&s), before);
    compare(&s).unwrap();
}

#[test]
fn a_write_outside_the_deck_or_a_part_naming_no_change_is_refused() {
    let mut s = session();
    let before = files_of(&s);
    let work = s.work();
    let outside = vec![Change::Write {
        file: "../escape.tsx".into(),
        bytes: Some(b"x".to_vec()),
    }];
    let e = s
        .agent_changes("Claude", outside, Vec::new(), |_| None::<()>)
        .unwrap_err();
    assert!(matches!(e, SessionError::BadPath(_)), "{e}");
    let (changes, _) = two_elements(&s);
    let parts = vec![Part {
        element: "one/title".into(),
        changes: vec![2],
    }];
    let e = s
        .agent_changes("Claude", changes, parts, |_| None::<()>)
        .unwrap_err();
    assert!(matches!(e, SessionError::Part(PartError::Missing)), "{e}");
    assert_eq!(files_of(&s), before);
    assert_eq!(s.work(), work, "nothing built");
    assert!(s.history().entries().is_empty());
}

#[test]
fn a_session_tells_what_stands_in_its_folder_whether_it_holds_it_or_not() {
    let root = deck_copy("stands-in-folder");
    let s = Session::open(&root, None).unwrap();
    std::fs::write(root.join("unseen.ts"), "kept").unwrap();
    for there in [ENTRY, "slides/one.tsx", "slides", "unseen.ts"] {
        assert!(s.stands_in_folder(there).unwrap(), "{there}");
    }
    assert!(!s.stands_in_folder("slides/none.tsx").unwrap());
    // What stands outside the deck is not told.
    let refused = |path: &str| matches!(s.stands_in_folder(path), Err(SessionError::BadPath(_)));
    for outside in ["../none.ts", "slides/../../none.ts", "/etc/hosts"] {
        assert!(refused(outside), "{outside}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("nowhere", root.join("link.ts")).unwrap();
        assert!(
            s.stands_in_folder("link.ts").unwrap(),
            "a link that leads nowhere"
        );
        std::os::unix::fs::symlink(std::env::temp_dir(), root.join("out")).unwrap();
        assert!(refused("out/none.ts"), "a link that leads outside");
    }
    assert!(
        !session().stands_in_folder(ENTRY).unwrap(),
        "a deck without a folder"
    );
}

#[test]
fn a_session_that_only_views_refuses_an_agent_change() {
    let root = deck_copy("agent-changes-viewing");
    let mut s = Session::view(&root, None).unwrap();
    let (changes, parts) = two_elements(&s);
    let e = s
        .agent_changes("Claude", changes, parts, |_| None::<()>)
        .unwrap_err();
    assert!(matches!(e, SessionError::Viewing), "{e}");
}

fn slides_built(before: Work, s: &Session) -> u64 {
    s.work().parts.parts_built - before.parts.parts_built
}

/// The patch retitling slide `i` of a generated deck.
fn retitle(s: &Session, i: usize, title: &str) -> Change {
    let file = format!("slides/s{i}.tsx");
    let source = text(s, &file);
    let from = source.find("<Title>").unwrap() + "<Title>".len();
    let to = source.find("</Title>").unwrap();
    Change::Patch(SourcePatch {
        file,
        range: from..to,
        text: title.into(),
    })
}

#[test]
fn one_agent_change_builds_one_slide_in_a_deck_of_20_and_of_200() {
    for n in [20, 200] {
        let mut s = Session::from_files(deck_of(n), ENTRY, None);
        let work = s.work();
        let kept = vec![retitle(&s, n / 2, "Kept")];
        assert!(
            s.agent_changes("Claude", kept, Vec::new(), |_| None::<()>)
                .unwrap()
                .is_none()
        );
        assert_eq!(slides_built(work, &s), 1, "kept, {n} slides");
        let work = s.work();
        let refused = vec![retitle(&s, n / 2, "Refused")];
        assert!(
            s.agent_changes("Claude", refused, Vec::new(), |_| Some(()))
                .unwrap()
                .is_some()
        );
        assert_eq!(
            slides_built(work, &s),
            2,
            "refused: built forward and back, {n} slides"
        );
    }
}

#[test]
fn a_value_dragged_in_another_file_stays_a_draft_beside_an_agents_edit() {
    let mut s = Session::from_files(deck_of(3), ENTRY, None);
    let before = files_of(&s);
    let drag = patch(&s, "slides/s0.tsx", "Note 0", "Dragged");
    s.draft(&[drag]).unwrap();
    let kept = vec![retitle(&s, 1, "Agent's")];
    assert!(
        s.agent_changes("Claude", kept, Vec::new(), |_| None::<()>)
            .unwrap()
            .is_none()
    );
    assert!(s.has_draft() && s.drafts_file("slides/s0.tsx"));
    assert_eq!(s.history().depth(), (1, 0), "the agent's step alone");
    // Let go of without being made, the value goes and the agent's edit stays.
    assert!(s.drop_draft().unwrap());
    compare(&s).unwrap();
    assert!(text(&s, "slides/s0.tsx").contains("Note 0"));
    assert!(text(&s, "slides/s1.tsx").contains("Agent's"));
    s.undo().unwrap();
    assert_eq!(files_of(&s), before);
}

#[test]
fn a_value_dragged_in_the_file_an_agent_writes_is_a_step_before_it() {
    let mut s = Session::from_files(deck_of(3), ENTRY, None);
    let before = files_of(&s);
    let drag = patch(&s, "slides/s0.tsx", "Note 0", "A longer note, dragged");
    s.draft(&[drag]).unwrap();
    let kept = vec![retitle(&s, 0, "Agent's")];
    assert!(
        s.agent_changes("Claude", kept, Vec::new(), |_| None::<()>)
            .unwrap()
            .is_none()
    );
    assert!(!s.has_draft());
    assert_eq!(s.history().depth(), (2, 0));
    compare(&s).unwrap();
    s.undo().unwrap();
    assert!(text(&s, "slides/s0.tsx").contains("A longer note, dragged"));
    assert!(text(&s, "slides/s0.tsx").contains("<Title>Slide 0</Title>"));
    s.undo().unwrap();
    assert_eq!(files_of(&s), before);
    compare(&s).unwrap();
}
