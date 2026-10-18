//! Undo and redo: the history of source changes.
//!
//! Edits from the screen, from agents and changes made to the files from outside go into the
//! same history. Every entry holds the changes that undo it, so undoing an entry applies them
//! and pushes their own inverses as the entry redo applies.
//!
//! One operation is one step (interactions.md 「원칙」, 「한 번의 조작은 실행 취소 한 단계다」): a
//! typed run, the letters typed one after another into the same text, extends its open entry
//! instead of recording one per letter, and an agent edit that changes several elements is one
//! entry whose parts can each be reverted on their own (agents-ui.md 「요소별 되돌리기」).
//!
//! Bound: the history holds at most [`History::limit`] bytes of change text. When an entry
//! would pass it, the oldest undo entries are dropped first; the redo entries are dropped by
//! every new entry, as they no longer follow from the sources.

use std::collections::BTreeSet;
use std::fmt;
use std::ops::Range;
use std::time::Duration;

use slideglance_doc::Sources;

use crate::patch::{PatchError, SourcePatch};

/// The bytes of change text a history holds by default.
pub const HISTORY_LIMIT: usize = 32 << 20;

/// One change to the deck's files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A range of a text source replaced.
    Patch(SourcePatch),
    /// A file set to these bytes, or removed (`None`): a file that is not text, or one that
    /// was added or removed.
    Write {
        file: String,
        bytes: Option<Vec<u8>>,
    },
}

impl Change {
    /// The change between a file's bytes before and after: the smallest patch when both are
    /// text, the new bytes otherwise. `None` when nothing changed.
    pub fn between(file: &str, old: Option<&[u8]>, new: Option<&[u8]>) -> Option<Change> {
        if old == new {
            return None;
        }
        if let (Some(old), Some(new)) = (old, new)
            && let (Ok(old), Ok(new)) = (std::str::from_utf8(old), std::str::from_utf8(new))
        {
            return SourcePatch::between(file, old, new).map(Change::Patch);
        }
        Some(Change::Write {
            file: file.to_string(),
            bytes: new.map(<[u8]>::to_vec),
        })
    }

    /// The file the change is to.
    pub fn file(&self) -> &str {
        match self {
            Change::Patch(p) => &p.file,
            Change::Write { file, .. } => file,
        }
    }

    /// Applies the change and returns the change that undoes it.
    pub fn apply(&self, files: &mut Sources) -> Result<Change, PatchError> {
        match self {
            Change::Patch(p) => p.apply(files).map(Change::Patch),
            Change::Write { file, bytes } => {
                let before = match bytes {
                    Some(b) => files.insert(file, b.clone()),
                    None => files.remove(file),
                }
                .map_err(PatchError::Unreadable)?;
                Ok(Change::Write {
                    file: file.clone(),
                    bytes: before,
                })
            }
        }
    }

    /// The bytes the change holds, which the history's bound counts.
    fn size(&self) -> usize {
        match self {
            Change::Patch(p) => p.text.len() + p.file.len(),
            Change::Write { file, bytes } => file.len() + bytes.as_ref().map_or(0, Vec::len),
        }
    }
}

/// The longest pause between two typed letters that keeps them in one typed run.
pub const TYPING_PAUSE: Duration = Duration::from_secs(2);

/// Where an entry of the history came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// An edit made through the session.
    Edit,
    /// A change made to the files from outside, which the file watch reported.
    External,
    /// An edit an agent made, by the agent's name.
    Agent { name: String },
    /// The part of an agent's edit that changed one element, reverted on its own.
    Revert { agent: String, element: String },
}

/// The changes of an entry that belong to one element an agent edit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The element, by its identifier from provenance.
    pub element: String,
    /// Indices into the entry's changes.
    pub changes: Vec<usize>,
}

/// A step of the history: the changes that undo it, in the order they apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub origin: Origin,
    pub changes: Vec<Change>,
    /// The elements an agent edit changed, each with its changes; empty for other entries.
    pub parts: Vec<Part>,
}

/// The patches of an agent edit that change one element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementPatches {
    /// The element, by its identifier from provenance.
    pub element: String,
    pub patches: Vec<SourcePatch>,
}

/// Why the part of an entry could not be reverted on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartError {
    /// No undo entry at this depth, or no part at this index.
    Missing,
    /// A change of another part, or a later step, touched the same text or wrote the file, so
    /// the part's text cannot be told apart from it.
    Overlap { file: String },
}

impl fmt::Display for PartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PartError::Missing => write!(f, "the history has no such part"),
            PartError::Overlap { file } => {
                write!(f, "another change in {file} touches the part's text")
            }
        }
    }
}

impl std::error::Error for PartError {}

impl Entry {
    /// The files the entry changes.
    pub fn files(&self) -> BTreeSet<String> {
        self.changes.iter().map(|c| c.file().to_string()).collect()
    }

    fn size(&self) -> usize {
        self.changes.iter().map(Change::size).sum()
    }

    /// Applies the entry's changes and returns the entry that reverses it. When a change
    /// fails, the ones applied before it are reversed and the files are as they were.
    pub fn apply(&self, files: &mut Sources) -> Result<Entry, PatchError> {
        let mut inverse = Vec::with_capacity(self.changes.len());
        for change in &self.changes {
            match change.apply(files) {
                Ok(back) => inverse.push(back),
                Err(e) => {
                    // Put back what was applied so the files stay as they were.
                    for back in inverse.iter().rev() {
                        back.apply(files)?;
                    }
                    return Err(e);
                }
            }
        }
        inverse.reverse();
        // The inverse holds the same changes in reverse order.
        let last = self.changes.len().saturating_sub(1);
        let parts = self
            .parts
            .iter()
            .map(|p| Part {
                element: p.element.clone(),
                changes: p.changes.iter().map(|i| last - i).collect(),
            })
            .collect();
        Ok(Entry {
            origin: self.origin.clone(),
            changes: inverse,
            parts,
        })
    }

    /// The changes with their indices, in the order the edits they undo were made.
    fn edits(&self) -> impl DoubleEndedIterator<Item = (usize, &Change)> {
        self.changes.iter().enumerate().rev()
    }
}

/// The typed run an entry on top of the undo stack is open for.
#[derive(Debug, Clone)]
struct Run {
    /// The text the letters go into, by its identifier from provenance.
    node: String,
    file: String,
    /// Where the next letter goes: the end of the text the last letter inserted.
    caret: usize,
    /// When the last letter was typed.
    at: Duration,
}

/// The undo and redo stacks.
#[derive(Debug, Clone)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    /// The typed run the top undo entry is open for.
    run: Option<Run>,
    /// The bytes of change text the stacks may hold together.
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        History::new(HISTORY_LIMIT)
    }
}

impl History {
    pub fn new(limit: usize) -> Self {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
            run: None,
            limit,
        }
    }

    /// Records the changes that undo a step just taken.
    /// The entry is a step of its own: it ends the open typed run.
    pub fn record(&mut self, entry: Entry) {
        self.run = None;
        if entry.changes.is_empty() {
            return;
        }
        self.redo.clear();
        self.undo.push(entry);
        self.trim();
    }

    /// Records the change that undoes one typed letter (or a deleted one): `typed` is the
    /// patch just applied, into the text `node` at time `at`. It extends the open typed run
    /// when it goes into the same text, at the caret the run left, within [`TYPING_PAUSE`]
    /// of the last letter; otherwise it opens a new run as an entry of its own.
    pub fn record_typed(
        &mut self,
        back: SourcePatch,
        typed: &SourcePatch,
        node: &str,
        at: Duration,
    ) {
        let caret = typed.range.start + typed.text.len();
        let extends = self.run.as_ref().is_some_and(|run| {
            run.node == node
                && run.file == typed.file
                && (typed.range.start == run.caret || typed.range.end == run.caret)
                && at.saturating_sub(run.at) <= TYPING_PAUSE
                && at >= run.at
        }) && self.redo.is_empty()
            && !self.undo.is_empty();
        if extends {
            let top = self.undo.last_mut().expect("an open run has its entry");
            // Undo applies the newest letter's inverse first.
            match top.changes.first_mut() {
                Some(Change::Patch(first))
                    if first.file == back.file
                        && back.range.start == first.range.end
                        && back.text.is_empty() =>
                {
                    first.range.end = back.range.end;
                }
                // A letter deleted again that the run itself typed.
                Some(Change::Patch(first))
                    if first.file == back.file
                        && back.range.is_empty()
                        && back.range.start >= first.range.start
                        && back.range.start + back.text.len() == first.range.end =>
                {
                    first.range.end = back.range.start;
                }
                _ => top.changes.insert(0, Change::Patch(back)),
            }
            self.trim();
        } else {
            self.record(Entry {
                origin: Origin::Edit,
                changes: vec![Change::Patch(back)],
                parts: Vec::new(),
            });
        }
        if self.undo.is_empty() {
            return;
        }
        self.run = Some(Run {
            node: node.to_string(),
            file: typed.file.clone(),
            caret,
            at,
        });
    }

    /// Ends the open typed run, so the next letter starts a step of its own: the caret moved,
    /// or the text lost focus.
    pub fn break_run(&mut self) {
        self.run = None;
    }

    /// Whether a typed run is open: the text it goes into, while letters still extend it.
    pub fn typing(&self) -> Option<&str> {
        self.run.as_ref().map(|r| r.node.as_str())
    }

    /// The changes that revert one part of the undo entry `depth` steps back (0 is the
    /// latest), as patches on the files held now, in the order they apply: each part's text
    /// put back as it was before the entry, the other parts and every later step kept.
    pub fn revert_part(&self, depth: usize, part: usize) -> Result<Vec<Change>, PartError> {
        let index = self
            .undo
            .len()
            .checked_sub(depth + 1)
            .ok_or(PartError::Missing)?;
        let entry = &self.undo[index];
        let chosen = entry.parts.get(part).ok_or(PartError::Missing)?;
        // The edits made after each chosen one: the entry's own, then the later steps'.
        let later = |from: usize| {
            entry
                .edits()
                .filter(move |(i, _)| *i < from)
                .map(|(_, c)| c)
                .chain(
                    self.undo[index + 1..]
                        .iter()
                        .flat_map(|e| e.edits().map(|(_, c)| c)),
                )
        };
        let mut reverts = Vec::new();
        for &i in &chosen.changes {
            let back = entry.changes.get(i).ok_or(PartError::Missing)?;
            let Change::Patch(back) = back else {
                // A written file is reverted whole, so nothing after it may touch the file.
                if later(i).any(|c| c.file() == back.file()) {
                    return Err(PartError::Overlap {
                        file: back.file().to_string(),
                    });
                }
                reverts.push(back.clone());
                continue;
            };
            // `back.range` is the edit's text in the files right after it; follow it through
            // every edit made since.
            let mut range = back.range.clone();
            for edit in later(i) {
                range = follow(&back.file, range, edit).ok_or_else(|| PartError::Overlap {
                    file: back.file.clone(),
                })?;
            }
            reverts.push(Change::Patch(SourcePatch {
                file: back.file.clone(),
                range,
                text: back.text.clone(),
            }));
        }
        // From the end of each file backwards, so an applied patch moves no range after it.
        reverts.sort_by(|a, b| match (a, b) {
            (Change::Patch(a), Change::Patch(b)) => {
                a.file.cmp(&b.file).then(b.range.start.cmp(&a.range.start))
            }
            _ => a.file().cmp(b.file()),
        });
        Ok(reverts)
    }

    /// Undoes the latest step on `files` and returns the files it changed, or `None` when
    /// there is no step to undo.
    pub fn undo(&mut self, files: &mut Sources) -> Result<Option<BTreeSet<String>>, PatchError> {
        self.run = None;
        let Some(entry) = self.undo.pop() else {
            return Ok(None);
        };
        match entry.apply(files) {
            Ok(back) => {
                let touched = entry.files();
                self.redo.push(back);
                Ok(Some(touched))
            }
            Err(e) => {
                self.undo.push(entry);
                Err(e)
            }
        }
    }

    /// Redoes the latest undone step on `files` and returns the files it changed, or `None`
    /// when there is no step to redo.
    pub fn redo(&mut self, files: &mut Sources) -> Result<Option<BTreeSet<String>>, PatchError> {
        self.run = None;
        let Some(entry) = self.redo.pop() else {
            return Ok(None);
        };
        match entry.apply(files) {
            Ok(back) => {
                let touched = entry.files();
                self.undo.push(back);
                self.trim();
                Ok(Some(touched))
            }
            Err(e) => {
                self.redo.push(entry);
                Err(e)
            }
        }
    }

    /// Drops every step: what came before a change that cannot be undone no longer follows
    /// from the sources.
    pub fn clear(&mut self) {
        self.run = None;
        self.undo.clear();
        self.redo.clear();
    }

    /// Sets the bytes of change text the stacks may hold, dropping the oldest undo steps
    /// past it.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        self.trim();
    }

    /// The bytes of change text the stacks may hold.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The undo entries, the latest last.
    pub fn entries(&self) -> &[Entry] {
        &self.undo
    }

    /// The steps undo and redo can take.
    pub fn depth(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// The bytes of change text held.
    pub fn size(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(Entry::size).sum()
    }

    fn trim(&mut self) {
        let mut size = self.size();
        let mut drop = 0;
        while size > self.limit && drop < self.undo.len() {
            size -= self.undo[drop].size();
            drop += 1;
        }
        self.undo.drain(..drop);
        if self.undo.is_empty() {
            self.run = None;
        }
    }
}

/// Where `range`, text of `file` before `edit`, lies after it; `None` when the edit touches
/// it or writes the file whole. An edit to another file leaves it where it is. `edit` is the change that undoes an edit, so its range is the edit's new text
/// and its text the replaced one.
fn follow(file: &str, range: Range<usize>, edit: &Change) -> Option<Range<usize>> {
    if edit.file() != file {
        return Some(range);
    }
    let Change::Patch(back) = edit else {
        return None;
    };
    // The edit in the files before it: `start..start + back.text.len()` became `back.range`.
    let start = back.range.start;
    let old_end = start + back.text.len();
    if range.end <= start {
        return Some(range);
    }
    if range.start >= old_end {
        let grown = back.range.len();
        let shrunk = back.text.len();
        return Some(range.start + grown - shrunk..range.end + grown - shrunk);
    }
    None
}

#[cfg(test)]
mod tests {
    use slideglance_doc::Files;

    use super::*;

    fn step(files: &mut Sources, history: &mut History, change: Change) {
        let back = change.apply(files).unwrap();
        history.record(Entry {
            origin: Origin::Edit,
            changes: vec![back],
            parts: Vec::new(),
        });
    }

    #[test]
    fn a_file_added_and_removed_comes_back_by_undo() {
        let original = Files::from([("a.tsx".to_string(), b"a".to_vec())]);
        let mut files = Sources::from_files(original.clone());
        let mut history = History::default();
        step(
            &mut files,
            &mut history,
            Change::Write {
                file: "b.png".into(),
                bytes: Some(vec![0, 159, 146]),
            },
        );
        step(
            &mut files,
            &mut history,
            Change::Write {
                file: "a.tsx".into(),
                bytes: None,
            },
        );
        assert_eq!(files.paths(), ["b.png"]);
        while history.undo(&mut files).unwrap().is_some() {}
        assert_eq!(files.to_files().unwrap(), original);
        assert_eq!(history.depth(), (0, 2));
    }

    #[test]
    fn the_oldest_steps_go_first_past_the_limit() {
        let mut files = Sources::from_files(Files::from([("a.tsx".to_string(), Vec::new())]));
        let mut history = History::new(40);
        for i in 0..10 {
            let len = files.read("a.tsx").unwrap().len();
            step(
                &mut files,
                &mut history,
                Change::Patch(SourcePatch {
                    file: "a.tsx".into(),
                    range: len..len,
                    text: format!("{i}"),
                }),
            );
        }
        // Each undo entry removes one letter: the empty text and the 5-byte path.
        assert!(history.size() <= 40, "{}", history.size());
        assert_eq!(history.depth(), (8, 0));
        while history.undo(&mut files).unwrap().is_some() {}
        assert_eq!(
            &*files.read("a.tsx").unwrap(),
            b"01",
            "the two oldest steps were dropped"
        );
    }

    #[test]
    fn a_new_step_drops_the_redo_steps() {
        let mut files = Sources::from_files(Files::from([("a.tsx".to_string(), b"x".to_vec())]));
        let mut history = History::default();
        let set = |text: &str| Change::between("a.tsx", Some(b"x"), Some(text.as_bytes()));
        step(&mut files, &mut history, set("y").unwrap());
        history.undo(&mut files).unwrap();
        assert_eq!(history.depth(), (0, 1));
        step(&mut files, &mut history, set("z").unwrap());
        assert_eq!(history.depth(), (1, 0));
        assert_eq!(history.redo(&mut files).unwrap(), None);
    }
}
