//! The build the viewer shows: a snapshot of the presentation's last build
//! ([`slideglance_session::Snapshot`]), its problems said as the status line says them. The
//! screens read the presentation from it alone, whether the session that built it is the
//! viewer's own or lives on a thread of its own (the desktop's, [`slideglance_session::SessionThread`]),
//! so a build running elsewhere never holds up a frame.
//!
//! Bound: one snapshot and the errors of its build, replaced by the next build's.

use std::sync::Arc;

use slideglance_doc::{FolderFace, UnreadFace, VariantSelection, VariantSettings};
use slideglance_font::AppFonts;
use slideglance_l10n::Message;
use slideglance_model::deck::Deck;
use slideglance_model::linked::LinkedSource;
use slideglance_registry::Sites;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::SourceState;
use slideglance_session::{
    BuildState, FontFiles, Holder, PackageNames, PartChanges, Session, Snapshot,
};

use crate::build_state::{BuildError, build_errors};
use crate::reason;

/// What the viewer shows of a presentation's build.
pub struct Shown {
    snapshot: Snapshot<Message>,
    built: Option<ShownBuilt>,
    /// The errors the slide area lists while the files do not build.
    errors: Vec<BuildError>,
}

/// The last build that succeeded: its deck, shared with the snapshot.
pub struct ShownBuilt {
    pub deck: Arc<Deck>,
}

impl Shown {
    /// What `snapshot` holds.
    #[must_use]
    pub fn new(snapshot: Snapshot<Message>) -> Self {
        let built = snapshot.deck.clone().map(|deck| ShownBuilt { deck });
        let errors = build_errors(&snapshot.placed);
        Shown {
            snapshot,
            built,
            errors,
        }
    }

    /// What `session` holds now, its drawn changes taken.
    #[must_use]
    pub fn of(session: &mut Session) -> Self {
        Shown::new(Snapshot::take(session, reason::doc_error))
    }

    /// The last build that succeeded.
    #[must_use]
    pub fn built(&self) -> Option<&ShownBuilt> {
        self.built.as_ref()
    }

    /// Where the elements of the last build were written, to name one
    /// (`slideglance_doc::locate`).
    #[must_use]
    pub fn sites(&self) -> Option<&Arc<Sites>> {
        self.snapshot.sites.as_ref()
    }

    /// What names the slides of the PPTX package shown; `None` for a deck folder.
    #[must_use]
    pub fn package(&self) -> Option<&PackageNames> {
        self.snapshot.package.as_deref()
    }

    /// The presentation's document variants; none for one without them.
    #[must_use]
    pub fn variants(&self) -> &VariantSettings {
        &self.snapshot.variants
    }

    /// The document variant the presentation was built in.
    #[must_use]
    pub fn variant(&self) -> &VariantSelection {
        &self.snapshot.variant
    }

    /// The presentation's own font files as its last build read them.
    #[must_use]
    pub fn font_files(&self) -> &Arc<FontFiles> {
        &self.snapshot.font_files
    }

    /// Where the presentation's linked pictures are read from.
    #[must_use]
    pub fn linked(&self) -> Option<&Arc<dyn LinkedSource>> {
        self.snapshot.linked.as_ref()
    }

    /// The app font set the presentation is measured in.
    #[must_use]
    pub fn fonts(&self) -> Option<&Arc<AppFonts>> {
        self.snapshot.fonts.as_ref()
    }

    /// The font files of the deck folder's `fonts/` the last build that succeeded was measured
    /// with.
    #[must_use]
    pub fn folder_faces(&self) -> &[FolderFace] {
        &self.snapshot.folder_faces
    }

    /// The fonts the deck shown supplies that gave nothing to measure with, and why.
    #[must_use]
    pub fn unread_faces(&self) -> &[UnreadFace] {
        &self.snapshot.unread_faces
    }

    /// Why the files do not build; `None` when the deck shown is theirs.
    #[must_use]
    pub fn problem(&self) -> Option<&Message> {
        self.snapshot.problem.as_ref()
    }

    /// The errors of the files that do not build, as the slide area lists them.
    #[must_use]
    pub fn errors(&self) -> &[BuildError] {
        &self.errors
    }

    /// Where the builds stand.
    #[must_use]
    pub fn build(&self) -> BuildState {
        self.snapshot.build
    }

    /// The program holding the presentation folder's write lock.
    #[must_use]
    pub fn writer(&self) -> Option<&Holder> {
        self.snapshot.writer.as_ref()
    }

    /// Where the presentation is read from.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn source(&self) -> SourceState {
        self.snapshot.source
    }

    /// The slides whose drawing changed since the snapshot before, taken.
    pub fn take_drawn_changes(&mut self) -> PartChanges {
        std::mem::take(&mut self.snapshot.drawn_changes)
    }
}
