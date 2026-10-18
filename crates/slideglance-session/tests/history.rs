//! Undo and redo walk one history back to the original source bytes and forward again.

mod common;

use common::{Rng, next_step, session};

#[test]
fn undoing_every_edit_gives_back_the_original_bytes_and_redoing_them_the_edited() {
    let mut s = session();
    let original = s.files().to_files().unwrap();
    let mut rng = Rng::new(3);
    for _ in 0..30 {
        next_step(&s.files().to_files().unwrap(), &mut rng, false).run(&mut s);
    }
    let edited = s.files().to_files().unwrap();
    assert_ne!(edited, original);
    let (steps, _) = s.history().depth();
    assert!(steps > 20, "{steps}: most generated steps change the files");

    let mut undone = 0;
    while s.undo().unwrap() {
        undone += 1;
    }
    assert_eq!(undone, steps);
    assert_eq!(
        s.files().to_files().unwrap(),
        original,
        "undo gives back the original bytes"
    );
    let first = s.built().cloned().unwrap();
    let fresh = session();
    assert_eq!(first.deck, fresh.built().unwrap().deck);

    while s.redo().unwrap() {}
    assert_eq!(
        s.files().to_files().unwrap(),
        edited,
        "redo gives back the edited bytes"
    );
    assert_eq!(s.history().depth(), (steps, 0));
}

#[test]
fn an_edit_is_recorded_as_the_smallest_patch() {
    let mut s = session();
    let one = String::from_utf8(s.files().read("slides/one.tsx").unwrap().to_vec()).unwrap();
    let new = one.replace("매출 증가", "매출 감소");
    s.set_file("slides/one.tsx", Some(new.into_bytes()))
        .unwrap();
    s.undo().unwrap();
    s.redo().unwrap();
    // The undo entry holds the two replaced letters, not the file.
    assert!(
        s.history().size() < 40,
        "{} bytes held for a two-letter edit",
        s.history().size()
    );
}

mod typing {
    use std::time::Duration;

    use slideglance_session::{Origin, Session, SourcePatch, TYPING_PAUSE};

    use super::common::session;

    const FILE: &str = "slides/one.tsx";

    fn text(s: &Session) -> String {
        String::from_utf8(s.files().read(FILE).unwrap().to_vec()).unwrap()
    }

    /// The byte offset just after `marker` in the slide.
    fn after(s: &Session, marker: &str) -> usize {
        text(s).find(marker).unwrap() + marker.len()
    }

    fn insert(at: usize, letter: &str) -> SourcePatch {
        SourcePatch {
            file: FILE.into(),
            range: at..at,
            text: letter.into(),
        }
    }

    /// Types `letters` one by one from `at`, 100 ms apart from `start`; returns the caret.
    fn type_run(
        s: &mut Session,
        node: &str,
        mut at: usize,
        letters: &str,
        start: Duration,
    ) -> usize {
        for (i, c) in letters.chars().enumerate() {
            let letter = c.to_string();
            let when = start + Duration::from_millis(100 * i as u64);
            s.type_text(&insert(at, &letter), node, when).unwrap();
            at += letter.len();
        }
        at
    }

    #[test]
    fn a_typed_run_is_one_step_that_undo_takes_back_whole() {
        let mut s = session();
        let before = text(&s);
        let builds = s.work().builds;
        let at = after(&s, "매출 증가");
        type_run(
            &mut s,
            "one/note/p0",
            at,
            "가나다라마바사아자차",
            Duration::ZERO,
        );
        assert!(text(&s).contains("매출 증가가나다라마바사아자차"));
        assert_eq!(s.history().depth(), (1, 0), "ten letters are one step");
        assert_eq!(s.work().builds - builds, 10, "every letter builds once");
        assert_eq!(s.history().entries()[0].origin, Origin::Edit);
        let typed = text(&s);
        assert!(s.undo().unwrap());
        assert_eq!(text(&s), before, "undo gives back the text before the run");
        assert!(s.redo().unwrap());
        assert_eq!(text(&s), typed);
    }

    #[test]
    fn letters_deleted_inside_the_run_stay_in_its_step() {
        let mut s = session();
        let before = text(&s);
        let at = after(&s, "매출 증가");
        let caret = type_run(&mut s, "n", at, "abc", Duration::ZERO);
        let delete = SourcePatch {
            file: FILE.into(),
            range: caret - 1..caret,
            text: String::new(),
        };
        s.type_text(&delete, "n", Duration::from_millis(400))
            .unwrap();
        type_run(&mut s, "n", caret - 1, "d", Duration::from_millis(500));
        assert!(text(&s).contains("매출 증가abd"));
        assert_eq!(s.history().depth(), (1, 0));
        s.undo().unwrap();
        assert_eq!(text(&s), before);
    }

    #[test]
    fn a_moved_caret_starts_a_new_step() {
        let mut s = session();
        let at = after(&s, "매출 증가");
        type_run(&mut s, "n", at, "ab", Duration::ZERO);
        // The caret moved to the start of the paragraph.
        let at = after(&s, "<P>");
        type_run(&mut s, "n", at, "c", Duration::from_millis(300));
        assert_eq!(s.history().depth(), (2, 0));
    }

    #[test]
    fn a_break_starts_a_new_step_even_at_the_same_caret() {
        let mut s = session();
        let at = after(&s, "매출 증가");
        let caret = type_run(&mut s, "n", at, "ab", Duration::ZERO);
        s.break_typing();
        type_run(&mut s, "n", caret, "c", Duration::from_millis(300));
        assert_eq!(s.history().depth(), (2, 0));
    }

    #[test]
    fn another_text_starts_a_new_step() {
        let mut s = session();
        let at = after(&s, "매출 증가");
        let caret = type_run(&mut s, "n", at, "ab", Duration::ZERO);
        type_run(&mut s, "m", caret, "c", Duration::from_millis(300));
        assert_eq!(s.history().depth(), (2, 0));
    }

    #[test]
    fn a_pause_starts_a_new_step() {
        let mut s = session();
        let at = after(&s, "매출 증가");
        let caret = type_run(&mut s, "n", at, "ab", Duration::ZERO);
        let late = Duration::from_millis(100) + TYPING_PAUSE + Duration::from_millis(1);
        type_run(&mut s, "n", caret, "c", late);
        assert_eq!(s.history().depth(), (2, 0));
        let caret = caret + 1;
        type_run(&mut s, "n", caret, "d", late + TYPING_PAUSE);
        assert_eq!(
            s.history().depth(),
            (2, 0),
            "a pause of exactly the limit keeps the run"
        );
    }

    #[test]
    fn another_edit_starts_a_new_step() {
        let mut s = session();
        let at = after(&s, "매출 증가");
        let caret = type_run(&mut s, "n", at, "ab", Duration::ZERO);
        // An edit after the note leaves the caret where the run left it.
        let logo = after(&s, "key=\"logo");
        s.edit(&[insert(logo, "2")]).unwrap();
        type_run(&mut s, "n", caret, "c", Duration::from_millis(300));
        assert_eq!(s.history().depth(), (3, 0));
    }

    #[test]
    fn an_undo_and_a_redo_end_the_run() {
        let mut s = session();
        let at = after(&s, "매출 증가");
        let caret = type_run(&mut s, "n", at, "ab", Duration::ZERO);
        s.undo().unwrap();
        assert!(s.history().typing().is_none());
        s.redo().unwrap();
        assert!(s.history().typing().is_none());
        // Typing where the redone run left the caret is a step of its own.
        type_run(&mut s, "n", caret, "c", Duration::from_millis(300));
        assert_eq!(s.history().depth(), (2, 0));
    }

    #[test]
    fn a_long_run_holds_no_more_than_its_first_letter() {
        let mut s = session();
        let start = after(&s, "매출 증가");
        let caret = type_run(&mut s, "n", start, "a", Duration::ZERO);
        let first = s.history().size();
        let mut caret = caret;
        for k in 1..1000u64 {
            let at = Duration::from_millis(100 * k);
            if k % 3 == 0 {
                let delete = SourcePatch {
                    file: FILE.into(),
                    range: caret - 1..caret,
                    text: String::new(),
                };
                s.type_text(&delete, "n", at).unwrap();
                caret -= 1;
            } else {
                s.type_text(&insert(caret, "x"), "n", at).unwrap();
                caret += 1;
            }
        }
        assert_eq!(s.history().depth(), (1, 0));
        assert_eq!(
            s.history().size(),
            first,
            "the run's step does not grow with its letters"
        );
        assert_eq!(s.history().entries()[0].changes.len(), 1);
    }
}

mod agent {
    use slideglance_session::{
        ElementPatches, Origin, PartError, Session, SessionError, SourcePatch,
    };

    use super::common::session;

    const FILE: &str = "slides/one.tsx";

    fn text(s: &Session) -> String {
        String::from_utf8(s.files().read(FILE).unwrap().to_vec()).unwrap()
    }

    fn replace(s: &Session, old: &str, new: &str) -> SourcePatch {
        let start = text(s).find(old).unwrap();
        SourcePatch {
            file: FILE.into(),
            range: start..start + old.len(),
            text: new.into(),
        }
    }

    /// An agent edit that changes the title and the note: each element's patch is computed on
    /// the text the patches before it leave.
    fn two_elements(s: &mut Session) {
        let title = replace(s, "분기 보고", "연간 보고서");
        let mut after = text(s);
        after.replace_range(title.range.clone(), &title.text);
        let start = after.find("매출 증가").unwrap();
        let note = SourcePatch {
            file: FILE.into(),
            range: start..start + "매출 증가".len(),
            text: "매출 감소".into(),
        };
        s.agent_edit(
            "Claude",
            &[
                ElementPatches {
                    element: "one/title".into(),
                    patches: vec![title],
                },
                ElementPatches {
                    element: "one/note".into(),
                    patches: vec![note],
                },
            ],
        )
        .unwrap();
    }

    #[test]
    fn an_agent_edit_is_one_step_labelled_with_the_agent() {
        let mut s = session();
        let before = text(&s);
        two_elements(&mut s);
        let edited = text(&s);
        assert!(edited.contains("연간 보고서") && edited.contains("매출 감소"));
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
        s.undo().unwrap();
        assert_eq!(text(&s), before);
        s.redo().unwrap();
        assert_eq!(text(&s), edited);
        assert_eq!(
            s.history().entries()[0].parts.len(),
            2,
            "redo keeps the parts"
        );
    }

    #[test]
    fn one_element_of_an_agent_edit_reverts_alone_as_a_new_step() {
        let mut s = session();
        two_elements(&mut s);
        let edited = text(&s);
        s.revert_part(0, 0).unwrap();
        let reverted = text(&s);
        assert!(reverted.contains("분기 보고"), "the title is back");
        assert!(
            reverted.contains("매출 감소"),
            "the note keeps the agent's text"
        );
        assert_eq!(s.history().depth(), (2, 0));
        assert_eq!(
            s.history().entries()[1].origin,
            Origin::Revert {
                agent: "Claude".into(),
                element: "one/title".into()
            }
        );
        s.undo().unwrap();
        assert_eq!(text(&s), edited, "the revert is undone like any step");
    }

    #[test]
    fn a_part_reverts_across_later_edits_elsewhere() {
        let mut s = session();
        two_elements(&mut s);
        // A later edit before both elements moves their text.
        let import = replace(&s, "import {", "import  {");
        s.edit(&[import]).unwrap();
        s.revert_part(1, 1).unwrap();
        let t = text(&s);
        assert!(
            t.contains("매출 증가") && t.contains("연간 보고서") && t.contains("import  {"),
            "{t}"
        );
    }

    #[test]
    fn a_part_a_later_edit_touched_is_refused() {
        let mut s = session();
        two_elements(&mut s);
        let note = replace(&s, "감소", "급감");
        s.edit(&[note]).unwrap();
        let held = text(&s);
        let err = s.revert_part(1, 1).unwrap_err();
        assert!(
            matches!(err, SessionError::Part(PartError::Overlap { .. })),
            "{err}"
        );
        assert_eq!(text(&s), held);
        // The other element is untouched by the later edit and still reverts.
        s.revert_part(1, 0).unwrap();
        assert!(text(&s).contains("분기 보고"));
    }

    #[test]
    fn a_part_ignores_a_later_patch_to_another_file() {
        let mut s = session();
        two_elements(&mut s);
        // A patch at the start of another file, with a range before the note's in this one.
        let patch = SourcePatch {
            file: "slides/two.tsx".into(),
            range: 0..0,
            text: "// x\n".repeat(4),
        };
        s.edit(&[patch]).unwrap();
        let two = s.files().read("slides/two.tsx").unwrap().to_vec();
        s.revert_part(1, 1).unwrap();
        let t = text(&s);
        assert!(
            t.contains("<P>매출 증가</P>") && t.contains("연간 보고서"),
            "{t}"
        );
        assert_eq!(&*s.files().read("slides/two.tsx").unwrap(), &two[..]);
    }

    #[test]
    fn a_part_ignores_a_later_write_to_another_file() {
        let mut s = session();
        two_elements(&mut s);
        s.set_file("img/b.png", Some(vec![0, 159, 146])).unwrap();
        s.revert_part(1, 1).unwrap();
        let t = text(&s);
        assert!(
            t.contains("<P>매출 증가</P>") && t.contains("연간 보고서"),
            "{t}"
        );
        assert_eq!(&*s.files().read("img/b.png").unwrap(), &[0, 159, 146][..]);
    }

    #[test]
    fn a_part_of_a_file_written_whole_since_is_refused() {
        let mut s = session();
        two_elements(&mut s);
        let held = text(&s);
        s.set_file(FILE, None).unwrap();
        s.set_file(FILE, Some(held.clone().into_bytes())).unwrap();
        let err = s.revert_part(2, 0).unwrap_err();
        assert!(
            matches!(err, SessionError::Part(PartError::Overlap { .. })),
            "{err}"
        );
        assert_eq!(text(&s), held);
    }

    #[test]
    fn only_agent_entries_have_parts_to_revert() {
        let mut s = session();
        let p = replace(&s, "분기", "연간");
        s.edit(&[p]).unwrap();
        assert!(matches!(
            s.revert_part(0, 0),
            Err(SessionError::Part(PartError::Missing))
        ));
        assert!(matches!(
            s.revert_part(5, 0),
            Err(SessionError::Part(PartError::Missing))
        ));
    }

    #[test]
    fn repeated_agent_edits_stay_within_the_bound() {
        let mut s = session();
        s.set_history_limit(4096);
        for k in 0..500 {
            let p = if k % 2 == 0 {
                replace(&s, "분기 보고", "연간 보고서")
            } else {
                replace(&s, "연간 보고서", "분기 보고")
            };
            s.agent_edit(
                "Claude",
                &[ElementPatches {
                    element: "one/title".into(),
                    patches: vec![p],
                }],
            )
            .unwrap();
            assert!(s.history().size() <= 4096, "{}", s.history().size());
        }
        let (undo, _) = s.history().depth();
        assert!(undo < 500, "the oldest steps were dropped: {undo}");
    }
}
