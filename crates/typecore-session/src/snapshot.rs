//! What a screen draws of a session's build, held apart from the session: the document of the last
//! build that succeeded and what the screens read of the session beside it. A window whose
//! session lives on another thread ([`crate::SessionThread`]) holds the snapshots it is sent;
//! one whose session it owns takes a snapshot after each build ([`Snapshot::take`]).
//!
//! Bound: the document, the sites where its elements were written, the package's part names, the
//! font set, the font files and the part key index are shared, not copied (the session makes
//! the font files again only when a font file of the document changed, [`Session::font_files`], and
//! the index only when the part count or a key at an index changed, the product's part index); the unread fonts are one
//! entry per font part or file the document supplies; the variant settings shared; the placed
//! problems one entry per diagnostic of a build that failed; the changes one entry per part
//! the builds since the snapshot before changed. Nothing else in a snapshot grows with the
//! number of parts or with the module sources.

use std::any::Any;
use std::sync::Arc;

use slideglance_font::AppFonts;
use typecore_doc::DocError;
use typecore_doc::PlacedDiagnostic;
use typecore_doc::{FolderFace, UnreadFace};
use typecore_model::linked::LinkedSource;
use typecore_registry::part::PartChanges;
use typecore_registry::sites::Sites;
use typecore_registry::variants::VariantChoices;
use typecore_registry::variants::VariantSelection;

use crate::FontFiles;
use crate::Holder;
use crate::Session;
use crate::{BuildState, SourceState};

/// What a window draws of one build: the document of the last build that succeeded and what the
/// screens read of the session beside it, its problems as the window says them (`P`).
#[derive(Clone)]
pub struct Snapshot<P> {
    /// Where the elements of the last build that succeeded were written: what
    /// `slideglance_doc::locate` reads beside the document to name an element.
    pub sites: Option<Arc<Sites>>,
    /// The document's own font files as the last build that succeeded read them: what its text is
    /// drawn through beside its embedded faces and the app font set ([`Session::font_files`]).
    pub font_files: Arc<FontFiles>,
    /// The app font set the document is measured in.
    pub fonts: Option<Arc<AppFonts>>,
    /// Where the document's linked pictures are read from ([`Session::linked`]).
    pub linked: Option<Arc<dyn LinkedSource>>,
    /// The fonts the document of the last build supplies, embedded or in its `fonts/` folder, that
    /// gave nothing to measure with, and why.
    pub unread_faces: Vec<UnreadFace>,
    /// The font files of the document folder's `fonts/` the document of the last build was measured with.
    pub folder_faces: Vec<FolderFace>,
    /// Why the files do not build; `None` when the document is theirs.
    pub problem: Option<P>,
    /// The diagnostics of the problem, each where it stands ([`Session::placed_problems`]).
    pub placed: Vec<PlacedDiagnostic>,
    /// Why the package file could not be imported again when it last changed.
    pub reimport: Option<P>,
    /// Where the builds stand.
    pub build: BuildState,
    /// The program holding the document folder's write lock.
    pub writer: Option<Holder>,
    /// Where the document is read from.
    pub source: SourceState,
    /// The parts whose drawing changed since the snapshot before
    /// ([`Session::take_drawn_changes`]), for a canvas to draw again.
    pub drawn_changes: PartChanges,
    /// The parts whose applied values changed since the snapshot before
    /// ([`Session::take_changes`]), for a cache of values computed from them to drop.
    pub changes: PartChanges,
    /// The document's variants ([`Session::variants`]).
    pub variants: Arc<VariantChoices>,
    /// The document variant the document was built in ([`Session::variant`]).
    pub variant: VariantSelection,
    /// What the product adds to a snapshot (a document's: [`SlidesSnapshot`]), read with
    /// [`Snapshot::slides`].
    pub product: Option<Arc<dyn Any + Send + Sync>>,
}

impl<P> Snapshot<P> {
    /// What `session` holds now, its changes taken, its problems said by `describe`. Costs
    /// nothing that grows with the document: what it holds of the build is shared, and the changes
    /// are the parts the builds since the snapshot before changed.
    pub fn take(session: &mut Session, describe: fn(&DocError) -> P) -> Self {
        let drawn_changes = session.take_drawn_changes();
        let changes = session.take_changes();
        let state = session.state();
        let (build, writer, source) = (state.build, state.writer.cloned(), state.source);
        let product = session.product();
        let (unread_faces, folder_faces) = session
            .built()
            .map(|built| product.faces(built))
            .unwrap_or_default();
        let part = product.snapshot_part(session);
        Snapshot {
            sites: session.built().map(|b| Arc::clone(&b.sites)),
            font_files: Arc::clone(session.font_files()),
            fonts: session.fonts().cloned(),
            linked: session.linked().cloned(),
            unread_faces,
            folder_faces,
            problem: session.problem().map(describe),
            placed: session.placed_problems(),
            reimport: session.reimport_problem().map(describe),
            build,
            writer,
            source,
            drawn_changes,
            changes,
            variants: Arc::clone(session.variants()),
            variant: session.variant().clone(),
            product: part,
        }
    }
}
