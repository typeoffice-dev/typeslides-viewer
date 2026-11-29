//! The presentation as the product of a session ([`SlidesProduct`]): its memoized build, its
//! authoring queries, the folder it keeps beside a deck, and how a build's changed slides are
//! read against the build before it.

use std::any::Any;
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;

use slideglance_doc::{
    CONFIG, DeckError, DeckModel, Fresh, Memo as DeckMemo, PRESENTATION_VARIANTS, SlideKeys,
    SlidesMemo, changes_between_counting, deck_config, drawn_changes_between,
};
use slideglance_lang::SLIDES_LANG;
use slideglance_pptx::PptxError;
use typecore_doc::variants::variant_settings;
use typecore_doc::{Built, Changed, DocError, FolderFace, Memo, Sources, UnreadFace};
use typecore_lang::ProductLang;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{CryptoError, ReadLimits, Unlocking};
use typecore_registry::part::PartChanges;
use typecore_registry::variants::VariantChoices;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Waker;
use typecore_session::{DocumentFolder, PackageImport, Session, SessionProduct};

#[cfg(not(target_arch = "wasm32"))]
use crate::SlidesEvent;
#[cfg(not(target_arch = "wasm32"))]
use crate::slides::ink::InkOps;
use crate::slides_snapshot::slides_part;

use crate::PRESENTATION_FOLDER;
use crate::slides::{SlidesState, import_pptx};

/// Each slide's identifier in an imported package's slide list, by the slide's key.
pub(crate) struct SlideIds(pub(crate) BTreeMap<String, u32>);

/// The presentation's part of a session.
pub struct SlidesProduct;

/// The presentation as a session's product.
pub(crate) fn slides_product() -> Arc<dyn SessionProduct> {
    Arc::new(SlidesProduct)
}

impl SlidesProduct {
    /// The presentation's step of `memo`, which every memo the presentation makes holds.
    fn slides_memo(memo: &Memo) -> &SlidesMemo {
        memo.part_memo::<SlidesMemo>()
            .expect("a presentation's memo keeps the presentation's step")
    }
}

impl SessionProduct for SlidesProduct {
    fn new_memo(&self) -> Memo {
        DeckMemo::default().into_core()
    }

    fn lang(&self) -> &'static dyn ProductLang {
        &SLIDES_LANG
    }

    fn folder(&self) -> &'static DocumentFolder {
        &PRESENTATION_FOLDER
    }

    fn entry(&self) -> &'static str {
        slideglance_doc::ENTRY
    }

    fn reads_config(&self, changed: &Changed) -> bool {
        match changed {
            Changed::All => true,
            Changed::Files(paths) => paths.contains(CONFIG),
        }
    }

    fn variant_choices(&self, files: &Sources) -> VariantChoices {
        deck_config(files)
            .ok()
            .and_then(|config| {
                variant_settings(files, &PRESENTATION_VARIANTS, config.variants.as_ref())
                    .ok()
                    .map(|settings| settings.choices())
            })
            .unwrap_or_default()
    }

    fn part_count(&self, built: &Built) -> usize {
        DeckModel::of(built).deck.slides.len()
    }

    fn same_build(&self, shown: &Built, kept: &Built) -> bool {
        Arc::ptr_eq(&DeckModel::of(shown).deck, &DeckModel::of(kept).deck)
    }

    fn new_state(&self) -> Box<dyn Any + Send> {
        Box::new(SlidesState::default())
    }

    fn take_built(
        &self,
        state: &mut (dyn Any + Send),
        old: Option<&Built>,
        new: &Built,
        fresh: Option<&[usize]>,
    ) -> (PartChanges, PartChanges) {
        let Some(state) = state.downcast_mut::<SlidesState>() else {
            return (PartChanges::everything(), PartChanges::everything());
        };
        let deck_model = DeckModel::of(new);
        let keys = match (fresh, old) {
            (Some(fresh), Some(_)) => SlideKeys::after(&state.slide_keys, &deck_model.deck, fresh),
            _ => Arc::new(SlideKeys::of(&deck_model.deck)),
        };
        let changes = match (old, fresh) {
            (Some(old), Some(fresh))
                if !state.slide_keys.has_shared_keys() && !keys.has_shared_keys() =>
            {
                let read = Fresh {
                    old,
                    new,
                    fresh,
                    old_keys: &state.slide_keys,
                    new_keys: &keys,
                };
                let applied = read.between(&mut state.change_work);
                let drawn = read.drawn_between(&applied, &mut state.change_work);
                (applied, drawn)
            }
            (Some(old), _) => {
                let (applied, compared) = changes_between_counting(old, new);
                let drawn = drawn_changes_between(old, new, &applied);
                state.change_work.whole_walks += 1;
                state.change_work.slides_read += deck_model.deck.slides.len() as u64;
                state.change_work.slides_compared += compared as u64;
                (applied, drawn)
            }
            (None, _) => (PartChanges::everything(), PartChanges::everything()),
        };
        state.slide_keys = keys;
        changes
    }

    fn fresh_parts<'m>(&self, memo: &'m Memo) -> &'m [usize] {
        Self::slides_memo(memo).fresh_slides()
    }

    fn import_package(
        &self,
        origin: PackageOrigin,
        limits: &ReadLimits,
        unlocking: &Unlocking,
    ) -> Result<PackageImport, DocError> {
        let (files, slide_ids) = import_pptx(origin, limits, unlocking)?;
        Ok(PackageImport {
            files,
            product: Box::new(SlideIds(slide_ids)),
        })
    }

    fn take_import(&self, state: &mut (dyn Any + Send), import: Box<dyn Any + Send>) {
        let (Some(state), Ok(ids)) = (
            state.downcast_mut::<SlidesState>(),
            import.downcast::<SlideIds>(),
        ) else {
            return;
        };
        state.forget_names();
        if let Some(names) = &mut state.package
            && names.slide_ids != ids.0
        {
            Arc::make_mut(names).slide_ids = ids.0;
        }
    }

    fn integrity_failed(&self) -> DocError {
        DocError::from(DeckError::Read(PptxError::Encryption(
            CryptoError::Integrity,
        )))
    }

    fn faces(&self, built: &Built) -> (Vec<UnreadFace>, Vec<FolderFace>) {
        let layout = &DeckModel::of(built).layout;
        (layout.unread_faces.clone(), layout.folder_faces.clone())
    }

    fn snapshot_part(&self, session: &Session) -> Option<Arc<dyn Any + Send + Sync>> {
        Some(slides_part(session))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn before_reimport(&self, session: &mut Session) {
        // The file is imported as the ink written later makes it.
        session.wait_for_ink_writes();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn thread_started(&self, session: &mut Session, woke: Waker) {
        session.write_ink_in_background(woke);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn settle(&self, session: &mut Session) {
        session.settle_ink_writes();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn pending_writes(&self, session: &Session) -> usize {
        session.unwritten_ink()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn reports(&self, session: &mut Session) -> Vec<(Box<dyn Any + Send>, bool)> {
        let mut reports: Vec<(Box<dyn Any + Send>, bool)> = Vec::new();
        if let Some(lost) = session.take_ink_lost() {
            reports.push((
                Box::new(SlidesEvent::InkUnsaved {
                    from: lost.from,
                    reason: lost.reason,
                }),
                true,
            ));
        }
        if session.take_ink_signature_dropped() {
            reports.push((Box::new(SlidesEvent::InkSignatureDropped), false));
        }
        reports
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn integrity_refused(&self, problem: &DocError) -> bool {
        matches!(
            problem.product::<DeckError>(),
            Some(DeckError::Read(PptxError::Encryption(
                CryptoError::Integrity
            )))
        )
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn unverified(&self, file: PathBuf, unlocking: Unlocking) -> Box<dyn Any + Send> {
        Box::new(SlidesEvent::Unverified { file, unlocking })
    }
}

/// The presentation's state of a session, read by the presentation's own operations.
pub(crate) trait SlidesOf {
    fn slides(&self) -> &SlidesState;
    fn slides_mut(&mut self) -> &mut SlidesState;
}

impl SlidesOf for Session {
    fn slides(&self) -> &SlidesState {
        self.product_state::<SlidesState>()
            .expect("a presentation's session keeps the presentation's state")
    }

    fn slides_mut(&mut self) -> &mut SlidesState {
        self.product_state_mut::<SlidesState>()
            .expect("a presentation's session keeps the presentation's state")
    }
}
