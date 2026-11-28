//! Undo and redo walk one history back to the original source bytes and forward again.

mod common;

use common::{Rng, next_step, session};
use slideglance_doc::DeckModel;
use typecore_session::{Change, Entry};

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
    let first_model = DeckModel::of(&first);
    assert_eq!(first_model.deck, DeckModel::of(fresh.built().unwrap()).deck);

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
    // The undo entry holds the two replaced letters, not the file: its own memory, its one
    // change, the path and the letters.
    let entry = size_of::<Entry>() + size_of::<Change>();
    assert!(
        s.history().size() < entry + 40,
        "{} bytes held for a two-letter edit",
        s.history().size()
    );
}

mod typing {
    use std::time::Duration;

    use slideglance_session::Session;
    use typecore_session::{Origin, SourcePatch, TYPING_PAUSE};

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

    /// PowerPoint 16.114: ab, Return, cd is one undo step. The Return is written as two
    /// patches (the paragraph's closing and opening tags at the caret, and a mark later in the
    /// file standing for an import), and the letters after it continue the run from the caret
    /// the break left.
    #[test]
    fn a_paragraph_break_typed_inside_a_run_is_one_step_with_its_letters() {
        use typecore_session::Typing;
        let mut s = session();
        let before = text(&s);
        let builds = s.work().builds;
        let at = after(&s, "매출 증가");
        let caret = type_run(&mut s, "body", at, "ab", Duration::ZERO);
        let close_open = "</P>\n        <P>";
        let end = text(&s).len();
        let patches = [
            SourcePatch {
                file: FILE.into(),
                range: end..end,
                text: "\n".into(),
            },
            insert(caret, close_open),
        ];
        s.type_patches(
            &patches,
            &Typing {
                node: "body",
                file: FILE,
                from: caret,
                caret: caret + close_open.len(),
                deletes: false,
                at: Duration::from_millis(200),
            },
        )
        .unwrap();
        type_run(
            &mut s,
            "body",
            caret + close_open.len(),
            "cd",
            Duration::from_millis(300),
        );
        assert!(
            text(&s).contains("<P>매출 증가ab</P>\n        <P>cd</P>"),
            "{}",
            text(&s)
        );
        assert_eq!(s.history().depth(), (1, 0), "ab, Return, cd are one step");
        assert_eq!(s.work().builds - builds, 5, "every edit builds once");
        let typed = text(&s);
        assert!(s.undo().unwrap());
        assert_eq!(text(&s), before);
        assert!(s.redo().unwrap());
        assert_eq!(text(&s), typed);
        // A break that does not continue from the run's caret is a step of its own.
        s.type_patches(
            &[insert(at, close_open)],
            &Typing {
                node: "body",
                file: FILE,
                from: at,
                caret: at + close_open.len(),
                deletes: false,
                at: Duration::from_millis(400),
            },
        )
        .unwrap();
        assert_eq!(s.history().depth(), (2, 0));
    }

    /// PowerPoint 16.114: abc, Backspace, d is three steps (typed, deleted, typed), and the
    /// letters a run of Backspace deletes are one.
    #[test]
    fn typed_letters_and_deleted_ones_are_runs_of_their_own() {
        let mut s = session();
        let before = text(&s);
        let at = after(&s, "매출 증가");
        let caret = type_run(&mut s, "n", at, "abc", Duration::ZERO);
        let delete = |caret: usize| SourcePatch {
            file: FILE.into(),
            range: caret - 1..caret,
            text: String::new(),
        };
        s.type_text(&delete(caret), "n", Duration::from_millis(400))
            .unwrap();
        s.type_text(&delete(caret - 1), "n", Duration::from_millis(500))
            .unwrap();
        type_run(&mut s, "n", caret - 2, "de", Duration::from_millis(600));
        assert!(text(&s).contains("매출 증가ade"));
        assert_eq!(s.history().depth(), (3, 0));
        assert_eq!(
            s.history().entries()[1].changes.len(),
            1,
            "the two deleted letters are one change"
        );
        s.undo().unwrap();
        assert!(text(&s).contains("매출 증가a<"), "{}", text(&s));
        s.undo().unwrap();
        assert!(text(&s).contains("매출 증가abc"));
        s.undo().unwrap();
        assert_eq!(text(&s), before);
        while s.redo().unwrap() {}
        assert!(text(&s).contains("매출 증가ade"));
    }

    /// PowerPoint 16.114: a, b, c, d, Left twice, Delete twice, then ⌘Z gives abd, then abcd:
    /// each letter deleted after the caret (Delete) is a step of its own.
    #[test]
    fn each_letter_deleted_after_the_caret_is_a_step() {
        let mut s = session();
        let at = after(&s, "매출 ");
        let before = text(&s);
        for k in 0..2 {
            let delete = SourcePatch {
                file: FILE.into(),
                range: at..at + "증".len(),
                text: String::new(),
            };
            s.type_text(&delete, "n", Duration::from_millis(100 * k))
                .unwrap();
        }
        assert!(!text(&s).contains("증가"));
        assert_eq!(s.history().depth(), (2, 0));
        s.undo().unwrap();
        assert!(text(&s).contains("매출 가"), "{}", text(&s));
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
        type_run(
            &mut s,
            "n",
            caret,
            "d",
            late + TYPING_PAUSE - Duration::from_millis(1),
        );
        assert_eq!(
            s.history().depth(),
            (2, 0),
            "a pause under the limit keeps the run"
        );
        let late = late + TYPING_PAUSE - Duration::from_millis(1);
        type_run(&mut s, "n", caret + 1, "e", late + TYPING_PAUSE);
        assert_eq!(
            s.history().depth(),
            (3, 0),
            "a pause of the limit ends it (PowerPoint 16.114: 2.0 s ends the run)"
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
        for (k, at) in (1..1000u64).zip(caret..) {
            s.type_text(&insert(at, "x"), "n", Duration::from_millis(100 * k))
                .unwrap();
        }
        assert_eq!(s.history().depth(), (1, 0));
        assert_eq!(
            s.history().size(),
            first,
            "the run's step does not grow with its letters"
        );
        assert_eq!(s.history().entries()[0].changes.len(), 1);
    }

    /// A run of deletions holds the letters it deleted, in one change.
    #[test]
    fn a_long_run_of_deletions_holds_its_letters_in_one_change() {
        let mut s = session();
        let start = after(&s, "매출 증가");
        let mut caret = type_run(&mut s, "n", start, &"x".repeat(300), Duration::ZERO);
        s.break_typing();
        let typed = s.history().size();
        for k in 0..300u64 {
            let delete = SourcePatch {
                file: FILE.into(),
                range: caret - 1..caret,
                text: String::new(),
            };
            s.type_text(&delete, "n", Duration::from_millis(100 * k))
                .unwrap();
            caret -= 1;
        }
        assert_eq!(s.history().depth(), (2, 0));
        assert_eq!(s.history().entries()[1].changes.len(), 1);
        assert_eq!(
            s.history().size(),
            2 * typed + 300,
            "an entry like the typed run's, and the 300 letters"
        );
    }
}

/// Text an input method composed: one patch and one build a commit, one step of the history
/// for each text the composition showed (PowerPoint 16.114, Korean 2-set: after 한글 and a
/// space, undo gives 한글, 한그, 한ㄱ, 한, 하).
mod composed {
    use std::time::Duration;

    use slideglance_session::Session;
    use typecore_session::{ComposedText, ComposedWords, SourcePatch};

    use super::common::{compare, session};

    const FILE: &str = "slides/one.tsx";

    fn text(s: &Session) -> String {
        String::from_utf8(s.files().read(FILE).unwrap().to_vec()).unwrap()
    }

    /// The note's first paragraph as the source holds it.
    fn note(s: &Session) -> String {
        let text = text(s);
        let from = text.find("매출 증가").unwrap();
        let to = from + text[from..].find('<').unwrap();
        text[from..to].to_owned()
    }

    /// Commits the composition that showed `texts` (the last is the committed one) at the
    /// character `offset` of the note's first paragraph, in place of `replaced` characters.
    fn commit(
        s: &mut Session,
        offset: usize,
        replaced: usize,
        texts: &[&str],
        flags: (bool, bool),
    ) {
        commit_at(s, Duration::ZERO, (offset, replaced), texts, flags);
    }

    /// [`commit`] at time `at` of the typing clock.
    fn commit_at(
        s: &mut Session,
        at: Duration,
        (offset, replaced): (usize, usize),
        texts: &[&str],
        (joins, splits): (bool, bool),
    ) {
        let source = text(s);
        let paragraph = source.find("매출 증가").unwrap();
        let byte = |chars: usize| {
            paragraph
                + source[paragraph..]
                    .char_indices()
                    .nth(chars)
                    .map(|(at, _)| at)
                    .unwrap()
        };
        let texts: Vec<ComposedText> = texts
            .iter()
            .map(|t| ComposedText {
                patch: SourcePatch {
                    file: FILE.into(),
                    range: byte(offset)..byte(offset + replaced),
                    text: (*t).to_owned(),
                },
                chars: t.chars().count(),
            })
            .collect();
        s.type_composed(&ComposedWords {
            key: "one/note",
            cell: None,
            node: "n",
            at,
            paragraph: 0,
            offset,
            replaced,
            texts: &texts,
            joins,
            splits,
        })
        .unwrap();
    }

    #[test]
    fn a_commit_is_one_build_and_every_text_it_showed_is_a_step_of_one_build() {
        let mut s = session();
        let before = text(&s);
        let work = s.work();
        commit(&mut s, 5, 0, &["ㅎ", "하", "한"], (false, false));
        commit(&mut s, 6, 0, &["ㄱ", "그", "글", "글 "], (false, false));
        assert_eq!(note(&s), "매출 증가한글 ");
        let committed = s.work();
        assert_eq!(committed.evaluations - work.evaluations, 2, "one a commit");
        assert_eq!(committed.parts.parts_built - work.parts.parts_built, 2);
        assert_eq!(s.history().depth(), (7, 0));
        compare(&s).unwrap();
        let mut seen = Vec::new();
        for _ in 0..7 {
            let at = s.work();
            assert!(s.undo().unwrap());
            let now = s.work();
            assert_eq!(now.evaluations - at.evaluations, 1, "an undo is one patch");
            assert_eq!(
                now.parts.parts_built - at.parts.parts_built,
                1,
                "and one slide built"
            );
            compare(&s).unwrap();
            seen.push(note(&s));
        }
        assert_eq!(
            seen,
            [
                "매출 증가한글",
                "매출 증가한그",
                "매출 증가한ㄱ",
                "매출 증가한",
                "매출 증가하",
                "매출 증가ㅎ",
                "매출 증가"
            ]
        );
        assert_eq!(text(&s), before);
        let mut again = Vec::new();
        while s.redo().unwrap() {
            compare(&s).unwrap();
            again.push(note(&s));
        }
        seen.reverse();
        seen.remove(0);
        seen.push("매출 증가한글 ".into());
        assert_eq!(again, seen, "redo makes one step again each");
    }

    #[test]
    fn the_step_taken_tells_the_app_what_to_select() {
        let mut s = session();
        commit(&mut s, 5, 0, &["ㅎ", "하", "한"], (false, false));
        s.undo().unwrap();
        let taken = s.history().taken().unwrap();
        assert!(taken.undone);
        assert_eq!(taken.mark.key, "one/note");
        assert_eq!(
            (taken.mark.offset, taken.mark.before),
            (5, 1),
            "하 restored"
        );
        s.redo().unwrap();
        let taken = s.history().taken().unwrap();
        assert!(!taken.undone);
        assert_eq!(
            taken.mark.offset + taken.mark.after,
            6,
            "the caret after 한"
        );
        // A new step: nothing is taken.
        commit(&mut s, 6, 0, &["ㄱ"], (false, false));
        assert!(s.history().taken().is_none());
    }

    /// 간 and ㅏ: the key commits 가 and starts 나; undo takes 가나 back to 간.
    #[test]
    fn a_key_that_moves_the_final_consonant_on_is_one_step() {
        let mut s = session();
        commit(&mut s, 5, 0, &["ㄱ", "가", "간", "가"], (false, true));
        commit(&mut s, 6, 0, &["나"], (true, false));
        assert_eq!(note(&s), "매출 증가가나");
        assert_eq!(s.history().depth(), (4, 0));
        s.undo().unwrap();
        assert_eq!(note(&s), "매출 증가간");
        compare(&s).unwrap();
        s.redo().unwrap();
        assert_eq!(note(&s), "매출 증가가나");
        compare(&s).unwrap();
    }

    /// The composition of a script that is one step: its committed text alone.
    #[test]
    fn a_composition_of_one_text_is_one_step_and_ends_the_typed_run() {
        let mut s = session();
        let source = text(&s);
        let at = source.find("매출 증가").unwrap() + "매출 증가".len();
        let typed = SourcePatch {
            file: FILE.into(),
            range: at..at,
            text: "a".into(),
        };
        s.type_text(&typed, "n", Duration::ZERO).unwrap();
        commit(&mut s, 6, 0, &["你"], (false, false));
        commit(&mut s, 7, 0, &["好"], (false, false));
        assert_eq!(note(&s), "매출 증가a你好");
        assert_eq!(s.history().depth(), (3, 0), "the run, 你 and 好");
        assert!(s.history().typing().is_none());
        s.undo().unwrap();
        assert_eq!(note(&s), "매출 증가a你");
    }

    /// The byte after the note's first paragraph's character `chars`.
    fn byte_at(s: &Session, chars: usize) -> usize {
        let source = text(s);
        let paragraph = source.find("매출 증가").unwrap();
        paragraph
            + source[paragraph..]
                .char_indices()
                .nth(chars)
                .map(|(at, _)| at)
                .unwrap()
    }

    fn typed(s: &mut Session, chars: usize, letter: &str, at: Duration) {
        let byte = byte_at(s, chars);
        let patch = SourcePatch {
            file: FILE.into(),
            range: byte..byte,
            text: letter.into(),
        };
        s.type_text(&patch, "n", at).unwrap();
    }

    /// PowerPoint 16.114: 한, a space, 1, 2 and a space, then ⌘Z gives 한. The space that
    /// committed 한 opens a typed run the letters after it extend.
    #[test]
    fn letters_typed_after_the_committing_space_are_one_step_with_it() {
        let mut s = session();
        let ms = Duration::from_millis;
        commit_at(
            &mut s,
            ms(0),
            (5, 0),
            &["ㅎ", "하", "한", "한 "],
            (false, false),
        );
        for (k, letter) in ["1", "2", " "].into_iter().enumerate() {
            typed(&mut s, 7 + k, letter, ms(250 * (k as u64 + 1)));
        }
        assert_eq!(note(&s), "매출 증가한 12 ");
        assert_eq!(s.history().depth(), (4, 0), "ㅎ, 하, 한 and the run");
        assert!(s.undo().unwrap());
        assert_eq!(note(&s), "매출 증가한");
        assert!(s.history().taken().is_none(), "a typed run selects nothing");
        compare(&s).unwrap();
        assert!(s.undo().unwrap());
        assert_eq!(note(&s), "매출 증가하");
        while s.redo().unwrap() {}
        assert_eq!(note(&s), "매출 증가한 12 ");
        compare(&s).unwrap();
    }

    /// PowerPoint 16.114: 가, a space, 나 and a space, then ⌘Z five times gives 가␠나, 가␠ㄴ,
    /// 가, ㄱ and nothing: the first jamo of 나 is one step with the space before it.
    #[test]
    fn the_first_jamo_after_a_typed_run_is_one_step_with_it() {
        let mut s = session();
        let ms = Duration::from_millis;
        commit_at(&mut s, ms(0), (5, 0), &["ㄱ", "가", "가 "], (false, false));
        commit_at(
            &mut s,
            ms(250),
            (7, 0),
            &["ㄴ", "나", "나 "],
            (false, false),
        );
        assert_eq!(note(&s), "매출 증가가 나 ");
        let mut seen = Vec::new();
        while s.undo().unwrap() {
            compare(&s).unwrap();
            seen.push(note(&s));
        }
        assert_eq!(
            seen,
            [
                "매출 증가가 나",
                "매출 증가가 ㄴ",
                "매출 증가가",
                "매출 증가ㄱ",
                "매출 증가"
            ]
        );
        let mut again = Vec::new();
        while s.redo().unwrap() {
            again.push(note(&s));
        }
        assert_eq!(
            again,
            [
                "매출 증가ㄱ",
                "매출 증가가",
                "매출 증가가 ㄴ",
                "매출 증가가 나",
                "매출 증가가 나 "
            ]
        );
    }

    /// PowerPoint 16.114: 한글 and a space, then ⌘Z four times selects 글, 글, 글 and 한 (the
    /// key ㄱ committed 한 and started 글, so its step's undo leaves 한 selected).
    #[test]
    fn the_first_step_of_a_composition_started_by_a_commit_selects_that_syllable() {
        let mut s = session();
        commit(&mut s, 5, 0, &["ㅎ", "하", "한"], (false, false));
        commit(&mut s, 6, 0, &["ㄱ", "그", "글", "글 "], (true, false));
        let mut selected = Vec::new();
        for _ in 0..4 {
            s.undo().unwrap();
            let mark = s.history().taken().unwrap().mark;
            selected.push((note(&s), mark.offset, mark.before));
        }
        assert_eq!(
            selected,
            [
                (String::from("매출 증가한글"), 6, 1),
                (String::from("매출 증가한그"), 6, 1),
                (String::from("매출 증가한ㄱ"), 6, 1),
                (String::from("매출 증가한"), 5, 1),
            ]
        );
        s.redo().unwrap();
        let mark = s.history().taken().unwrap().mark;
        assert_eq!(mark.offset + mark.after, 7, "the caret after ㄱ");
    }

    /// The space alone undone leaves the syllable it committed selected (PowerPoint 16.114:
    /// 한글 and a space, ⌘Z: 한글 with 글 selected), and a first jamo after a pause of the
    /// limit is a step of its own.
    #[test]
    fn the_space_is_a_step_that_selects_its_syllable_and_a_pause_ends_its_run() {
        let mut s = session();
        commit(&mut s, 5, 0, &["ㅎ", "하", "한"], (false, false));
        commit(&mut s, 6, 0, &["ㄱ", "그", "글", "글 "], (false, false));
        s.undo().unwrap();
        assert_eq!(note(&s), "매출 증가한글");
        let taken = s.history().taken().unwrap();
        assert_eq!(
            (taken.mark.offset, taken.mark.before),
            (6, 1),
            "글 selected"
        );
        s.redo().unwrap();
        let late = Duration::from_secs(2);
        commit_at(&mut s, late, (8, 0), &["ㄷ"], (false, false));
        assert_eq!(
            s.history().depth(),
            (8, 0),
            "ㄷ after a pause of 2 s is a step of its own"
        );
    }
}

mod agent {
    use slideglance_session::Session;
    use typecore_session::SessionError;
    use typecore_session::{ElementPatches, Origin, PartError, SourcePatch};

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
