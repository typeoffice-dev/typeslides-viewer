//! Undo and redo: the history of source changes.
//!
//! Edits from the screen, from agents and changes made to the files from outside go into the
//! same history. Every entry holds the changes that undo it, so undoing an entry applies them
//! and pushes their own inverses as the entry redo applies.
//!
//! Bound: the history holds at most [`History::limit`] bytes of change text. When an entry
//! would pass it, the oldest undo entries are dropped first; the redo entries are dropped by
//! every new entry, as they no longer follow from the sources.

use std::collections::BTreeSet;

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

/// Where an entry of the history came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// An edit made through the session.
    Edit,
    /// A change made to the files from outside, which the file watch reported.
    External,
}

/// A step of the history: the changes that undo it, in the order they apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub origin: Origin,
    pub changes: Vec<Change>,
}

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
        Ok(Entry {
            origin: self.origin,
            changes: inverse,
        })
    }
}

/// The undo and redo stacks.
#[derive(Debug, Clone)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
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
            limit,
        }
    }

    /// Records the changes that undo a step just taken.
    pub fn record(&mut self, entry: Entry) {
        if entry.changes.is_empty() {
            return;
        }
        self.redo.clear();
        self.undo.push(entry);
        self.trim();
    }

    /// Undoes the latest step on `files` and returns the files it changed, or `None` when
    /// there is no step to undo.
    pub fn undo(&mut self, files: &mut Sources) -> Result<Option<BTreeSet<String>>, PatchError> {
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
    }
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
