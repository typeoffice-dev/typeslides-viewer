//! The build the viewer shows: a snapshot of the presentation's last build
//! ([`slideglance_session::Snapshot`]), its problems said as the status line says them. The
//! screens read the presentation from it alone, whether the session that built it is the
//! viewer's own or lives on a thread of its own (the desktop's, [`slideglance_session::SessionThread`]),
//! so a build running elsewhere never holds up a frame.
//!
//! Bound: one snapshot, replaced by the next build's.

use std::sync::Arc;

use slideglance_doc::UnreadFace;
use slideglance_font::AppFonts;
use slideglance_l10n::Message;
use slideglance_model::deck::Deck;
use slideglance_registry::Sites;
use slideglance_session::{PackageNames, PartChanges, Session, Snapshot, Sources};

use crate::reason;

/// What the viewer shows of a presentation's build.
pub struct Shown {
    snapshot: Snapshot<Message>,
    built: Option<ShownBuilt>,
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
        Shown { snapshot, built }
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

    /// The presentation's files as they were built.
    #[must_use]
    pub fn files(&self) -> &Sources {
        &self.snapshot.files
    }

    /// The app font set the presentation is measured in.
    #[must_use]
    pub fn fonts(&self) -> Option<&Arc<AppFonts>> {
        self.snapshot.fonts.as_ref()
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

    /// The slides whose drawing changed since the snapshot before, taken.
    pub fn take_drawn_changes(&mut self) -> PartChanges {
        std::mem::take(&mut self.snapshot.drawn_changes)
    }
}
