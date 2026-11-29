//! A change shown before it is made: a value dragged on a slider is shown on the slide while
//! the pointer moves, and becomes one step of the history when it is let go.
//!
//! Each [`Session::draft`] applies its changes on top of the files as they stand, as an edit
//! does, and builds through the same fast path, so the slide shows the value dragged to. It
//! writes nothing into the deck folder and records nothing in the history. The draft keeps the
//! bytes each file it touched held before its first change. [`Session::keep_draft`] writes the
//! touched files and records one step whose change takes each file back to those bytes (the
//! smallest patch between the two texts); [`Session::drop_draft`] puts the bytes back and
//! builds again. Any other change of the session keeps an open draft first, so the history
//! never holds an edit made over a draft it does not know.
//!
//! One frame of a drag costs what one edit costs: its patches, one build of the slides they
//! touch. Releasing costs the writes of the touched files and no build.
//!
//! Bound: the bytes of the files the draft touched, released when it is kept or dropped.

use std::collections::{BTreeMap, BTreeSet};

use typecore_model::assets::AssetError;

use super::Session;
use typecore_session::PatchError;
use typecore_session::SessionError;
use typecore_session::{Change, Entry, Origin};

/// The files a draft touched, each with the bytes it held before the draft's first change;
/// none for a file the draft created.
#[derive(Debug, Default)]
pub(super) struct Draft {
    before: BTreeMap<String, Option<Vec<u8>>>,
}

impl Draft {
    fn touched(&self) -> BTreeSet<String> {
        self.before.keys().cloned().collect()
    }
}

impl Session {
    /// Applies `changes` on top of the files as they stand and builds again, as an edit does,
    /// without writing them into the deck folder or recording a step of the history: the
    /// value a drag shows while it moves. Several drafts in a row add up to one draft.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when the session only views its deck or a change does not apply; the
    /// files are then as they were before this call.
    pub fn draft(&mut self, changes: &[Change]) -> Result<(), SessionError> {
        self.writable()?;
        if changes.is_empty() {
            return Ok(());
        }
        // The bytes of each file this call touches first, read before any change applies.
        let mut before: BTreeMap<String, Option<Vec<u8>>> = BTreeMap::new();
        for change in changes {
            let file = change.file();
            let known = self
                .draft
                .as_ref()
                .is_some_and(|d| d.before.contains_key(file));
            if !known && !before.contains_key(file) {
                before.insert(file.to_string(), self.read_now(file)?);
            }
        }
        let entry = Entry {
            origin: Origin::Edit,
            changes: changes.to_vec(),
            parts: Vec::new(),
            mark: None,
        };
        entry.apply(&mut self.files)?;
        let touched = entry.files();
        self.draft
            .get_or_insert_with(Draft::default)
            .before
            .extend(before);
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Whether a draft is open.
    #[must_use]
    pub fn has_draft(&self) -> bool {
        self.draft.is_some()
    }

    /// Makes the open draft one step of the history: writes the files it touched and records
    /// the change back to what they held before it. Builds nothing: the build shown is the
    /// draft's. `Ok(false)` when no draft is open or it changed nothing in the end.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when a touched file cannot be written; the draft is then dropped, the
    /// files and the folder put back as they were before it, and the deck built again.
    pub fn keep_draft(&mut self) -> Result<bool, SessionError> {
        let Some(draft) = self.draft.take() else {
            return Ok(false);
        };
        let mut back = Vec::new();
        for (file, old) in &draft.before {
            let now = self.read_now(file)?;
            if let Some(change) = Change::between(file, now.as_deref(), old.as_deref()) {
                back.push(change);
            }
        }
        if back.is_empty() {
            return Ok(false);
        }
        let touched = draft.touched();
        if let Err(e) = self.write(&touched) {
            self.put_back(&draft)?;
            self.write_back(&touched);
            self.mark(touched);
            self.build();
            return Err(e);
        }
        self.history.record(Entry {
            origin: Origin::Edit,
            changes: back,
            parts: Vec::new(),
            mark: None,
        });
        Ok(true)
    }

    /// Takes the open draft back: the files it touched hold what they held before it, and the
    /// deck is built again. `Ok(false)` when no draft is open.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when a file cannot be put back.
    pub fn drop_draft(&mut self) -> Result<bool, SessionError> {
        let Some(draft) = self.draft.take() else {
            return Ok(false);
        };
        self.put_back(&draft)?;
        self.mark(draft.touched());
        self.build();
        Ok(true)
    }

    /// Puts the bytes each file held before `draft` back into the files held.
    fn put_back(&mut self, draft: &Draft) -> Result<(), SessionError> {
        for (file, old) in &draft.before {
            let put = match old {
                Some(bytes) => self.files.insert(file, bytes.clone()),
                None => self.files.remove(file),
            };
            put.map_err(PatchError::Unreadable)?;
        }
        Ok(())
    }

    /// The bytes `file` holds now; none for a file the session does not hold.
    fn read_now(&self, file: &str) -> Result<Option<Vec<u8>>, SessionError> {
        match self.files.read(file) {
            Ok(bytes) => Ok(Some(bytes.to_vec())),
            Err(AssetError::Unknown(_)) => Ok(None),
            Err(e) => Err(SessionError::Asset(e)),
        }
    }

    /// Keeps an open draft before another change is made over it.
    pub(super) fn settle_draft(&mut self) -> Result<(), SessionError> {
        self.keep_draft().map(|_| ())
    }
}
