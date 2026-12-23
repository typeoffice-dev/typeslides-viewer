//! A session whose builds are put off applies, writes and records each change at once and
//! builds it only when its owner makes the build put off, in steps: the build it then makes is
//! the build the full path makes of the same files, whatever changes waited for it. A change
//! that judges its own build (an agent's) builds at once all the same.

use crate::common;

use common::{Rng, compare, next_step, session};
use typecore_registry::steps::block_on;
use typecore_session::{Change, SourcePatch};

#[test]
fn the_build_put_off_is_the_full_build_of_the_changes_that_waited() {
    for seed in [3, 11, 2026] {
        let mut s = session();
        let mut rng = Rng::new(seed);
        for round in 0..10 {
            s.put_off_builds(true);
            let before = s.build_number();
            // One to three changes wait for one build.
            for _ in 0..=(round % 3) {
                next_step(&s.files().to_files().unwrap(), &mut rng, true).run(&mut s);
            }
            assert_eq!(
                s.build_number(),
                before,
                "seed {seed}: nothing built while put off"
            );
            s.put_off_builds(false);
            let waited = s.build_waits();
            block_on(s.build_put_off());
            assert!(!s.build_waits());
            if waited {
                assert!(
                    s.build_number() > before,
                    "seed {seed}: the build put off ran"
                );
            }
            compare(&s).unwrap_or_else(|e| panic!("seed {seed} round {round}: {e}"));
        }
    }
}

#[test]
fn an_agents_change_builds_at_once_while_the_builds_are_put_off() {
    let mut s = session();
    s.put_off_builds(true);
    let before = s.build_number();
    let text = String::from_utf8(s.files().read("slides/one.tsx").unwrap().to_vec()).unwrap();
    let at = text.find("매출 증가").expect("the note's words");
    let change = Change::Patch(SourcePatch {
        file: "slides/one.tsx".into(),
        range: at..at + "매출 증가".len(),
        text: "매출 감소".into(),
    });
    let refused = s
        .agent_changes("Claude", vec![change], Vec::new(), |built| {
            // The change is judged on its own build.
            (built.build_number() == before).then_some(())
        })
        .unwrap();
    assert!(refused.is_none(), "the judge saw the change's build");
    assert!(!s.build_waits());
    compare(&s).unwrap();
}
