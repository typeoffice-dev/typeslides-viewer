//! The steps of text an input method composed.
//!
//! PowerPoint's undo takes the text of a Hangul composition back one input-method step at a
//! time: after 한글 and a space, undo gives 한글, 한그, 한ㄱ, 한, 하. The composing text is no
//! change of the sources while it composes, so the steps are recorded when it is committed:
//! the commit is one patch and one build, and the history takes one entry for each text the
//! composition showed, each holding the small patch that puts the text before it back.
//!
//! Where a composition meets typed text, PowerPoint 16.114 joins them: the text a key adds
//! after the syllable it commits (a space) opens a typed run that the letters typed next
//! extend (한, a space, 1, 2 and a space are two steps: 한 and the run), and the first jamo of a
//! composition that starts at the end of an open typed run is one step with it (가, a space
//! and 나: undo gives 가␠ㄴ, then 가).
//!
//! Cost: a step is one [`Entry`] with one patch of the syllable's bytes. The history's bound
//! counts the entry's own memory ([`Entry::size`]), so a long run of jamo is dropped from its
//! oldest end like any other run of steps.

use std::ops::Range;
use std::time::Duration;

use slideglance_font::is_hangul_codepoint;

use super::{Change, Entry, History, Origin, Run, TYPING_PAUSE};
use crate::patch::SourcePatch;

/// Where the text of one step of a composition stands in the words it was typed into, for
/// the app that shows the caret: the session reads none of it. PowerPoint leaves the text an
/// undo restored selected and the caret after the text a redo made again; the app reads the
/// mark of the step taken ([`History::taken`]) to do the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// The element whose words they are, by its drawing key.
    pub key: String,
    /// The table cell (row, grid column) whose words they are; none for a shape's body.
    pub cell: Option<(usize, usize)>,
    /// The paragraph, and the character in it the step's text starts at.
    pub paragraph: usize,
    pub offset: usize,
    /// The characters that stand there without the step, and with it.
    pub before: usize,
    pub after: usize,
    /// Whether the step ends with the syllable a key left behind when it started the next one
    /// (간 and ㅏ leave 가 and start 나): the first step of the composition that follows is
    /// the same key's and is recorded into this entry.
    pub open: bool,
}

/// The step an undo or a redo just took, when it is a step of a composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taken<'h> {
    pub mark: &'h Mark,
    /// Whether the step was taken back (an undo) or made again (a redo).
    pub undone: bool,
}

/// One text a composition showed: the patch that writes it in place of the words the
/// composition stands over, on the files as they are before the commit, and its length in
/// characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedText {
    pub patch: SourcePatch,
    pub chars: usize,
}

/// The words an input method composed and committed, as `Session::type_composed` takes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedWords<'a> {
    /// The element whose words they are, by its drawing key, and its table cell.
    pub key: &'a str,
    pub cell: Option<(usize, usize)>,
    /// The text the words are, as `Session::type_text` names it for a typed run, and when the
    /// composition was committed: a typed run the composition meets is one in the same text.
    pub node: &'a str,
    pub at: Duration,
    /// The paragraph, and the character in it the composition starts at.
    pub paragraph: usize,
    pub offset: usize,
    /// The characters the composition replaced (what was selected when it started).
    pub replaced: usize,
    /// The texts the composition showed, oldest first; the last is the committed one.
    pub texts: &'a [ComposedText],
    /// The first text was made by the key that ended the composition before this one: it is
    /// one step with that composition's last.
    pub joins: bool,
    /// The committed text is what a key left of the composition when it started the next one.
    pub splits: bool,
}

/// One step of a composition: the change that takes its text back to the one before it, on
/// the files as they stand with the step's text written, and where the text stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedStep {
    pub back: SourcePatch,
    pub mark: Mark,
    /// The step adds Hangul and replaces nothing: as a composition's first, it joins the
    /// typed run it starts at the end of.
    pub jamo: bool,
    /// The step adds text without Hangul after the text before it and replaces nothing (the
    /// space that committed a syllable): as a composition's last, it opens a typed run.
    pub typed: bool,
}

/// Whether `text` holds a Hangul syllable or jamo.
fn has_hangul(text: &str) -> bool {
    text.chars().any(|c| is_hangul_codepoint(u32::from(c)))
}

impl ComposedWords<'_> {
    /// The steps of the composition on the file whose text is `base` before the commit: one
    /// for each text that differs from the one before it, oldest first. A text whose patch
    /// names another file than the committed one's, or a range that is none of `base`, is no
    /// step. Empty when the committed text itself has no such patch.
    pub(crate) fn steps(&self, base: &str) -> Vec<ComposedStep> {
        let Some(last) = self.texts.last() else {
            return Vec::new();
        };
        let fits = |patch: &SourcePatch| {
            let Range { start, end } = patch.range;
            patch.file == last.patch.file
                && start <= end
                && base.is_char_boundary(start)
                && base.is_char_boundary(end)
        };
        if !fits(&last.patch) {
            return Vec::new();
        }
        let texts: Vec<&ComposedText> = self.texts.iter().filter(|t| fits(&t.patch)).collect();
        // The range of `base` that every text's patch lies in, and each text as that range
        // reads once its patch is applied.
        let from = texts.iter().map(|t| t.patch.range.start).min().unwrap_or(0);
        let to = texts.iter().map(|t| t.patch.range.end).max().unwrap_or(0);
        let written = |t: &ComposedText| {
            let Range { start, end } = t.patch.range;
            [&base[from..start], t.patch.text.as_str(), &base[end..to]].concat()
        };
        let mut before = (base[from..to].to_owned(), self.replaced);
        let mut steps = Vec::with_capacity(texts.len());
        for text in &texts {
            let now = written(text);
            if let Some(mut back) = SourcePatch::between(&last.patch.file, &now, &before.0) {
                let added = &now[back.range.clone()];
                let only_added = back.text.is_empty() && !added.is_empty();
                let jamo = only_added && has_hangul(added);
                let typed = only_added && !has_hangul(added) && !steps.is_empty();
                back.range = back.range.start + from..back.range.end + from;
                steps.push(ComposedStep {
                    back,
                    mark: Mark {
                        key: self.key.to_owned(),
                        cell: self.cell,
                        paragraph: self.paragraph,
                        offset: self.offset,
                        before: before.1,
                        after: text.chars,
                        open: false,
                    },
                    jamo,
                    typed,
                });
            }
            before = (now, text.chars);
        }
        if let Some(step) = steps.last_mut() {
            step.mark.open = self.splits;
        }
        steps
    }
}

impl History {
    /// Records the steps of a composition just committed into the text `node` at time `at`,
    /// oldest first, each as a step of its own. The first is recorded into the entry on top
    /// when that entry is the open end of the words before it: with `joins`, the end of the
    /// composition before it in the same words ([`Mark::open`]: the key that left 가 of 간 and
    /// started 나 is one step), or the typed run open at the place a first jamo is added. A
    /// last step that adds typed text (the committing space) opens a typed run there.
    pub fn record_composed(
        &mut self,
        steps: Vec<ComposedStep>,
        joins: bool,
        node: &str,
        at: Duration,
    ) {
        let run = self.run.take();
        self.taken = None;
        if steps.is_empty() {
            return;
        }
        self.redo.clear();
        let opens = steps
            .last()
            .filter(|step| step.typed)
            .map(|step| (step.back.file.clone(), step.back.range.end));
        let mut steps = steps;
        // The composition the same key committed, in the same words: whether its end is open,
        // where it ends, and the characters of its last syllable.
        let before = self.undo.last().filter(|_| joins).and_then(|top| {
            let first = &steps[0].mark;
            let mark = top.mark.as_ref()?;
            let same = mark.key == first.key
                && mark.cell == first.cell
                && mark.paragraph == first.paragraph
                && mark.offset <= first.offset;
            // An entry joined of two compositions holds more than its last syllable.
            let syllable = if top.changes.len() == 1 {
                mark.after
            } else {
                1
            };
            same.then_some((mark.open, mark.offset + mark.after, syllable))
        });
        let split = before.is_some_and(|(open, ..)| open);
        // 한 and ㄱ: an undo of ㄱ leaves 한, the syllable committed with it, selected.
        if let Some((false, end, syllable)) = before {
            let first = &mut steps[0].mark;
            if end == first.offset && first.before == 0 && syllable <= end {
                first.offset -= syllable;
                first.before = syllable;
                first.after += syllable;
            }
        }
        let mut steps = steps.into_iter();
        let first = steps.as_slice().first();
        let typing = !split
            && first.is_some_and(|first| {
                first.jamo
                    && run.as_ref().is_some_and(|run| {
                        run.node == node
                            && run.file == first.back.file
                            && !run.deletes
                            && first.back.range.start == run.caret
                            && at >= run.at
                            && at - run.at < TYPING_PAUSE
                    })
            });
        if (split || typing)
            && let (Some(first), Some(top)) = (steps.next(), self.undo.last_mut())
        {
            // Undo applies the newest change first.
            top.changes.insert(0, Change::Patch(first.back));
            if typing {
                top.mark = None;
            } else if let Some(mark) = &mut top.mark {
                mark.after = first.mark.offset + first.mark.after - mark.offset;
                mark.open = first.mark.open;
            }
        }
        self.undo.extend(steps.map(|step| Entry {
            origin: Origin::Edit,
            changes: vec![Change::Patch(step.back)],
            parts: Vec::new(),
            mark: Some(step.mark),
        }));
        if let Some((file, caret)) = opens {
            self.run = Some(Run {
                node: node.to_owned(),
                file,
                caret,
                at,
                deletes: false,
            });
        }
        self.trim();
    }

    /// The step the last undo or redo took, when it is a step of a composition and nothing
    /// was recorded since.
    pub fn taken(&self) -> Option<Taken<'_>> {
        let undone = self.taken?;
        let entry = if undone {
            self.redo.last()
        } else {
            self.undo.last()
        }?;
        let mark = entry.mark.as_ref()?;
        Some(Taken { mark, undone })
    }
}

#[cfg(test)]
mod tests {
    use slideglance_doc::{Files, Sources};

    use super::*;

    const FILE: &str = "a.tsx";

    fn sources(text: &str) -> Sources {
        Sources::from_files(Files::from([(FILE.to_string(), text.as_bytes().to_vec())]))
    }

    fn read(files: &Sources) -> String {
        String::from_utf8(files.read(FILE).unwrap().to_vec()).unwrap()
    }

    /// The texts `texts` written at byte `at` of the file, each in place of `replaced` bytes.
    fn composed(at: usize, replaced: usize, texts: &[&str]) -> Vec<ComposedText> {
        texts
            .iter()
            .map(|t| ComposedText {
                patch: SourcePatch {
                    file: FILE.into(),
                    range: at..at + replaced,
                    text: (*t).to_owned(),
                },
                chars: t.chars().count(),
            })
            .collect()
    }

    /// Commits `texts` at byte `at` (character `offset`) of `files` as `Session::type_composed`
    /// does: the last text's patch applied, the steps recorded.
    fn commit(
        files: &mut Sources,
        history: &mut History,
        (at, offset): (usize, usize),
        texts: &[&str],
        (joins, splits): (bool, bool),
    ) {
        let texts = composed(at, 0, texts);
        let words = ComposedWords {
            key: "note",
            cell: None,
            node: "n",
            at: Duration::ZERO,
            paragraph: 0,
            offset,
            replaced: 0,
            texts: &texts,
            joins,
            splits,
        };
        let steps = words.steps(&read(files));
        texts.last().unwrap().patch.apply(files).unwrap();
        history.record_composed(steps, joins, "n", Duration::ZERO);
    }

    fn undone(files: &mut Sources, history: &mut History) -> Vec<String> {
        let mut texts = Vec::new();
        while history.undo(files).unwrap().is_some() {
            texts.push(read(files));
        }
        texts
    }

    #[test]
    fn each_text_of_a_composition_is_a_step_and_redo_makes_each_again() {
        let mut files = sources("<P></P>");
        let mut history = History::default();
        commit(
            &mut files,
            &mut history,
            (3, 0),
            &["ㅎ", "하", "한"],
            (false, false),
        );
        commit(
            &mut files,
            &mut history,
            (6, 1),
            &["ㄱ", "그", "글", "글 "],
            (false, false),
        );
        assert_eq!(read(&files), "<P>한글 </P>");
        assert_eq!(history.depth(), (7, 0));
        assert_eq!(
            undone(&mut files, &mut history),
            [
                "<P>한글</P>",
                "<P>한그</P>",
                "<P>한ㄱ</P>",
                "<P>한</P>",
                "<P>하</P>",
                "<P>ㅎ</P>",
                "<P></P>"
            ]
        );
        let mut again = Vec::new();
        while history.redo(&mut files).unwrap().is_some() {
            again.push(read(&files));
        }
        assert_eq!(
            again,
            [
                "<P>ㅎ</P>",
                "<P>하</P>",
                "<P>한</P>",
                "<P>한ㄱ</P>",
                "<P>한그</P>",
                "<P>한글</P>",
                "<P>한글 </P>"
            ]
        );
    }

    #[test]
    fn the_step_taken_names_the_text_it_restored_and_the_text_it_made_again() {
        let mut files = sources("<P>가</P>");
        let mut history = History::default();
        commit(
            &mut files,
            &mut history,
            (6, 1),
            &["ㅎ", "하", "한"],
            (false, false),
        );
        assert_eq!(history.taken(), None);
        history.undo(&mut files).unwrap();
        let taken = history.taken().expect("a step of a composition");
        assert!(taken.undone);
        assert_eq!(
            (taken.mark.offset, taken.mark.before, taken.mark.after),
            (1, 1, 1)
        );
        history.undo(&mut files).unwrap();
        history.undo(&mut files).unwrap();
        let taken = history.taken().unwrap();
        assert_eq!(
            (taken.mark.before, taken.mark.after),
            (0, 1),
            "nothing stood there"
        );
        history.redo(&mut files).unwrap();
        let taken = history.taken().unwrap();
        assert!(!taken.undone);
        assert_eq!((taken.mark.offset, taken.mark.after), (1, 1));
        // A step that is none of a composition names nothing.
        history.record(Entry {
            origin: Origin::Edit,
            changes: vec![Change::Patch(SourcePatch {
                file: FILE.into(),
                range: 0..0,
                text: String::new(),
            })],
            parts: Vec::new(),
            mark: None,
        });
        assert_eq!(history.taken(), None);
        history.undo(&mut files).unwrap();
        assert_eq!(history.taken(), None);
    }

    /// 간 and ㅏ: the key leaves 가 and starts 나. PowerPoint takes 가나 back to 간 in one step.
    #[test]
    fn the_key_that_moves_a_final_consonant_to_the_next_syllable_is_one_step() {
        let mut files = sources("<P></P>");
        let mut history = History::default();
        commit(
            &mut files,
            &mut history,
            (3, 0),
            &["ㄱ", "가", "간", "가"],
            (false, true),
        );
        commit(
            &mut files,
            &mut history,
            (6, 1),
            &["나", "나 "],
            (true, false),
        );
        assert_eq!(read(&files), "<P>가나 </P>");
        assert_eq!(history.depth(), (5, 0));
        history.undo(&mut files).unwrap();
        assert_eq!(read(&files), "<P>가나</P>");
        history.undo(&mut files).unwrap();
        assert_eq!(read(&files), "<P>간</P>");
        let taken = history.taken().unwrap();
        assert_eq!(
            (taken.mark.offset, taken.mark.before),
            (0, 1),
            "간 is what it restored"
        );
        history.redo(&mut files).unwrap();
        assert_eq!(read(&files), "<P>가나</P>");
        let taken = history.taken().unwrap();
        assert_eq!(
            taken.mark.offset + taken.mark.after,
            2,
            "the caret after 나"
        );
        assert_eq!(
            undone(&mut files, &mut history),
            ["<P>간</P>", "<P>가</P>", "<P>ㄱ</P>", "<P></P>"]
        );
    }

    #[test]
    fn a_first_text_joins_only_the_open_end_of_the_same_words() {
        let mut files = sources("<P></P>");
        let mut history = History::default();
        // The composition before it ended whole: nothing to join.
        commit(
            &mut files,
            &mut history,
            (3, 0),
            &["ㄱ", "가"],
            (false, false),
        );
        commit(&mut files, &mut history, (6, 1), &["나"], (true, false));
        assert_eq!(history.depth(), (3, 0));
        // An open end is closed by any other step recorded after it.
        commit(
            &mut files,
            &mut history,
            (9, 2),
            &["단", "다"],
            (false, true),
        );
        history.record(Entry {
            origin: Origin::Edit,
            changes: vec![Change::Patch(SourcePatch {
                file: FILE.into(),
                range: 0..0,
                text: String::new(),
            })],
            parts: Vec::new(),
            mark: None,
        });
        commit(&mut files, &mut history, (12, 3), &["라"], (true, false));
        assert_eq!(history.depth(), (7, 0));
    }

    #[test]
    fn a_composition_over_selected_words_puts_them_back_with_its_first_step() {
        let mut files = sources("<P>증가</P>");
        let mut history = History::default();
        let texts = composed(3, 6, &["ㅎ", "하"]);
        let words = ComposedWords {
            key: "note",
            cell: None,
            node: "n",
            at: Duration::ZERO,
            paragraph: 0,
            offset: 0,
            replaced: 2,
            texts: &texts,
            joins: false,
            splits: false,
        };
        let steps = words.steps(&read(&files));
        texts[1].patch.apply(&mut files).unwrap();
        history.record_composed(steps, false, "n", Duration::ZERO);
        assert_eq!(read(&files), "<P>하</P>");
        history.undo(&mut files).unwrap();
        history.undo(&mut files).unwrap();
        assert_eq!(read(&files), "<P>증가</P>");
        assert_eq!(history.taken().unwrap().mark.before, 2);
    }

    #[test]
    fn a_text_that_names_another_file_or_no_range_of_the_file_is_no_step() {
        let mut texts = composed(3, 0, &["ㅎ", "하", "한"]);
        texts[0].patch.file = "b.tsx".into();
        texts[1].patch.range = 4..4;
        let words = ComposedWords {
            key: "note",
            cell: None,
            node: "n",
            at: Duration::ZERO,
            paragraph: 0,
            offset: 0,
            replaced: 0,
            texts: &texts,
            joins: false,
            splits: false,
        };
        let steps = words.steps("<P>가</P>");
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].back.range, 3..6);
        assert_eq!(steps[0].back.text, "");
    }

    /// A step costs its entry: a long composed run stays inside the history's limit, and what
    /// the history holds does not grow once the limit is reached.
    #[test]
    fn ten_thousand_composed_steps_stay_inside_the_limit() {
        let mut files = sources("<P></P>");
        let limit = 64 << 10;
        let mut history = History::new(limit);
        let mut sizes = Vec::new();
        for i in 0..2_500usize {
            // 한 at the end of the paragraph, composed in three steps, committed by a fourth.
            let at = 3 + i * "한 ".len();
            commit(
                &mut files,
                &mut history,
                (at, i * 2),
                &["ㅎ", "하", "한", "한 "],
                (false, false),
            );
            sizes.push(history.size());
        }
        let (steps, _) = history.depth();
        assert!(history.size() <= limit, "{}", history.size());
        // Every entry is one patch of at most a syllable and a space, or two when a space and
        // the next ㅎ are one step (the run the space opened).
        let one = size_of::<Entry>() + size_of::<Change>() + FILE.len() + "note".len();
        let two = one + size_of::<Change>() + FILE.len();
        assert!(
            (limit / (two + 4)..=limit / one).contains(&steps),
            "{steps} steps of {one} bytes"
        );
        let reached = sizes
            .iter()
            .position(|s| *s + 4 * (two + 4) > limit)
            .unwrap();
        let later = &sizes[reached..];
        assert!(later.len() > 1_000);
        let (low, high) = (later.iter().min().unwrap(), later.iter().max().unwrap());
        assert!(
            high - low <= 4 * (two + 4),
            "held {low}..{high} bytes after the limit"
        );
    }
}
