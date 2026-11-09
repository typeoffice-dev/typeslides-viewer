//! What a screen draws of a session's build, held apart from the session: the deck of the last
//! build that succeeded and what the screens read of the session beside it. A window whose
//! session lives on another thread ([`crate::SessionThread`]) holds the snapshots it is sent;
//! one whose session it owns takes a snapshot after each build ([`Snapshot::take`]).
//!
//! Bound: the deck, the sites where its elements were written, the package's slide names and the
//! font set are shared, not copied; the files are a
//! clone of the module sources and of the other files' shared store; the unread fonts are one
//! entry per font part or file the deck supplies; the variant settings shared; the placed problems one entry per diagnostic
//! of a build that failed.

use std::sync::Arc;

use slideglance_doc::{
    DocError, FolderFace, PlacedDiagnostic, Sources, UnreadFace, VariantSelection, VariantSettings,
};
use slideglance_font::AppFonts;
use slideglance_model::deck::Deck;
use slideglance_model::linked::LinkedSource;
use slideglance_registry::Sites;

use crate::Session;
use crate::cache::PartChanges;
use crate::lock::Holder;
use crate::session::PackageNames;
use crate::state::{BuildState, SourceState};

/// What a window draws of one build: the deck of the last build that succeeded and what the
/// screens read of the session beside it, its problems as the window says them (`P`).
#[derive(Clone)]
pub struct Snapshot<P> {
    /// The deck of the last build that succeeded, `None` while none has.
    pub deck: Option<Arc<Deck>>,
    /// Where the elements of the last build that succeeded were written: what
    /// `slideglance_doc::locate` reads beside the deck to name an element.
    pub sites: Option<Arc<Sites>>,
    /// What names the slides of the PPTX package viewed, as a locator names them; `None` for a
    /// deck folder.
    pub package: Option<Arc<PackageNames>>,
    /// The deck's files as they were built.
    pub files: Sources,
    /// The app font set the deck is measured in.
    pub fonts: Option<Arc<AppFonts>>,
    /// Where the deck's linked pictures are read from ([`Session::linked`]).
    pub linked: Option<Arc<dyn LinkedSource>>,
    /// The fonts the deck of the last build supplies, embedded or in its `fonts/` folder, that
    /// gave nothing to measure with, and why.
    pub unread_faces: Vec<UnreadFace>,
    /// The font files of the deck folder's `fonts/` the deck of the last build was measured with.
    pub folder_faces: Vec<FolderFace>,
    /// Why the files do not build; `None` when the deck is theirs.
    pub problem: Option<P>,
    /// The diagnostics of the problem, each where it stands ([`Session::placed_problems`]).
    pub placed: Vec<PlacedDiagnostic>,
    /// Why the PPTX file could not be imported again when it last changed.
    pub reimport: Option<P>,
    /// Where the builds stand.
    pub build: BuildState,
    /// The program holding the deck folder's write lock.
    pub writer: Option<Holder>,
    /// Where the deck is read from.
    pub source: SourceState,
    /// The slides whose drawing changed since the snapshot before.
    pub drawn_changes: PartChanges,
    /// The deck's document variants ([`Session::variants`]).
    pub variants: Arc<VariantSettings>,
    /// The document variant the deck was built in ([`Session::variant`]).
    pub variant: VariantSelection,
}

impl<P> Snapshot<P> {
    /// What `session` holds now, its drawn changes taken, its problems said by `describe`.
    pub fn take(session: &mut Session, describe: fn(&DocError) -> P) -> Self {
        let drawn_changes = session.take_drawn_changes();
        session.take_changes();
        let state = session.state();
        let (build, writer, source) = (state.build, state.writer.cloned(), state.source);
        Snapshot {
            deck: session.built().map(|b| Arc::clone(&b.deck)),
            sites: session.built().map(|b| Arc::clone(&b.sites)),
            package: session.package().cloned(),
            files: session.files().clone(),
            fonts: session.fonts().cloned(),
            linked: session.linked().cloned(),
            unread_faces: session
                .built()
                .map(|b| b.layout.unread_faces.clone())
                .unwrap_or_default(),
            folder_faces: session
                .built()
                .map(|b| b.layout.folder_faces.clone())
                .unwrap_or_default(),
            problem: session.problem().map(describe),
            placed: session.placed_problems(),
            reimport: session.reimport_problem().map(describe),
            build,
            writer,
            source,
            drawn_changes,
            variants: Arc::clone(session.variants()),
            variant: session.variant().clone(),
        }
    }
}
