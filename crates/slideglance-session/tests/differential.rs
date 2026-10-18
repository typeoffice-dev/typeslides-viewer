//! The fast path (`slideglance_doc::Memo`) equals the full path: after every step of a generated
//! sequence of edits, the session's build is the build `slideglance_doc::build` makes from the
//! same files.

mod common;

use common::{Rng, Step, next_step, session};
use slideglance_doc::{Built, ENTRY};
use slideglance_session::Session;

/// Two builds are the same deck, layout and diagnostics. The test deck holds no SmartArt, so
/// no `NaN` makes a deck unequal to itself.
fn same(a: Option<&Built>, b: Option<&Built>) -> bool {
    a == b
}

/// Whether the session's state is what the full path builds from its files; the step and the
/// mismatch when it is not.
fn compare(session: &Session) -> Result<(), String> {
    match slideglance_doc::build(session.files(), ENTRY, None) {
        Ok(full) => {
            if let Some(problem) = session.problem() {
                return Err(format!(
                    "the full path builds, the fast path fails: {problem}"
                ));
            }
            if !same(session.built(), Some(&full)) {
                return Err("the fast path's build differs from the full path's".into());
            }
        }
        Err(full) => match session.problem() {
            Some(fast) if fast.to_string() == full.to_string() => {}
            Some(fast) => return Err(format!("failures differ: {fast} against {full}")),
            None => return Err(format!("the full path fails, the fast path builds: {full}")),
        },
    }
    Ok(())
}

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
    Step::Patch(slideglance_session::SourcePatch {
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

    use slideglance_session::{ElementPatches, SourcePatch};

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
