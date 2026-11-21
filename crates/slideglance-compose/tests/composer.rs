//! The composer alone, as both the canvas and the text field read it: a commit hands the steps
//! of the texts the composition showed, a commit the composer already made is dropped once, an
//! empty commit drops what is composing, and every trigger of the ending table keeps the text.

use slideglance_compose::{Composer, Composition, Ended, Steps, Trigger};

fn showing(composer: &mut Composer, composition: &mut Option<Composition>, texts: &[&str]) {
    for text in texts {
        composer.preedit(composition, text, None);
    }
}

#[test]
fn a_hangul_commit_hands_the_texts_it_showed_as_steps() {
    let (mut c, mut composition) = (Composer::default(), None);
    showing(&mut c, &mut composition, &["ㅎ", "하", "한"]);
    c.preedit(&mut composition, "", None);
    let steps = c.commit(&mut composition, "한").expect("a commit");
    assert_eq!(
        steps,
        Steps {
            texts: vec!["ㅎ".into(), "하".into()],
            joins: false,
            splits: false,
            typed: false,
        }
    );
    assert!(composition.is_none());
}

#[test]
fn a_commit_the_composer_made_is_dropped_once() {
    let (mut c, mut composition) = (Composer::default(), None);
    showing(&mut c, &mut composition, &["한"]);
    assert!(matches!(
        c.end(&mut composition, Trigger::Escape),
        Some(Ended::Committed { ref text, .. }) if text == "한"
    ));
    assert!(c.take_interrupt(), "the platform is told once");
    assert!(!c.take_interrupt());
    assert_eq!(c.commit(&mut composition, "한"), None, "the duplicate");
    assert!(c.commit(&mut composition, "한").is_some(), "only once");
}

#[test]
fn an_empty_commit_drops_the_composition() {
    let (mut c, mut composition) = (Composer::default(), None);
    showing(&mut c, &mut composition, &["ㅎ"]);
    assert_eq!(c.commit(&mut composition, ""), None);
    assert!(composition.is_none());
    assert_eq!(c.end(&mut composition, Trigger::FocusLost), None);
}

#[test]
fn every_trigger_keeps_the_composing_text() {
    for trigger in Trigger::ALL {
        let (mut c, mut composition) = (Composer::default(), None);
        showing(&mut c, &mut composition, &["に", "にほ"]);
        assert!(
            matches!(
                c.end(&mut composition, trigger),
                Some(Ended::Committed { ref text, .. }) if text == "にほ"
            ),
            "{trigger:?}"
        );
    }
}

/// macOS commits with an empty `Preedit` and the `Commit` in one frame: the empty one before the
/// input method's duplicate does not let it through.
#[test]
fn the_empty_preedit_before_a_duplicate_commit_keeps_it_dropped() {
    let (mut c, mut composition) = (Composer::default(), None);
    showing(&mut c, &mut composition, &["한"]);
    c.end(&mut composition, Trigger::Click);
    c.preedit(&mut composition, "", None);
    assert_eq!(c.commit(&mut composition, "한"), None);
    // A new composition lets the same text through again.
    showing(&mut c, &mut composition, &["ㅎ", "한"]);
    c.preedit(&mut composition, "", None);
    assert!(c.commit(&mut composition, "한").is_some());
}

/// 2-Set Korean shows a space it is handed with nothing composing and commits it unchanged
/// (recorded: slideglance-ui tests/ime/macos/hang-2set-undo-run.jsonl): the commit is typed
/// text. A composition that showed more, or a text that is not ASCII, is no such commit: a
/// jamo shown alone and committed as it stood (ㅎ, then a digit) keeps the steps of a Hangul
/// composition, and a kana or a full-width space the same shape stays one composition.
#[test]
fn a_text_the_input_method_passed_through_unchanged_is_typed() {
    let (mut c, mut composition) = (Composer::default(), None);
    showing(&mut c, &mut composition, &[" "]);
    c.preedit(&mut composition, "", None);
    assert!(c.commit(&mut composition, " ").expect("a commit").typed);

    showing(&mut c, &mut composition, &["한", "한 "]);
    c.preedit(&mut composition, "", None);
    assert!(!c.commit(&mut composition, "한 ").expect("a commit").typed);

    showing(&mut c, &mut composition, &["ㅎ"]);
    c.preedit(&mut composition, "", None);
    assert!(!c.commit(&mut composition, "ㅎ").expect("a commit").typed);

    showing(&mut c, &mut composition, &["\u{3000}"]);
    c.preedit(&mut composition, "", None);
    assert!(
        !c.commit(&mut composition, "\u{3000}")
            .expect("a commit")
            .typed
    );

    showing(&mut c, &mut composition, &["あ"]);
    c.preedit(&mut composition, "", None);
    assert!(!c.commit(&mut composition, "あ").expect("a commit").typed);

    showing(&mut c, &mut composition, &["´"]);
    c.preedit(&mut composition, "", None);
    assert!(!c.commit(&mut composition, "é").expect("a commit").typed);
}

/// macOS hands the key that ended a dead key's composition on with the committed accent in
/// front of the key's own text (recorded: slideglance-ui tests/ime/macos/abc-dead-key-x.jsonl,
/// ⌥E and X give the commit ´ and then the text ´x): the first typed text after the commit is
/// written without it. A text that does not start with the commit, or is only the commit, is
/// written whole, and the commit is looked for once.
#[test]
fn the_commit_a_typed_text_repeats_is_written_once() {
    let (mut c, mut composition) = (Composer::default(), None);
    showing(&mut c, &mut composition, &["´"]);
    c.preedit(&mut composition, "", None);
    c.commit(&mut composition, "´").expect("a commit");
    assert_eq!(c.typed_text("´x"), "x");
    assert_eq!(c.typed_text("´x"), "´x", "once");

    showing(&mut c, &mut composition, &["´"]);
    c.preedit(&mut composition, "", None);
    c.commit(&mut composition, "´").expect("a commit");
    assert_eq!(c.typed_text("´"), "´", "only the commit");

    showing(&mut c, &mut composition, &["한"]);
    c.preedit(&mut composition, "", None);
    c.commit(&mut composition, "한").expect("a commit");
    assert_eq!(c.typed_text("1"), "1");

    showing(&mut c, &mut composition, &["´"]);
    c.preedit(&mut composition, "", None);
    c.commit(&mut composition, "´").expect("a commit");
    showing(&mut c, &mut composition, &["ㅎ"]);
    assert_eq!(c.typed_text("´x"), "´x", "a composition in between");
}
