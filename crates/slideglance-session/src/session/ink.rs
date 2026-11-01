//! A slide's ink: the strokes a viewer keeps from a slide show or changes, written where the
//! deck lives the way hiding a slide is ([`super::hidden`]).
//!
//! The change is one InkML file written or taken out per content part and one patch of the
//! slide's source ([`slideglance_doc::slide_ink_edit`]). In a deck folder the files are written
//! under the folder's write lock, taken for the write alone. In a PPTX file the slide part, its
//! relationships, the content types and the ink parts are written into the package, every
//! other entry copied as stored ([`set_slide_ink`]), and the imported sources take the same
//! change. A deck read from memory takes it in memory only ([`Saved::Memory`]). In every case
//! the deck is built again through the fast path, which builds again the one slide whose
//! source changed.
//!
//! A session that views its deck keeps no history: the viewer that asked keeps the edits it
//! made and undoes one by asking for its inverse. A session that writes its deck records the
//! change as a step of its history like any other edit.

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
use slideglance_doc::write_by_rename;
use slideglance_doc::{InkEdit, ink_part, slide_ink_edit};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_pptx::{InkPartEdit, ReadLimits, set_slide_ink};

#[cfg(not(target_arch = "wasm32"))]
use super::Place;
#[cfg(not(target_arch = "wasm32"))]
use super::hidden::Stamp;
use super::{Saved, Session};
use crate::SessionError;
use crate::history::{Change, Entry, Origin};
#[cfg(not(target_arch = "wasm32"))]
use crate::lock::WriteLock;
use crate::patch::SourcePatch;

/// What came of a slide's ink edit: where it was kept and the deck path of each content
/// part's file it added, in the order of the edits that added them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InkSaved {
    pub saved: Saved,
    pub added: Vec<String>,
}

impl Session {
    /// Applies `edits` in order to the ink of the slide at `slide`, writing the change where
    /// the deck lives, and builds again. Refused when the current sources do not build
    /// ([`SessionError::Unbuilt`]), when the slide's source does not hold the ink where the
    /// edit reaches it ([`SessionError::Ink`]), when the package cannot take it
    /// ([`SessionError::InkPackage`]), and for a deck folder another session writes
    /// ([`SessionError::Locked`]).
    pub fn set_slide_ink(
        &mut self,
        slide: usize,
        edits: &[InkEdit],
    ) -> Result<InkSaved, SessionError> {
        let built = match (&self.built, &self.problem) {
            (Some(built), None) => built,
            _ => return Err(SessionError::Unbuilt),
        };
        let taken = self.package_names();
        let change = slide_ink_edit(built, &self.files, slide, edits, &|asset| {
            taken.iter().any(|n| *n == ink_part(asset))
        })
        .map_err(SessionError::Ink)?;
        let mut changes: Vec<Change> = change
            .patches
            .iter()
            .map(|p| {
                Change::Patch(SourcePatch {
                    file: p.file.clone(),
                    range: p.range.clone(),
                    text: p.text.clone(),
                })
            })
            .collect();
        changes.extend(change.files.iter().map(|(file, bytes)| Change::Write {
            file: file.clone(),
            bytes: bytes.clone(),
        }));
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut saved = InkSaved {
            saved: self.saved_to(),
            added: change.added.clone(),
        };
        if changes.is_empty() {
            return Ok(saved);
        }
        if !self.viewing {
            self.change(changes, Origin::Edit, Vec::new())?;
            return Ok(saved);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let (_lock, signature_dropped) = self.write_ink(slide, &change.package)?;
        let entry = Entry {
            origin: Origin::Edit,
            changes,
            parts: Vec::new(),
        };
        let back = entry.apply(&mut self.files)?;
        let touched = entry.files();
        if let Err(e) = self.write(&touched) {
            back.apply(&mut self.files)?;
            return Err(e);
        }
        self.mark(touched);
        self.build();
        #[cfg(not(target_arch = "wasm32"))]
        if signature_dropped {
            saved.saved = Saved::FileSignatureDropped;
        }
        Ok(saved)
    }

    /// The part names of the PPTX file the session views, which an ink file added must not
    /// take; none for any other deck.
    fn package_names(&self) -> Vec<String> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(Place::Package(package)) = self.followed.as_ref().map(|f| &f.place)
            && let Ok(bytes) = std::fs::read(&package.file)
        {
            return slideglance_pptx::part_names(&bytes, &package.limits).unwrap_or_default();
        }
        Vec::new()
    }

    /// For a session that views a deck folder, takes its write lock for the write that
    /// follows; for one that views a PPTX file, writes the slide's ink into the package, and
    /// says whether that dropped a digital signature.
    #[cfg(not(target_arch = "wasm32"))]
    fn write_ink(
        &mut self,
        slide: usize,
        edits: &[InkPartEdit],
    ) -> Result<(Option<WriteLock>, bool), SessionError> {
        match self.followed.as_mut().map(|f| &mut f.place) {
            Some(Place::Folder(folder)) => Ok((Some(WriteLock::acquire(&folder.root)?), false)),
            Some(Place::Package(package)) => {
                let (stamp, signature_dropped) =
                    write_package(&package.file, &package.limits, slide, edits)?;
                package.own = Some(stamp);
                Ok((None, signature_dropped))
            }
            None => Ok((None, false)),
        }
    }
}

/// Writes the slide's ink into the PPTX file `file`, read within `limits`, by a file renamed
/// into its place; returns the file as written and whether writing dropped a digital
/// signature.
#[cfg(not(target_arch = "wasm32"))]
fn write_package(
    file: &Path,
    limits: &ReadLimits,
    slide: usize,
    edits: &[InkPartEdit],
) -> Result<(Stamp, bool), SessionError> {
    let io = |error| SessionError::Io {
        path: file.to_path_buf(),
        error,
    };
    let bytes = std::fs::read(file).map_err(io)?;
    let written = set_slide_ink(&bytes, slide, edits, limits).map_err(SessionError::InkPackage)?;
    if written.bytes != bytes {
        write_by_rename(file, &written.bytes).map_err(io)?;
    }
    Ok((Stamp::of(file).map_err(io)?, !written.warnings.is_empty()))
}
