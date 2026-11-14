//! The value chip query read through the session (`docs/design/agent-authoring.md`, 「원문 편집
//! 질의」): the session holds one [`SourceIndex`] and brings it to the tree it evaluated in the
//! same step that installs that tree, so a query reads the tree the session shows and never an
//! index left behind by it.
//!
//! Bound: what [`SourceIndex`] holds (one entry per module and import, per call site resolved,
//! per binding asked about, and per child and grandchild of the root), dropped by an update
//! that names no files (a whole build: open, reload, a variant chosen) and with the session.

use std::collections::BTreeSet;

use slideglance_doc::DocError;
use slideglance_lang::{SourceIndexHeld, SourceIndexWork, ValueSource};
use slideglance_registry::Shared;

use super::Session;
use crate::ValueSourceError;

impl Session {
    /// Where the value at `path` (the prop's name, then object keys and list indexes, or
    /// `children` and a text child's index) of the element at element path `element` was
    /// written, and the chip that says what editing it there changes:
    /// `slideglance_lang::value_source` of [`Session::evaluated`], read through the index the
    /// session keeps per edit, so one query after one edit costs the value's work and not the
    /// deck's.
    ///
    /// # Errors
    ///
    /// [`ValueSourceError::Unevaluated`] when no tree stands for the files held,
    /// [`ValueSourceError::Variant`] while the session builds in a document variant other than
    /// the default (its tree carries the variant's values, which the chip would name as
    /// written in the modules), and [`ValueSourceError::Query`] for what the query itself
    /// refuses (no element at the path).
    pub fn value_source(
        &mut self,
        element: &str,
        path: &[String],
    ) -> Result<ValueSource, ValueSourceError> {
        if !self.variant.is_default() {
            return Err(ValueSourceError::Variant);
        }
        let tree = match &self.problem {
            None | Some(DocError::Model(_)) => self.memo.evaluated(),
            Some(_) => None,
        }
        .ok_or(ValueSourceError::Unevaluated)?;
        self.source_index
            .value_source(&self.files, &tree.root, element, path)
            .map_err(ValueSourceError::Query)
    }

    /// The node of the evaluated tree at element path `element`, found through the session's
    /// value index as [`Session::value_source`] finds it: the piece of the tree the path stands
    /// in, then the walk inside that piece, so one lookup after one edit costs the element's
    /// piece and not the deck. None where no tree stands for the files held, in a document
    /// variant other than the default, and for a path that names no node.
    pub fn evaluated_node(&mut self, element: &str) -> Option<Shared> {
        if !self.variant.is_default() {
            return None;
        }
        let tree = match &self.problem {
            None | Some(DocError::Model(_)) => self.memo.evaluated(),
            Some(_) => None,
        }?;
        self.source_index
            .locate(&self.files, &tree.root, element)
            .map(|(node, _)| node)
    }

    /// What the session's value index did so far ([`Session::value_source`]).
    #[must_use]
    pub fn source_index_work(&self) -> SourceIndexWork {
        self.source_index.work()
    }

    /// What the session's value index holds.
    #[must_use]
    pub fn source_index_held(&self) -> SourceIndexHeld {
        self.source_index.held()
    }

    /// Brings the index to the tree the session now shows, after a build that wrote the files
    /// `changed` (`None` for a build of every file). While no tree stands for the files held
    /// (a build that failed before it evaluated), the files are gathered and the index waits
    /// for the next tree, which a query cannot reach until then.
    pub(crate) fn update_source_index(&mut self, changed: Option<&BTreeSet<String>>) {
        match (&mut self.index_changed, changed) {
            (Some(gathered), Some(changed)) => gathered.extend(changed.iter().cloned()),
            (gathered, _) => *gathered = None,
        }
        let tree = match &self.problem {
            None | Some(DocError::Model(_)) => self.memo.evaluated(),
            Some(_) => None,
        };
        if let Some(tree) = tree {
            self.source_index
                .update(&self.files, &tree.root, self.index_changed.as_ref());
            self.index_changed = Some(BTreeSet::new());
        }
    }
}
