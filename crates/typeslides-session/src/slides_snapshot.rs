//! The presentation's part of a session's snapshot ([`SlidesSnapshot`]): the deck of the last
//! build that succeeded, its slides by key and the PPTX package viewed, read through
//! [`SlidesSnapshotOf`].

use std::any::{Any, type_name};
use std::sync::{Arc, LazyLock};

use typecore_doc::DocumentModel;
use typecore_session::{ForeignProduct, Session, Snapshot};
use typeslides_doc::{DeckModel, SlideKeys};
use typeslides_model::deck::Deck;

use crate::SlidesSession;
use crate::slides::PackageNames;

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
    /// The model of that build as the build holds it, shared with it: the deck with what its
    /// layout found, its comments' sites and its tally ([`SlidesSnapshotOf::model`]).
    pub model: Option<Arc<dyn DocumentModel>>,
    /// The slides of the deck by key ([`Session::slide_keys`]), shared until a build changes
    /// the slide count or the key or slide layout at an index.
    pub slide_keys: Arc<SlideKeys>,
}

/// What a presentation reads of a snapshot: its own part ([`SlidesSnapshot`]).
pub trait SlidesSnapshotOf {
    /// The deck of the last build that succeeded, `None` while none has or when another
    /// product made the snapshot.
    fn deck(&self) -> Option<&Arc<Deck>>;

    /// The deck's model of the last build that succeeded (the deck, what its layout found,
    /// where its comments were written, its tally), `None` while none has or when another
    /// product made the snapshot.
    fn model(&self) -> Option<&DeckModel>;

    /// The slides of the deck by key ([`Session::slide_keys`]); none for a snapshot another
    /// product made.
    fn slide_keys(&self) -> &Arc<SlideKeys>;

    /// What the presentation added to the snapshot; `None` when no product added anything, and
    /// refused when another product did.
    fn slides(&self) -> Result<Option<&SlidesSnapshot>, ForeignProduct>;
}

impl<P> SlidesSnapshotOf for Snapshot<P> {
    /// The deck of the last build that succeeded, `None` while none has or when another
    /// product made the snapshot.
    fn deck(&self) -> Option<&Arc<Deck>> {
        slides_of(self.product.as_deref())
            .ok()
            .flatten()?
            .deck
            .as_ref()
    }

    /// The deck's model of the last build that succeeded, `None` while none has or when
    /// another product made the snapshot.
    fn model(&self) -> Option<&DeckModel> {
        slides_of(self.product.as_deref())
            .ok()
            .flatten()?
            .model
            .as_deref()?
            .as_any()
            .downcast_ref()
    }

    /// The slides of the deck by key ([`Session::slide_keys`]); none for a snapshot another
    /// product made.
    fn slide_keys(&self) -> &Arc<SlideKeys> {
        slide_keys_of(self.product.as_deref())
    }

    /// What the presentation added to the snapshot; `None` when no product added anything, and
    /// refused when another product did.
    fn slides(&self) -> Result<Option<&SlidesSnapshot>, ForeignProduct> {
        slides_of(self.product.as_deref())
    }
}

/// The presentation's part of a snapshot of `session`. Made apart from [`Snapshot::take`],
/// which is generic over the problem type, so the part's `Send + Sync` is proved here once.
pub(crate) fn slides_part(session: &Session) -> Arc<dyn Any + Send + Sync> {
    let model = session.built().map(DeckModel::of);
    Arc::new(SlidesSnapshot {
        package: session.package().cloned(),
        holds_package: session.holds_package(),
        package_changed: session.package_changed(),
        deck: model.map(|m| Arc::clone(&m.deck)),
        model: session.built().map(|built| Arc::clone(&built.model)),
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

    use typecore_registry::part::PartChanges;
    use typecore_registry::variants::VariantSelection;
    use typecore_session::{BuildState, FilesMark, FontFiles, HistoryMark, SourceState};

    use super::*;

    fn snapshot(product: Option<Arc<dyn Any + Send + Sync>>) -> Snapshot<()> {
        Snapshot {
            build_number: 0,
            history: HistoryMark::default(),
            viewing: true,
            files: FilesMark::default(),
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
