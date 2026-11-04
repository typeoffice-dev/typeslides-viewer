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
//!
//! The write into a PPTX file reads the file whole and writes it again, so it can be made on a
//! thread of its own ([`Session::write_ink_in_background`]): the edit is applied to the
//! sources and built at once, answered with a ticket, and its change of the package is queued
//! ([`super::writer`]). A write that fails rolls the sources back past every edit not yet
//! written, builds once and says from which ticket on the edits are gone ([`InkLost`]). A
//! change that reads the file, a hidden slide written into it or the file imported again,
//! waits for the writes first. At most [`UNWRITTEN_LIMIT`] edits wait for the writer: the edit
//! past it waits for the writes before it is made.

use std::collections::BTreeSet;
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
#[cfg(not(target_arch = "wasm32"))]
use super::writer::{Outcome, PackageWriter, Pending};
use super::{Saved, Session};
use crate::SessionError;
use crate::history::{Change, Entry, Origin};
#[cfg(not(target_arch = "wasm32"))]
use crate::lock::WriteLock;
use crate::patch::SourcePatch;
#[cfg(not(target_arch = "wasm32"))]
use crate::watch::Waker;

/// What came of a slide's ink edit: where it was kept and the deck path of each content
/// part's file it added, in the order of the edits that added them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InkSaved {
    pub saved: Saved,
    pub added: Vec<String>,
    /// The order the session made the edit in, counted from 1 per session; 0 for an edit
    /// written where it was answered. An edit written in the background can be lost later
    /// ([`InkLost`]), and a ticket names which.
    pub ticket: u64,
}

/// The most ink edits answered and not yet in the file: the next edit waits for the writes
/// past it.
#[cfg(not(target_arch = "wasm32"))]
pub const UNWRITTEN_LIMIT: usize = 64;

/// The ink edits of a PPTX file that its write could not keep: every edit answered with a
/// ticket of `from` on is rolled back in the sources and the build, and `reason` is why the
/// file could not be written.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct InkLost {
    pub from: u64,
    pub reason: SessionError,
}

/// An ink edit applied to the sources whose write into the PPTX file has not ended.
#[cfg(not(target_arch = "wasm32"))]
struct Unwritten {
    ticket: u64,
    /// The edit that undoes it.
    back: Entry,
    /// The files it changed.
    touched: BTreeSet<String>,
}

/// The ink edits of a session that writes a PPTX file's ink in the background.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub(super) struct InkWrites {
    /// What the writer calls after each write; none while the writes are made where the edit
    /// is answered.
    done: Option<Waker>,
    writer: Option<PackageWriter>,
    unwritten: Vec<Unwritten>,
    /// The ticket of the last edit answered.
    ticket: u64,
    lost: Option<InkLost>,
    /// Whether a write dropped the file's digital signature and nobody was told.
    signature_dropped: bool,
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
        // An earlier edit that could not be written is rolled back before this one is made.
        #[cfg(not(target_arch = "wasm32"))]
        match self.inks.unwritten.len() >= UNWRITTEN_LIMIT {
            // The writer is that far behind: the edit waits for it, so what the session holds
            // for the file stays bounded however fast the edits come.
            true => self.finish_ink_writes(),
            false => self.settle_ink_writes(),
        }
        let taken = self.package_names();
        let built = match (&self.built, &self.problem) {
            (Some(built), None) => built,
            _ => return Err(SessionError::Unbuilt),
        };
        let change = slide_ink_edit(built, &self.files, slide, edits, &|asset| {
            taken.contains(&ink_part(asset))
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
            ticket: 0,
        };
        if changes.is_empty() {
            return Ok(saved);
        }
        if !self.viewing {
            self.change(changes, Origin::Edit, Vec::new())?;
            return Ok(saved);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.writes_ink_later() {
            self.start_ink_writer()?;
            let entry = Entry {
                origin: Origin::Edit,
                changes,
                parts: Vec::new(),
            };
            let back = entry.apply(&mut self.files)?;
            let touched = entry.files();
            self.note_package_names(&change.package);
            saved.ticket = self.queue_ink_write(slide, change.package, back, touched.clone());
            self.mark(touched);
            self.build();
            return Ok(saved);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let (_lock, signature_dropped) = self.write_ink(slide, &change.package)?;
        #[cfg(not(target_arch = "wasm32"))]
        self.note_package_names(&change.package);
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
        if let Some(held) = &mut self.held {
            held.record_ink(slide, &change.package);
        }
        self.mark(touched);
        self.build();
        #[cfg(not(target_arch = "wasm32"))]
        if signature_dropped {
            saved.saved = Saved::FileSignatureDropped;
        }
        Ok(saved)
    }

    /// Writes the ink of the PPTX file the session views on a thread of its own from now on:
    /// [`Session::set_slide_ink`] answers once the sources take the edit and the slide is
    /// built, and `done` is called, from the writer's thread, after each write. What a deck
    /// folder or a deck in memory takes is written where the edit is answered as before.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_ink_in_background(&mut self, done: Waker) {
        self.inks.done = Some(done);
    }

    /// Reads what the background writes ended with: the edits they made good are let go, and
    /// when one failed, the edits not yet written are rolled back and the deck is built once;
    /// the loss waits for [`Session::take_ink_lost`]. Does not wait.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn settle_ink_writes(&mut self) {
        let outcomes = self
            .inks
            .writer
            .as_ref()
            .map(PackageWriter::outcomes)
            .unwrap_or_default();
        for outcome in outcomes {
            match outcome {
                Outcome::Written {
                    ticket,
                    signature_dropped,
                } => {
                    self.inks.unwritten.retain(|u| u.ticket > ticket);
                    self.inks.signature_dropped |= signature_dropped;
                }
                Outcome::Failed { first, error } => self.roll_back_ink(first, error),
            }
        }
    }

    /// Waits for the background writes to end, then [`Session::settle_ink_writes`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn finish_ink_writes(&mut self) {
        if let Some(writer) = &self.inks.writer {
            writer.flush();
        }
        self.settle_ink_writes();
    }

    /// The loss the last settled writes left, once: the edits of a ticket from [`InkLost::from`]
    /// on are no longer in the sources, the build or the file.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn take_ink_lost(&mut self) -> Option<InkLost> {
        self.inks.lost.take()
    }

    /// Whether a background write dropped the file's digital signature since the last call,
    /// once: the edit that began it was answered as kept in the file ([`Saved::File`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn take_ink_signature_dropped(&mut self) -> bool {
        std::mem::take(&mut self.inks.signature_dropped)
    }

    /// How many ink edits were answered and are not in the file yet.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn unwritten_ink(&self) -> usize {
        self.inks.unwritten.len()
    }

    /// Whether an edit of the ink of this session is written after it is answered: the
    /// session views a PPTX file and was told to write in the background.
    #[cfg(not(target_arch = "wasm32"))]
    fn writes_ink_later(&self) -> bool {
        self.inks.done.is_some()
            && matches!(
                self.followed.as_ref().map(|f| &f.place),
                Some(Place::Package(_))
            )
    }

    /// Starts the thread that writes the ink of the PPTX file, once.
    #[cfg(not(target_arch = "wasm32"))]
    fn start_ink_writer(&mut self) -> Result<(), SessionError> {
        if self.inks.writer.is_some() {
            return Ok(());
        }
        let (Some(Place::Package(package)), Some(done)) = (
            self.followed.as_ref().map(|f| &f.place),
            self.inks.done.clone(),
        ) else {
            return Ok(());
        };
        let writer = PackageWriter::start(
            package.file.clone(),
            package.limits,
            package.own.clone(),
            done,
        )
        .map_err(|error| SessionError::Io {
            path: package.file.clone(),
            error,
        })?;
        self.inks.writer = Some(writer);
        Ok(())
    }

    /// Queues the change of the package an edit makes, applied to the sources already, and
    /// answers the edit's ticket.
    #[cfg(not(target_arch = "wasm32"))]
    fn queue_ink_write(
        &mut self,
        slide: usize,
        package: Vec<InkPartEdit>,
        back: Entry,
        touched: BTreeSet<String>,
    ) -> u64 {
        self.inks.ticket += 1;
        let ticket = self.inks.ticket;
        self.inks.unwritten.push(Unwritten {
            ticket,
            back,
            touched,
        });
        if let Some(writer) = &self.inks.writer {
            writer.submit(Pending {
                ticket,
                slide,
                edits: package,
            });
        }
        ticket
    }

    /// Takes back every edit not written, last first, and builds once. The writer takes edits
    /// again.
    #[cfg(not(target_arch = "wasm32"))]
    fn roll_back_ink(&mut self, from: u64, reason: SessionError) {
        let mut touched = BTreeSet::new();
        while let Some(edit) = self.inks.unwritten.pop() {
            match edit.back.apply(&mut self.files) {
                Ok(_) => touched.extend(edit.touched),
                // The sources no longer hold what the edit changed: they are imported from the
                // file again at the next change of it.
                Err(e) => log::warn!("an ink edit could not be rolled back: {e}"),
            }
        }
        self.mark(touched);
        self.build();
        // The names of the parts the lost edits added or took out are the file's again.
        self.forget_package_names();
        if let Some(writer) = &self.inks.writer {
            writer.reset();
        }
        // Two losses before anyone asked are one: the earlier ticket names what is gone.
        match self.inks.lost.take() {
            Some(lost) if lost.from <= from => self.inks.lost = Some(lost),
            _ => self.inks.lost = Some(InkLost { from, reason }),
        }
    }

    /// Waits for the background writes before a change that reads or writes the file itself.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn wait_for_ink_writes(&mut self) {
        if self.inks.writer.is_some() {
            self.finish_ink_writes();
        }
    }

    /// The part names of the PPTX file the session views, which an ink file added must not
    /// take; none for any other deck. The file is read once: the ink edits keep the names after.
    fn package_names(&mut self) -> BTreeSet<String> {
        if let Some(held) = &mut self.held {
            return held.names().clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(Place::Package(package)) = self.followed.as_mut().map(|f| &mut f.place) {
            if package.names.is_none()
                && let Ok(bytes) = std::fs::read(&package.file)
            {
                package.names = slideglance_pptx::part_names(&bytes, &package.limits)
                    .ok()
                    .map(|names| names.into_iter().collect());
            }
            return package.names.clone().unwrap_or_default();
        }
        BTreeSet::new()
    }

    /// Reads the part names of the PPTX file again at the next ink edit.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn forget_package_names(&mut self) {
        if let Some(Place::Package(package)) = self.followed.as_mut().map(|f| &mut f.place) {
            package.names = None;
        }
    }

    /// The part names of the PPTX file once `edits` are written: the parts they add, and
    /// without the parts they take out.
    #[cfg(not(target_arch = "wasm32"))]
    fn note_package_names(&mut self, edits: &[InkPartEdit]) {
        if let Some(Place::Package(package)) = self.followed.as_mut().map(|f| &mut f.place)
            && let Some(names) = &mut package.names
        {
            for edit in edits {
                match edit {
                    InkPartEdit::Add { part, .. } => {
                        names.insert(part.clone());
                    }
                    InkPartEdit::Remove { part } => {
                        names.remove(part);
                    }
                    InkPartEdit::Replace { .. } => {}
                }
            }
        }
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
                package.own.set(stamp);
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
