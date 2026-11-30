//! The build a window shows (viewer.md 「공용 패널」 패널이 받는 값): a snapshot of the document's
//! last build ([`typecore_session::Snapshot`]) and what the panels read of that build, made once
//! when the snapshot arrives. The panels read the document from it alone, whether the session
//! that built it is the app's own or lives on a thread of its own, so a build running elsewhere
//! never holds up a frame.
//!
//! What one build makes here, and what it reuses:
//!
//! - the snapshot's values (sites, font files, the faces read and not read) are shared;
//! - the errors of a build that failed, one row per diagnostic, placed by the product
//!   ([`DiagnosticPlaces`]);
//! - what the product's panels read of the build ([`ShownPart`]), which the product makes again
//!   from each snapshot as cheaply as it can;
//! - a generation number, one more for every snapshot, which the panels note as they draw.
//!
//! Bound: one snapshot and what was made of its build, replaced by the next build's.

use std::any::Any;
use std::mem;
use std::sync::Arc;

use slideglance_font::AppFonts;
use typecore_doc::{FolderFace, UnreadFace};
use typecore_l10n::Message;
use typecore_model::linked::LinkedSource;
use typecore_registry::part::PartChanges;
use typecore_registry::sites::Sites;
use typecore_registry::variants::{VariantChoices, VariantSelection};
use typecore_session::{BuildState, FontFiles, Holder, Snapshot, SourceState};

use crate::build_errors::{BuildError, DiagnosticPlaces, build_errors};

/// What the product's panels read of a build, made again from each snapshot.
pub trait ShownPart: 'static {
    /// Reads what the product's panels need of `snapshot`, the build just taken.
    fn adopt(&mut self, snapshot: &Snapshot<Message>);

    /// The part, to read back by its type.
    fn as_any(&self) -> &dyn Any;

    /// The part, to change by its type.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// What a window shows of a document's build.
pub struct Shown {
    snapshot: Snapshot<Message>,
    /// What the product's panels read of the build.
    part: Box<dyn ShownPart>,
    /// Where the product places a diagnostic in the list of a build's errors.
    places: &'static dyn DiagnosticPlaces,
    /// The errors the page area lists while the files do not build.
    errors: Vec<BuildError>,
    /// How many snapshots this window took since the document opened, the first being 0.
    generation: u64,
}

impl Shown {
    /// What `snapshot` holds, the first of a document opened, with the product's `part` of it
    /// and its errors placed by `places`.
    #[must_use]
    pub fn with_part(
        snapshot: Snapshot<Message>,
        part: Box<dyn ShownPart>,
        places: &'static dyn DiagnosticPlaces,
    ) -> Self {
        let mut shown = Shown {
            snapshot,
            part,
            places,
            errors: Vec::new(),
            generation: 0,
        };
        shown.adopt();
        shown
    }

    /// Takes `snapshot`, the document's next build: its errors, the product's part made again,
    /// and the generation one more.
    pub fn update(&mut self, snapshot: Snapshot<Message>) {
        self.snapshot = snapshot;
        self.generation += 1;
        self.adopt();
    }

    /// Reads what the panels need of the snapshot just taken.
    fn adopt(&mut self) {
        self.errors = build_errors(&self.snapshot.placed, self.places);
        self.part.adopt(&self.snapshot);
    }

    /// The product's part, when it is a `T`.
    #[must_use]
    pub fn part<T: 'static>(&self) -> Option<&T> {
        self.part.as_any().downcast_ref()
    }

    /// The product's part to change, when it is a `T`.
    pub fn part_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.part.as_any_mut().downcast_mut()
    }

    /// The snapshot shown.
    #[must_use]
    pub fn snapshot(&self) -> &Snapshot<Message> {
        &self.snapshot
    }

    /// How many snapshots the window took since the document opened, the first being 0.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Where the elements of the last build were written, to name one.
    #[must_use]
    pub fn sites(&self) -> Option<&Arc<Sites>> {
        self.snapshot.sites.as_ref()
    }

    /// The document's variants; none for one without them.
    #[must_use]
    pub fn variants(&self) -> &VariantChoices {
        &self.snapshot.variants
    }

    /// The document variant the document was built in.
    #[must_use]
    pub fn variant(&self) -> &VariantSelection {
        &self.snapshot.variant
    }

    /// The document's own font files as its last build read them.
    #[must_use]
    pub fn font_files(&self) -> &Arc<FontFiles> {
        &self.snapshot.font_files
    }

    /// Where the document's linked pictures are read from.
    #[must_use]
    pub fn linked(&self) -> Option<&Arc<dyn LinkedSource>> {
        self.snapshot.linked.as_ref()
    }

    /// The app font set the document is measured in.
    #[must_use]
    pub fn fonts(&self) -> Option<&Arc<AppFonts>> {
        self.snapshot.fonts.as_ref()
    }

    /// The font files of the document folder's `fonts/` the last build that succeeded was
    /// measured with.
    #[must_use]
    pub fn folder_faces(&self) -> &[FolderFace] {
        &self.snapshot.folder_faces
    }

    /// The fonts the document shown supplies that gave nothing to measure with, and why.
    #[must_use]
    pub fn unread_faces(&self) -> &[UnreadFace] {
        &self.snapshot.unread_faces
    }

    /// Why the files do not build; `None` when the document shown is theirs.
    #[must_use]
    pub fn problem(&self) -> Option<&Message> {
        self.snapshot.problem.as_ref()
    }

    /// The errors of the files that do not build, as the page area lists them.
    #[must_use]
    pub fn errors(&self) -> &[BuildError] {
        &self.errors
    }

    /// Where the builds stand.
    #[must_use]
    pub fn build(&self) -> BuildState {
        self.snapshot.build
    }

    /// The program holding the document folder's write lock.
    #[must_use]
    pub fn writer(&self) -> Option<&Holder> {
        self.snapshot.writer.as_ref()
    }

    /// Where the document is read from.
    #[must_use]
    pub fn source(&self) -> SourceState {
        self.snapshot.source
    }

    /// The pages whose drawing changed since the snapshot before, taken.
    pub fn take_drawn_changes(&mut self) -> PartChanges {
        mem::take(&mut self.snapshot.drawn_changes)
    }
}
