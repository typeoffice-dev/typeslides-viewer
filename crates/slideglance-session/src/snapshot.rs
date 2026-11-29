//! What a screen draws of a session's build, held apart from the session: the deck of the last
//! build that succeeded and what the screens read of the session beside it. A window whose
//! session lives on another thread ([`crate::SessionThread`]) holds the snapshots it is sent;
//! one whose session it owns takes a snapshot after each build ([`Snapshot::take`]).
//!
//! Bound: the deck, the sites where its elements were written, the package's slide names, the
//! font set, the font files and the slide key index are shared, not copied (the session makes
//! the font files again only when a font file of the deck changed, [`Session::font_files`], and
//! the index only when the slide count or a key at an index changed, [`Session::slide_keys`]); the unread fonts are one
//! entry per font part or file the deck supplies; the variant settings shared; the placed
//! problems one entry per diagnostic of a build that failed; the changes one entry per slide
//! the builds since the snapshot before changed. Nothing else in a snapshot grows with the
//! number of slides or with the module sources.

use std::any::{Any, type_name};
use std::sync::{Arc, LazyLock};

use slideglance_doc::{DeckModel, SlideKeys, VariantSelection};
use slideglance_font::AppFonts;
use slideglance_model::deck::Deck;
use typecore_doc::DocError;
use typecore_doc::PlacedDiagnostic;
use typecore_doc::{FolderFace, UnreadFace};
use typecore_model::linked::LinkedSource;
use typecore_registry::part::PartChanges;
use typecore_registry::sites::Sites;
use typecore_registry::variants::VariantChoices;

use crate::Session;
use crate::event::ForeignProduct;
use crate::session::PackageNames;
use typecore_session::FontFiles;
use typecore_session::Holder;
use typecore_session::{BuildState, SourceState};

/// What a window draws of one build: the deck of the last build that succeeded and what the
/// screens read of the session beside it, its problems as the window says them (`P`).
#[derive(Clone)]
pub struct Snapshot<P> {
    /// Where the elements of the last build that succeeded were written: what
    /// `slideglance_doc::locate` reads beside the deck to name an element.
    pub sites: Option<Arc<Sites>>,
    /// The deck's own font files as the last build that succeeded read them: what its text is
    /// drawn through beside its embedded faces and the app font set ([`Session::font_files`]).
    pub font_files: Arc<FontFiles>,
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
    /// The slides whose drawing changed since the snapshot before
    /// ([`Session::take_drawn_changes`]), for a canvas to draw again.
    pub drawn_changes: PartChanges,
    /// The slides whose applied values changed since the snapshot before
    /// ([`Session::take_changes`]), for a cache of values computed from them to drop.
    pub changes: PartChanges,
    /// The deck's document variants ([`Session::variants`]).
    pub variants: Arc<VariantChoices>,
    /// The document variant the deck was built in ([`Session::variant`]).
    pub variant: VariantSelection,
    /// What the product adds to a snapshot (a presentation's: [`SlidesSnapshot`]), read with
    /// [`Snapshot::slides`].
    pub product: Option<Arc<dyn Any + Send + Sync>>,
}

/// What a presentation adds to a snapshot: its PPTX package.
#[derive(Debug, Clone, Default)]
pub struct SlidesSnapshot {
    /// What names the slides of the PPTX package viewed, as a locator names them; `None` for a
    /// deck folder.
    pub package: Option<Arc<PackageNames>>,
    /// Whether the session holds a PPTX package read from memory ([`Session::holds_package`]).
    pub holds_package: bool,
    /// Whether a change waits to be written into that package ([`Session::package_changed`]).
    pub package_changed: bool,
    /// The deck of the last build that succeeded, `None` while none has.
    pub deck: Option<Arc<Deck>>,
    /// The slides of the deck by key ([`Session::slide_keys`]), shared until a build changes
    /// the slide count or the key or slide layout at an index.
    pub slide_keys: Arc<SlideKeys>,
}

impl<P> Snapshot<P> {
    /// The deck of the last build that succeeded, `None` while none has or when another
    /// product made the snapshot.
    pub fn deck(&self) -> Option<&Arc<Deck>> {
        slides_of(self.product.as_deref())
            .ok()
            .flatten()?
            .deck
            .as_ref()
    }

    /// The slides of the deck by key ([`Session::slide_keys`]); none for a snapshot another
    /// product made.
    pub fn slide_keys(&self) -> &Arc<SlideKeys> {
        slide_keys_of(self.product.as_deref())
    }

    /// What the presentation added to the snapshot; `None` when no product added anything, and
    /// refused when another product did.
    pub fn slides(&self) -> Result<Option<&SlidesSnapshot>, ForeignProduct> {
        slides_of(self.product.as_deref())
    }

    /// What `session` holds now, its changes taken, its problems said by `describe`. Costs
    /// nothing that grows with the deck: what it holds of the build is shared, and the changes
    /// are the slides the builds since the snapshot before changed.
    pub fn take(session: &mut Session, describe: fn(&DocError) -> P) -> Self {
        let drawn_changes = session.take_drawn_changes();
        let changes = session.take_changes();
        let state = session.state();
        let (build, writer, source) = (state.build, state.writer.cloned(), state.source);
        let model = session.built().map(DeckModel::of);
        Snapshot {
            sites: session.built().map(|b| Arc::clone(&b.sites)),
            font_files: Arc::clone(session.font_files()),
            fonts: session.fonts().cloned(),
            linked: session.linked().cloned(),
            unread_faces: model
                .map(|m| m.layout.unread_faces.clone())
                .unwrap_or_default(),
            folder_faces: model
                .map(|m| m.layout.folder_faces.clone())
                .unwrap_or_default(),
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
            product: Some(slides_part(session)),
        }
    }
}

/// The presentation's part of a snapshot of `session`. Made apart from [`Snapshot::take`],
/// which is generic over the problem type, so the part's `Send + Sync` is proved here once.
fn slides_part(session: &Session) -> Arc<dyn Any + Send + Sync> {
    let model = session.built().map(DeckModel::of);
    Arc::new(SlidesSnapshot {
        package: session.package().cloned(),
        holds_package: session.holds_package(),
        package_changed: session.package_changed(),
        deck: model.map(|m| Arc::clone(&m.deck)),
        slide_keys: Arc::clone(session.slide_keys()),
    })
}

/// The presentation's part of a snapshot's `product`; refused when another product made it.
fn slides_of(
    product: Option<&(dyn Any + Send + Sync)>,
) -> Result<Option<&SlidesSnapshot>, ForeignProduct> {
    match product {
        None => Ok(None),
        Some(product) => product
            .downcast_ref::<SlidesSnapshot>()
            .map(Some)
            .ok_or(ForeignProduct {
                expected: type_name::<SlidesSnapshot>(),
            }),
    }
}

/// The slides by key of a snapshot's `product`; none for another product's.
fn slide_keys_of(product: Option<&(dyn Any + Send + Sync)>) -> &Arc<SlideKeys> {
    static NONE: LazyLock<Arc<SlideKeys>> = LazyLock::new(Arc::default);
    slides_of(product)
        .ok()
        .flatten()
        .map_or(&NONE, |slides| &slides.slide_keys)
}

#[cfg(test)]
mod tests {
    use std::any::type_name;
    use std::sync::Arc;

    use typecore_session::{BuildState, SourceState};

    use super::*;

    fn snapshot(product: Option<Arc<dyn Any + Send + Sync>>) -> Snapshot<()> {
        Snapshot {
            sites: None,
            font_files: FontFiles::none(),
            fonts: None,
            linked: None,
            unread_faces: Vec::new(),
            folder_faces: Vec::new(),
            problem: None,
            placed: Vec::new(),
            reimport: None,
            build: BuildState::Stale,
            writer: None,
            source: SourceState::Followed,
            drawn_changes: PartChanges::default(),
            changes: PartChanges::default(),
            variants: Arc::default(),
            variant: VariantSelection::default(),
            product,
        }
    }

    #[test]
    fn a_presentation_reads_its_own_part_and_is_refused_another_products() {
        let own = snapshot(Some(Arc::new(SlidesSnapshot {
            holds_package: true,
            ..SlidesSnapshot::default()
        })));
        assert!(own.slides().unwrap().unwrap().holds_package);
        assert!(snapshot(None).slides().unwrap().is_none());
        let foreign = snapshot(Some(Arc::new("another product's part")));
        assert_eq!(
            foreign.slides().unwrap_err(),
            ForeignProduct {
                expected: type_name::<SlidesSnapshot>()
            }
        );
    }
}
