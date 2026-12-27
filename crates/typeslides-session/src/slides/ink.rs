//! A slide's ink: the strokes a viewer keeps from a slide show or changes, written where the
//! deck lives the way hiding a slide is ([`super::hidden`]).
//!
//! The change is one InkML file written or taken out per content part and one patch of the
//! slide's source ([`typeslides_doc::slide_ink_edit`]). In a deck folder the files are written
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

use crate::product::SlidesOf;
use crate::slides::PackageSlides;
use std::collections::{BTreeMap, BTreeSet};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use typecore_doc::Sources;
#[cfg(not(target_arch = "wasm32"))]
use typecore_doc::write_by_rename;
use typecore_model::assets::{DocumentFiles, FileBytes};
#[cfg(not(target_arch = "wasm32"))]
use typecore_package::ReadLimits;
use typeslides_doc::{AssetError, InkChange, InkEdit, ink_part, slide_ink_edit};
#[cfg(not(target_arch = "wasm32"))]
use typeslides_pptx::{InkPartEdit, SavedAt, SlideId, set_slide_ink};

#[cfg(not(target_arch = "wasm32"))]
use super::writer::{Outcome, PackageWriter, Pending};
#[cfg(not(target_arch = "wasm32"))]
use crate::PRESENTATION_FOLDER;
use crate::SlidesError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::FollowedPlace;
use typecore_session::SessionError;
use typecore_session::SourcePatch;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Stamp;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Waker;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::WriteLock;
use typecore_session::{Change, Entry, Origin};
use typecore_session::{Saved, Session};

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
pub(crate) struct InkWrites {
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

/// The presentation's operations of this module on a session.
pub(crate) trait InkOps: Sized {
    fn set_slide_ink(&mut self, slide: usize, edits: &[InkEdit]) -> Result<InkSaved, SessionError>;
    fn set_ink_of_slides(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<Vec<String>, SessionError>;
    fn ink_changes(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<(Vec<Change>, Vec<InkChange>), SessionError>;
    /// The changes of [`InkOps::set_ink_of_slides`], not made: refused for a session that only
    /// views its deck, a slide named twice taking both lists of edits in order.
    fn edited_ink_changes(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<(Vec<Change>, Vec<InkChange>), SessionError>;
    #[cfg(not(target_arch = "wasm32"))]
    fn write_ink_in_background(&mut self, done: Waker);
    #[cfg(not(target_arch = "wasm32"))]
    fn settle_ink_writes(&mut self);
    #[cfg(not(target_arch = "wasm32"))]
    fn finish_ink_writes(&mut self);
    #[cfg(not(target_arch = "wasm32"))]
    fn take_ink_lost(&mut self) -> Option<InkLost>;
    #[cfg(not(target_arch = "wasm32"))]
    fn take_ink_signature_dropped(&mut self) -> bool;
    #[cfg(not(target_arch = "wasm32"))]
    fn unwritten_ink(&self) -> usize;
    #[cfg(not(target_arch = "wasm32"))]
    fn writes_ink_later(&self) -> bool;
    #[cfg(not(target_arch = "wasm32"))]
    fn start_ink_writer(&mut self) -> Result<(), SessionError>;
    #[cfg(not(target_arch = "wasm32"))]
    fn queue_ink_write(
        &mut self,
        slide: SlideId,
        package: Vec<InkPartEdit>,
        back: Entry,
        touched: BTreeSet<String>,
    ) -> u64;
    #[cfg(not(target_arch = "wasm32"))]
    fn roll_back_ink(&mut self, from: u64, reason: SessionError);
    #[cfg(not(target_arch = "wasm32"))]
    fn wait_for_ink_writes(&mut self);
    fn package_names(&mut self) -> BTreeSet<String>;
    #[cfg(not(target_arch = "wasm32"))]
    fn forget_package_names(&mut self);
    #[cfg(not(target_arch = "wasm32"))]
    fn note_package_names(&mut self, edits: &[InkPartEdit]);
    #[cfg(not(target_arch = "wasm32"))]
    fn write_ink(
        &mut self,
        slide: Option<SlideId>,
        edits: &[InkPartEdit],
    ) -> Result<(Option<WriteLock>, bool), SessionError>;
}

impl InkOps for Session {
    fn set_slide_ink(&mut self, slide: usize, edits: &[InkEdit]) -> Result<InkSaved, SessionError> {
        // An earlier edit that could not be written is rolled back before this one is made.
        #[cfg(not(target_arch = "wasm32"))]
        match self.slides_mut().inks.unwritten.len() >= UNWRITTEN_LIMIT {
            // The writer is that far behind: the edit waits for it, so what the session holds
            // for the file stays bounded however fast the edits come.
            true => self.finish_ink_writes(),
            false => self.settle_ink_writes(),
        }
        let (changes, mut made) = self.ink_changes(&[(slide, edits)])?;
        let change = made.pop().ok_or(SessionError::Unbuilt)?;
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut saved = InkSaved {
            saved: self.saved_to(),
            added: change.added.clone(),
            ticket: 0,
        };
        if changes.is_empty() {
            return Ok(saved);
        }
        if !self.is_viewing() {
            self.edit_changes(&changes)?;
            return Ok(saved);
        }
        let of_package = self.package_slides([slide])?.pop();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(of_package) = of_package.filter(|_| self.writes_ink_later()) {
            self.start_ink_writer()?;
            let entry = Entry {
                origin: Origin::Edit,
                changes,
                parts: Vec::new(),
                mark: None,
            };
            let back = self.apply_unrecorded(&entry)?;
            let touched = entry.files();
            self.note_package_names(&change.package);
            saved.ticket = self.queue_ink_write(of_package, change.package, back, touched.clone());
            self.rebuild(touched);
            return Ok(saved);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let (_lock, signature_dropped) = self.write_ink(of_package, &change.package)?;
        #[cfg(not(target_arch = "wasm32"))]
        self.note_package_names(&change.package);
        let entry = Entry {
            origin: Origin::Edit,
            changes,
            parts: Vec::new(),
            mark: None,
        };
        let back = self.apply_unrecorded(&entry)?;
        let touched = entry.files();
        if let Err(e) = self.write_files(&touched) {
            self.apply_unrecorded(&back)?;
            return Err(e);
        }
        if let (Some(held), Some(of_package)) = (&mut self.slides_mut().held, of_package) {
            held.record_ink(of_package, &change.package);
        }
        self.rebuild(touched);
        #[cfg(not(target_arch = "wasm32"))]
        if signature_dropped {
            saved.saved = Saved::FileSignatureDropped;
        }
        Ok(saved)
    }

    fn set_ink_of_slides(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<Vec<String>, SessionError> {
        let (changes, made) = self.edited_ink_changes(slides)?;
        if !changes.is_empty() {
            self.edit_changes(&changes)?;
        }
        Ok(made.into_iter().flat_map(|c| c.added).collect())
    }

    fn edited_ink_changes(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<(Vec<Change>, Vec<InkChange>), SessionError> {
        if self.is_viewing() {
            return Err(SessionError::Viewing);
        }
        // A slide named twice takes its edits in the order given, as one change.
        let mut merged: Vec<(usize, Vec<InkEdit>)> = Vec::new();
        for (slide, edits) in slides {
            match merged.iter_mut().find(|(s, _)| s == slide) {
                Some((_, kept)) => kept.extend(edits.iter().cloned()),
                None => merged.push((*slide, edits.to_vec())),
            }
        }
        let slides: Vec<(usize, &[InkEdit])> =
            merged.iter().map(|(s, e)| (*s, e.as_slice())).collect();
        self.ink_changes(&slides)
    }

    fn ink_changes(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<(Vec<Change>, Vec<InkChange>), SessionError> {
        let taken = self.package_names();
        let built = match (self.built(), self.problem()) {
            (Some(built), None) => built,
            _ => return Err(SessionError::Unbuilt),
        };
        let root = &self.evaluated().ok_or(SessionError::Unbuilt)?.root;
        let place = |slide: usize| {
            built
                .sites
                .units
                .get(slide)
                .and_then(|site| site.source.as_ref())
                .map(|s| (s.file.clone(), s.line, s.column))
        };
        // The files in the order `slides` first names them, and within a file the slides from
        // the last source back to the first.
        let mut files: Vec<Option<String>> = Vec::new();
        let placed: Vec<(usize, Option<SourcePlace>)> = slides
            .iter()
            .map(|&(slide, _)| {
                let at = place(slide);
                let file = at.as_ref().map(|(f, _, _)| f.clone());
                if !files.contains(&file) {
                    files.push(file);
                }
                (slide, at)
            })
            .collect();
        let mut order: Vec<usize> = (0..slides.len()).collect();
        order.sort_by(|&a, &b| {
            let file = |i: usize| {
                let named = placed[i].1.as_ref().map(|(f, _, _)| f.clone());
                files.iter().position(|f| *f == named)
            };
            file(a)
                .cmp(&file(b))
                .then_with(|| placed[b].1.cmp(&placed[a].1))
        });
        let mut overlay = Overlay {
            base: self.files(),
            changed: BTreeMap::new(),
        };
        let mut changes = Vec::new();
        let mut made: Vec<Option<InkChange>> = vec![None; slides.len()];
        for at in order {
            let (slide, edits) = slides[at];
            let change = slide_ink_edit(built, root, &overlay, slide, edits, &|asset| {
                taken.contains(&ink_part(asset))
            })
            .map_err(SlidesError::Ink)?;
            for p in &change.patches {
                let text = overlay
                    .text(&p.file)
                    .ok_or_else(|| SessionError::BadPath(p.file.clone()))?;
                let mut text = text;
                if !text.is_char_boundary(p.range.start)
                    || !text.is_char_boundary(p.range.end)
                    || p.range.end > text.len()
                    || p.range.start > p.range.end
                {
                    return Err(SessionError::BadPath(p.file.clone()));
                }
                text.replace_range(p.range.clone(), &p.text);
                overlay
                    .changed
                    .insert(p.file.clone(), Some(text.into_bytes()));
                changes.push(Change::Patch(SourcePatch {
                    file: p.file.clone(),
                    range: p.range.clone(),
                    text: p.text.clone(),
                }));
            }
            for (file, bytes) in &change.files {
                overlay.changed.insert(file.clone(), bytes.clone());
                changes.push(Change::Write {
                    file: file.clone(),
                    bytes: bytes.clone(),
                });
            }
            made[at] = Some(change);
        }
        Ok((changes, made.into_iter().flatten().collect()))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_ink_in_background(&mut self, done: Waker) {
        self.slides_mut().inks.done = Some(done);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn settle_ink_writes(&mut self) {
        let outcomes = self
            .slides()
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
                    self.slides_mut()
                        .inks
                        .unwritten
                        .retain(|u| u.ticket > ticket);
                    self.slides_mut().inks.signature_dropped |= signature_dropped;
                }
                Outcome::Failed { first, error } => self.roll_back_ink(first, error),
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn finish_ink_writes(&mut self) {
        if let Some(writer) = &self.slides_mut().inks.writer {
            writer.flush();
        }
        self.settle_ink_writes();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn take_ink_lost(&mut self) -> Option<InkLost> {
        self.slides_mut().inks.lost.take()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn take_ink_signature_dropped(&mut self) -> bool {
        std::mem::take(&mut self.slides_mut().inks.signature_dropped)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn unwritten_ink(&self) -> usize {
        self.slides().inks.unwritten.len()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn writes_ink_later(&self) -> bool {
        self.slides().inks.done.is_some()
            && matches!(self.followed_place(), Some(FollowedPlace::Package { .. }))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn start_ink_writer(&mut self) -> Result<(), SessionError> {
        if self.slides().inks.writer.is_some() {
            return Ok(());
        }
        let done = self.slides().inks.done.clone();
        let clock = self.slides().clock;
        let (Some(FollowedPlace::Package { file, limits, own }), Some(done)) =
            (self.followed_place(), done)
        else {
            return Ok(());
        };
        let file = file.to_path_buf();
        let writer = PackageWriter::start(file.clone(), *limits, own.clone(), clock, done)
            .map_err(|error| SessionError::Io { path: file, error })?;
        self.slides_mut().inks.writer = Some(writer);
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn queue_ink_write(
        &mut self,
        slide: SlideId,
        package: Vec<InkPartEdit>,
        back: Entry,
        touched: BTreeSet<String>,
    ) -> u64 {
        self.slides_mut().inks.ticket += 1;
        let ticket = self.slides_mut().inks.ticket;
        self.slides_mut().inks.unwritten.push(Unwritten {
            ticket,
            back,
            touched,
        });
        if let Some(writer) = &self.slides_mut().inks.writer {
            writer.submit(Pending {
                ticket,
                slide,
                edits: package,
            });
        }
        ticket
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn roll_back_ink(&mut self, from: u64, reason: SessionError) {
        let mut touched = BTreeSet::new();
        while let Some(edit) = self.slides_mut().inks.unwritten.pop() {
            match self.apply_unrecorded(&edit.back) {
                Ok(_) => touched.extend(edit.touched),
                // The sources no longer hold what the edit changed: they are imported from the
                // file again at the next change of it.
                Err(e) => log::warn!("an ink edit could not be rolled back: {e}"),
            }
        }
        self.rebuild(touched);
        // The names of the parts the lost edits added or took out are the file's again.
        self.forget_package_names();
        if let Some(writer) = &self.slides_mut().inks.writer {
            writer.reset();
        }
        // Two losses before anyone asked are one: the earlier ticket names what is gone.
        match self.slides_mut().inks.lost.take() {
            Some(lost) if lost.from <= from => self.slides_mut().inks.lost = Some(lost),
            _ => self.slides_mut().inks.lost = Some(InkLost { from, reason }),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn wait_for_ink_writes(&mut self) {
        if self.slides_mut().inks.writer.is_some() {
            self.finish_ink_writes();
        }
    }

    fn package_names(&mut self) -> BTreeSet<String> {
        if let Some(held) = &mut self.slides_mut().held {
            return held.names().clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let read = match self.followed_place() {
                Some(FollowedPlace::Package { file, limits, .. }) => {
                    Some((file.to_path_buf(), *limits))
                }
                _ => None,
            };
            if let Some((file, limits)) = read {
                if self.slides().names.is_none()
                    && let Ok(bytes) = std::fs::read(&file)
                {
                    self.slides_mut().names = typeslides_pptx::part_names(&bytes, &limits)
                        .ok()
                        .map(|names| names.into_iter().collect());
                }
                return self.slides().names.clone().unwrap_or_default();
            }
        }
        BTreeSet::new()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn forget_package_names(&mut self) {
        self.slides_mut().names = None;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn note_package_names(&mut self, edits: &[InkPartEdit]) {
        if let Some(FollowedPlace::Package { .. }) = self.followed_place()
            && let Some(names) = &mut self.slides_mut().names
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

    #[cfg(not(target_arch = "wasm32"))]
    fn write_ink(
        &mut self,
        slide: Option<SlideId>,
        edits: &[InkPartEdit],
    ) -> Result<(Option<WriteLock>, bool), SessionError> {
        let at = self.slides().saved_at();
        match self.followed_place() {
            Some(FollowedPlace::Folder { root }) => {
                Ok((Some(WriteLock::acquire(root, &PRESENTATION_FOLDER)?), false))
            }
            Some(FollowedPlace::Package { file, limits, own }) => {
                let slide = slide.ok_or(SlidesError::NoPackage)?;
                let (stamp, signature_dropped) = write_package(file, limits, (slide, edits), at)?;
                own.set(stamp);
                Ok((None, signature_dropped))
            }
            None => Ok((None, false)),
        }
    }
}

/// Writes the slide's ink into the PPTX file `file`, read within `limits`, by a file renamed
/// into its place, saved at `at`; returns the file as written and whether writing dropped a
/// digital signature.
#[cfg(not(target_arch = "wasm32"))]
fn write_package(
    file: &Path,
    limits: &ReadLimits,
    (slide, edits): (SlideId, &[InkPartEdit]),
    at: Option<SavedAt>,
) -> Result<(Stamp, bool), SessionError> {
    let io = |error| SessionError::Io {
        path: file.to_path_buf(),
        error,
    };
    let bytes = std::fs::read(file).map_err(io)?;
    let written =
        set_slide_ink(&bytes, slide, edits, limits, at).map_err(SlidesError::InkPackage)?;
    if written.bytes != bytes {
        write_by_rename(file, &written.bytes).map_err(io)?;
    }
    Ok((Stamp::of(file).map_err(io)?, !written.warnings.is_empty()))
}

/// Where a slide's source stands: its file, line and column.
type SourcePlace = (String, u32, u32);

/// The session's files with the changes of the slides an ink change took before, read as the
/// sources of the next slide.
struct Overlay<'f> {
    base: &'f Sources,
    /// The files changed so far, `None` for one taken out.
    changed: BTreeMap<String, Option<Vec<u8>>>,
}

impl Overlay<'_> {
    /// The text of `file` as the changes so far left it.
    fn text(&self, file: &str) -> Option<String> {
        let bytes = self.read(file).ok()?;
        String::from_utf8(bytes.to_vec()).ok()
    }
}

impl DocumentFiles for Overlay<'_> {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        let base = DocumentFiles::paths(self.base).filter(|p| !self.changed.contains_key(*p));
        let added = self
            .changed
            .iter()
            .filter(|(_, bytes)| bytes.is_some())
            .map(|(p, _)| p.as_str());
        Box::new(base.chain(added))
    }

    fn contains(&self, path: &str) -> bool {
        match self.changed.get(path) {
            Some(bytes) => bytes.is_some(),
            None => DocumentFiles::contains(self.base, path),
        }
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        match self.changed.get(path) {
            Some(Some(bytes)) => Ok(FileBytes::Borrowed(bytes)),
            Some(None) => Err(AssetError::Unknown(path.to_owned())),
            None => DocumentFiles::read(self.base, path),
        }
    }
}
