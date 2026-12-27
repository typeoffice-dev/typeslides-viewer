//! The presentation's part of a session: its constructors, its PPTX package, its slides by key.

pub(crate) mod held;
pub(crate) mod hidden;
pub(crate) mod ink;
#[cfg(not(target_arch = "wasm32"))]
mod writer;

pub use ink::InkSaved;
#[cfg(not(target_arch = "wasm32"))]
pub use ink::{InkLost, UNWRITTEN_LIMIT};

use crate::product::SlidesOf;
use crate::product::slides_product;
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::Arc;
use typecore_session::Completion;
use typecore_session::Session;
use typecore_session::Use;
use typeslides_doc::ENTRY;

use typecore_doc::DocError;
use typecore_doc::{Files, Sources};
use typecore_font::AppFonts;
use typecore_model::assets::ASSET_BUDGET;
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_registry::BuildProgress;
use typeslides_doc::{
    ChangeWork, DeckModel, ImportForm, ImportOptions, SlideKeys, import_pptx_deferred,
};

use typeslides_pptx::{SavedAt, SlideId};

#[cfg(not(target_arch = "wasm32"))]
use crate::PRESENTATION_FOLDER;
use crate::SlidesError;
#[cfg(target_arch = "wasm32")]
use typecore_session::BrowserFolder;
use typecore_session::SessionError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::WriteLock;

use crate::product::SlideIds;

/// The time now on the app's clock, as a package states it; `None` when the clock states none.
pub type SaveClock = fn() -> Option<SavedAt>;

/// What the presentation keeps of a session.
#[derive(Default)]
pub(crate) struct SlidesState {
    /// The slides of the last build that succeeded by key ([`Session::slide_keys`]).
    pub(crate) slide_keys: Arc<SlideKeys>,
    /// What reading the builds' changes cost ([`Session::change_work`]).
    pub(crate) change_work: ChangeWork,
    /// What names the slides of the PPTX package the session views; `None` for a deck folder.
    pub(crate) package: Option<Arc<PackageNames>>,
    /// The PPTX package the session views from memory, with the changes it holds for it
    /// ([`Session::export_package`]).
    pub(crate) held: Option<held::Held>,
    /// The clock the app gave ([`Session::date_saves`]).
    pub(crate) clock: Option<SaveClock>,
    /// The ink edits written into a PPTX file in the background.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) inks: ink::InkWrites,
    /// The part names the PPTX file viewed holds once the ink edits answered are written,
    /// which an ink part added must not take; read from the file at the first edit, then kept
    /// by the edits, and read again after the file was imported again or an edit was rolled
    /// back.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) names: Option<BTreeSet<String>>,
}

impl SlidesState {
    /// The time a package written now says it was saved at; none without a clock.
    pub(crate) fn saved_at(&self) -> Option<SavedAt> {
        self.clock.and_then(|now| now())
    }

    /// Reads the part names of the PPTX file viewed again at the next ink edit.
    pub(crate) fn forget_names(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.names = None;
        }
    }
}

/// What a locator names a viewed package's slides by (`typeslides_doc::DeckOrigin::Package`):
/// the package's file name as the person has it, and each slide's identifier in its slide
/// list by the slide's key, from its last import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageNames {
    /// The file name alone, never a path; empty for a package read from memory and not named
    /// ([`Session::name_package`]).
    pub file: String,
    pub slide_ids: BTreeMap<String, u32>,
}

/// The slides of the package a session views, as the package itself names them.
pub(crate) trait PackageSlides {
    /// The identifiers in the package's slide list of the slides at `slides` (places in the
    /// deck shown), one for each; none for a session that views no package. The identifier is
    /// the one the slide was read with, so a change reaches that slide's part whatever order
    /// the deck shows the slides in.
    ///
    /// # Errors
    ///
    /// [`SlidesError::Unidentified`] for a slide the package gives no identifier of its own.
    fn package_slides(
        &self,
        slides: impl IntoIterator<Item = usize>,
    ) -> Result<Vec<SlideId>, SessionError>;
}

impl PackageSlides for Session {
    fn package_slides(
        &self,
        slides: impl IntoIterator<Item = usize>,
    ) -> Result<Vec<SlideId>, SessionError> {
        let Some(names) = &self.slides().package else {
            return Ok(Vec::new());
        };
        let built = self.built().ok_or(SessionError::Unbuilt)?;
        let shown = &DeckModel::of(built).deck.slides;
        slides
            .into_iter()
            .map(|at| {
                shown
                    .get(at)
                    .and_then(|slide| names.slide_ids.get(&slide.key))
                    .map(|&id| SlideId(id))
                    .ok_or_else(|| SlidesError::Unidentified(at).into())
            })
            .collect()
    }
}

/// The package of a PPTX read from memory, kept for [`Session::export_package`]; none for one
/// read from a file, which the session writes as it changes.
pub(super) fn held_of(
    origin: &PackageOrigin,
    limits: &ReadLimits,
    unlocking: &Unlocking,
) -> Option<held::Held> {
    match origin {
        PackageOrigin::Memory(bytes) => {
            Some(held::Held::new(bytes.clone(), *limits, unlocking.clone()))
        }
        #[cfg(not(target_arch = "wasm32"))]
        PackageOrigin::File(_) => None,
    }
}

/// Imports the PPTX package at `origin` in the literal form within `limits`, its binary files
/// left in the package ([`import_pptx_deferred`]) and released past [`ASSET_BUDGET`].
/// Returns the files with each slide's identifier in the package's slide list by its key.
pub(crate) fn import_pptx(
    origin: PackageOrigin,
    limits: &ReadLimits,
    unlocking: &Unlocking,
) -> Result<(Sources, BTreeMap<String, u32>), DocError> {
    let options = ImportOptions {
        form: ImportForm::Literal,
        limits: *limits,
        unlocking: unlocking.clone(),
        ..ImportOptions::default()
    };
    let imported = import_pptx_deferred(origin, &options)?;
    let mut files = imported.files;
    files.set_budget(ASSET_BUDGET);
    Ok((files, imported.slide_ids))
}

/// The presentation's operations of this module on a session.
pub(crate) trait SlidesOps: Sized {
    fn from_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self;
    async fn view_files_stepping(
        files: Files,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Self;
    #[cfg(not(target_arch = "wasm32"))]
    fn open(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError>;
    #[cfg(not(target_arch = "wasm32"))]
    fn open_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError>;
    #[cfg(not(target_arch = "wasm32"))]
    fn view(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError>;
    #[cfg(not(target_arch = "wasm32"))]
    fn view_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError>;
    #[cfg(target_arch = "wasm32")]
    async fn open_browser(
        folder: BrowserFolder,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError>;
    fn view_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self;
    fn view_pptx(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
    ) -> Result<Self, DocError>;
    fn view_pptx_following(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError>;
    fn view_pptx_unlocked(
        origin: PackageOrigin,
        limits: &ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError>;
    async fn view_pptx_stepping(
        origin: PackageOrigin,
        limits: ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError>;
    async fn view_pptx_stepping_unlocked(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError>;
    fn package(&self) -> Option<&Arc<PackageNames>>;
    fn name_package(&mut self, file: &str);
    fn slide_keys(&self) -> &Arc<SlideKeys>;
    fn change_work(&self) -> ChangeWork;
    async fn view_pptx_preview_unlocked(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> Result<(Self, Option<Completion>), DocError>;
    async fn view_files_preview(
        files: Files,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> (Self, Option<Completion>);
}

impl SlidesOps for Session {
    fn from_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        Session::with_sources(
            slides_product(),
            Sources::from_files(files),
            entry,
            fonts,
            None,
            Use::Write,
        )
    }

    async fn view_files_stepping(
        files: Files,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Self {
        Session::with_sources_stepping(
            slides_product(),
            Sources::from_files(files),
            entry,
            fonts,
            progress,
            Use::View,
        )
        .await
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError> {
        Session::open_following(root, fonts, None)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        let lock = WriteLock::acquire(root, &PRESENTATION_FOLDER)?;
        Session::from_folder(slides_product(), root, fonts, Some(lock), progress)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn view(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError> {
        Session::view_following(root, fonts, None)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn view_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        Session::from_folder(slides_product(), root, fonts, None, progress)
    }

    #[cfg(target_arch = "wasm32")]
    async fn open_browser(
        folder: BrowserFolder,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        Session::open_browser_folder(slides_product(), folder, fonts, progress).await
    }

    fn view_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        Session::with_sources(
            slides_product(),
            Sources::from_files(files),
            entry,
            fonts,
            None,
            Use::View,
        )
    }

    fn view_pptx(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
    ) -> Result<Self, DocError> {
        Session::view_pptx_unlocked(origin, limits, &Unlocking::default(), fonts, None)
    }

    fn view_pptx_following(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        Session::view_pptx_unlocked(origin, limits, &Unlocking::default(), fonts, progress)
    }

    fn view_pptx_unlocked(
        origin: PackageOrigin,
        limits: &ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        let held = held_of(&origin, limits, unlocking);
        let file = match &origin {
            #[cfg(not(target_arch = "wasm32"))]
            PackageOrigin::File(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            PackageOrigin::Memory(_) => String::new(),
        };
        let (mut session, import) =
            Session::view_package(slides_product(), origin, limits, unlocking, fonts, progress)?;
        let slide_ids = import
            .downcast::<SlideIds>()
            .map(|ids| ids.0)
            .unwrap_or_default();
        session.slides_mut().held = held;
        session.slides_mut().package = Some(Arc::new(PackageNames { file, slide_ids }));
        Ok(session)
    }

    async fn view_pptx_stepping(
        origin: PackageOrigin,
        limits: ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        Session::view_pptx_stepping_unlocked(origin, limits, Unlocking::default(), fonts, progress)
            .await
    }

    async fn view_pptx_stepping_unlocked(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        let held = held_of(&origin, &limits, &unlocking);
        let (files, slide_ids) = import_pptx(origin, &limits, &unlocking)?;
        let mut session = Session::with_sources_stepping(
            slides_product(),
            files,
            ENTRY,
            fonts,
            progress,
            Use::View,
        )
        .await;
        session.slides_mut().held = held;
        session.slides_mut().package = Some(Arc::new(PackageNames {
            file: String::new(),
            slide_ids,
        }));
        Ok(session)
    }

    fn package(&self) -> Option<&Arc<PackageNames>> {
        self.slides().package.as_ref()
    }

    fn name_package(&mut self, file: &str) {
        if let Some(names) = &mut self.slides_mut().package {
            Arc::make_mut(names).file = file.to_string();
        }
    }

    fn slide_keys(&self) -> &Arc<SlideKeys> {
        &self.slides().slide_keys
    }

    fn change_work(&self) -> ChangeWork {
        self.slides().change_work
    }

    async fn view_pptx_preview_unlocked(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> Result<(Self, Option<Completion>), DocError> {
        let held = held_of(&origin, &limits, &unlocking);
        let (files, slide_ids) = import_pptx(origin, &limits, &unlocking)?;
        let (mut session, completion) = Session::with_sources_preview(
            slides_product(),
            files,
            ENTRY,
            fonts,
            progress,
            start,
            Use::View,
        )
        .await;
        session.slides_mut().held = held;
        session.slides_mut().package = Some(Arc::new(PackageNames {
            file: String::new(),
            slide_ids,
        }));
        Ok((session, completion))
    }

    async fn view_files_preview(
        files: Files,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> (Self, Option<Completion>) {
        Session::with_sources_preview(
            slides_product(),
            Sources::from_files(files),
            entry,
            fonts,
            progress,
            start,
            Use::View,
        )
        .await
    }
}
