//! The fast path (`typeslides_doc::Memo`) equals the full path: after every step of a generated
//! sequence of edits, the session's build is the build `typeslides_doc::build` makes from the
//! same files.

use crate::common;

use common::{Rng, Step, compare, corrected_deck, landed, next_step, same, session};
use typecore_registry::complete_bakes;
use typecore_session::Session;
use typecore_session::SourcePatch;
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_session::SlidesSession;

const STEPS: usize = 50;

#[test]
fn the_fast_path_equals_the_full_path_on_every_edit() {
    let mut mismatches = Vec::new();
    for seed in [1, 7, 42, 99, 2026] {
        let mut s = session();
        assert!(
            s.problem().is_none(),
            "{:?}",
            s.problem().map(ToString::to_string)
        );
        compare(&s).unwrap();
        let mut failing = 0;
        let mut rng = Rng::new(seed);
        for i in 0..STEPS {
            let step = next_step(&s.files().to_files().unwrap(), &mut rng, true);
            step.run(&mut s);
            failing += usize::from(s.problem().is_some());
            if let Err(e) = compare(&s) {
                mismatches.push(format!("seed {seed} step {i} {step:?}: {e}"));
            }
        }
        assert!(
            failing < STEPS / 4,
            "seed {seed}: {failing} of {STEPS} steps do not build"
        );
        let work = s.work();
        assert!(
            work.builds < work.evaluations,
            "some steps evaluate to the tree already built: {work:?}"
        );
    }
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

#[test]
fn a_failing_edit_reports_what_the_full_path_reports_and_keeps_the_last_build() {
    let mut s = session();
    let before = s.built().cloned().unwrap();
    let one = String::from_utf8(s.files().read("slides/one.tsx").unwrap().to_vec()).unwrap();
    let at = one.find("<Title>").unwrap();
    Step::Patch(typecore_session::SourcePatch {
        file: "slides/one.tsx".into(),
        range: at..at + 1,
        text: String::new(),
    })
    .run(&mut s);
    assert!(s.problem().is_some(), "a syntax error does not build");
    compare(&s).unwrap();
    assert!(
        same(s.built(), Some(&before)),
        "the last build that succeeded is kept"
    );
    s.undo().unwrap();
    assert!(s.problem().is_none());
    assert!(same(s.built(), Some(&before)));
}

#[test]
fn typed_runs_agent_edits_and_part_reverts_equal_the_full_path() {
    use std::time::Duration;

    use typecore_session::{ElementPatches, SourcePatch};

    let file = "slides/one.tsx";
    let text = |s: &Session| String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let mut s = session();
    let mut caret = text(&s).find("매출 증가").unwrap() + "매출 증가".len();
    for (i, c) in "늘었다".chars().enumerate() {
        let patch = SourcePatch {
            file: file.into(),
            range: caret..caret,
            text: c.to_string(),
        };
        s.type_text(&patch, "one/note/p0", Duration::from_millis(100 * i as u64))
            .unwrap();
        caret += c.len_utf8();
        compare(&s).unwrap();
    }
    let start = text(&s).find("분기 보고").unwrap();
    let title = SourcePatch {
        file: file.into(),
        range: start..start + "분기 보고".len(),
        text: "연간".into(),
    };
    s.agent_edit(
        "Claude",
        &[ElementPatches {
            element: "one/title".into(),
            patches: vec![title],
        }],
    )
    .unwrap();
    compare(&s).unwrap();
    s.revert_part(0, 0).unwrap();
    compare(&s).unwrap();
    while s.undo().unwrap() {
        compare(&s).unwrap();
    }
}

/// With corrected pictures put off (a writing session's builds), the fast path equals the full
/// path once each computation has landed, and a copy of the deck completed before it lands
/// (`complete_bakes`, what a writer does) holds the full path's pictures, after each step of a
/// run of correction edits, undos and redos.
#[test]
fn put_off_corrected_pictures_equal_the_full_path_once_landed_and_completed() {
    let mut s = Session::from_files(corrected_deck("20%", None), ENTRY, None);
    let file = "slides/one.tsx";
    let mut at = 20;
    for step in 0..3 {
        match step % 3 {
            2 => {
                s.undo().unwrap();
            }
            _ => {
                let text = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
                let from = format!(r#"brightness: "{at}%""#);
                let start = text.find(&from).expect("the correction is written");
                at += 15;
                s.edit(&[SourcePatch {
                    file: file.into(),
                    range: start..start + from.len(),
                    text: format!(r#"brightness: "{at}%""#),
                }])
                .unwrap();
            }
        }
        let full = typeslides_doc::build(s.files(), ENTRY, None).unwrap();
        let full_model = DeckModel::of(&full);
        let mut deck = (*DeckModel::of(s.built().unwrap()).deck).clone();
        complete_bakes(
            &mut deck.assets,
            s.bakes().expect("a presentation corrects pictures"),
        )
        .unwrap();
        assert!(deck == *full_model.deck, "step {step}: the completed copy");
        while !s.bakes_idle() {
            assert!(landed(&mut s), "step {step}: a computation lands");
        }
        compare(&s).unwrap_or_else(|e| panic!("step {step}: {e}"));
        if step % 3 == 2 {
            at -= 15;
        }
    }
}
