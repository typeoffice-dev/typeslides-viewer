//! The presentation's part of a session: its constructors, its PPTX package, its slides by key.

use crate::product::SlidesOf;
use crate::product::slides_product;
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::Arc;

use slideglance_doc::{ChangeWork, ImportForm, ImportOptions, SlideKeys, import_pptx_deferred};
use slideglance_font::AppFonts;
use typecore_doc::DocError;
use typecore_doc::{Files, Sources};
use typecore_model::assets::ASSET_BUDGET;
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_registry::BuildProgress;

#[cfg(not(target_arch = "wasm32"))]
use crate::PRESENTATION_FOLDER;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::FolderWatch;
use typecore_session::SessionError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::WriteLock;
#[cfg(target_arch = "wasm32")]
use typecore_session::{BrowserFolder, BrowserLock, BrowserPlace};

#[cfg(not(target_arch = "wasm32"))]
use crate::SlidesProduct;
#[cfg(not(target_arch = "wasm32"))]
use crate::product::SlideIds;

use super::*;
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
    /// Reads the part names of the PPTX file viewed again at the next ink edit.
    pub(crate) fn forget_names(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.names = None;
        }
    }
}

/// What a locator names a viewed package's slides by (`slideglance_doc::DeckOrigin::Package`):
/// the package's file name as the person has it, and each slide's identifier in its slide
/// list by the slide's key, from its last import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageNames {
    /// The file name alone, never a path; empty for a package read from memory and not named
    /// ([`Session::name_package`]).
    pub file: String,
    pub slide_ids: BTreeMap<String, u32>,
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

impl Session {
    /// A session over files held in memory, with no folder to write to; built at once.
    pub fn from_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        Session::with_sources(
            slides_product(),
            Sources::from_files(files),
            entry,
            fonts,
            None,
            Use::Write,
        )
    }

    /// [`Session::view_files`] whose first build runs in steps and reports into `progress`
    /// ([`Session::with_sources_stepping`]): what the browser opens between its frames.
    pub async fn view_files_stepping(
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

    /// Opens the deck folder `root`: takes its write lock, watches it, reads its files and
    /// builds them. Refused with the holder named when another session holds the deck. The
    /// files that are not modules, and the builds made from them, are released past
    /// [`ASSET_BUDGET`] as they are read and after every build, and read again from the folder
    /// when they are loaded.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError> {
        Session::open_following(root, fonts, None)
    }

    /// [`Session::open`], its first build reporting its step and the slides it built into
    /// `progress`, which another thread reads ([`BuildState::of`]); the builds after it
    /// report nothing. The write lock is taken before anything is read, so a deck another
    /// session writes is refused at once.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        let lock = WriteLock::acquire(root, &PRESENTATION_FOLDER)?;
        Session::from_folder(slides_product(), root, fonts, Some(lock), progress)
    }

    /// Opens the deck folder `root` to view it: watches it, reads its files and builds them
    /// as [`Session::open`] does, but takes no write lock, so the session that writes the deck
    /// may hold it. Changes made from outside are taken as they are written; every change of
    /// its own is refused with [`SessionError::Viewing`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn view(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError> {
        Session::view_following(root, fonts, None)
    }

    /// [`Session::view`], its first build reporting its step and the slides it built into
    /// `progress`, which another thread reads ([`BuildState::of`]); the builds after it
    /// report nothing.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn view_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        let mut session = Session::from_folder(slides_product(), root, fonts, None, progress)?;
        session.read_writer();
        Ok(session)
    }

    /// Opens the deck folder `folder` in the browser to write it: takes the deck's Web Locks
    /// lock, reads every file of the folder and builds them in steps between frames, reporting
    /// into `progress` (viewer.md 「웹의 쓰기 세션」). Each change is noted for the host to write
    /// ([`Session::take_writes`]); a local folder's outside changes are read through
    /// [`Session::outside_poll`].
    ///
    /// # Errors
    ///
    /// [`SessionError::Locked`] when another tab of the browser writes the deck, naming it as
    /// far as its record does; [`SessionError::Browser`] when the folder cannot be read.
    #[cfg(target_arch = "wasm32")]
    pub async fn open_browser(
        folder: BrowserFolder,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        let lock = BrowserLock::take(&folder).await?;
        let files = folder.read_all().await?;
        let mut session = Session::with_sources_stepping(
            slides_product(),
            Sources::from_files(files),
            ENTRY,
            fonts,
            progress,
            Use::Write,
        )
        .await;
        session.browser = Some(BrowserPlace {
            folder,
            _lock: lock,
            unwritten: Default::default(),
        });
        Ok(session)
    }

    /// A session over files held in memory that only views them: every change is refused
    /// with [`SessionError::Viewing`].
    pub fn view_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        Session::with_sources(
            slides_product(),
            Sources::from_files(files),
            entry,
            fonts,
            None,
            Use::View,
        )
    }

    /// A session that only views the PPTX package at `origin`, imported in the literal form
    /// within `limits`; nothing is written. The package's pictures, media and other binary
    /// files stay in it ([`import_pptx_deferred`]): each is inflated from the package when it is
    /// first loaded, and released past [`ASSET_BUDGET`] after every build, to be inflated again
    /// when it is loaded again. A video no slide draws is never inflated.
    ///
    /// # Errors
    ///
    /// Why the package could not be imported: a package past one of `limits` names the limit
    /// and the part.
    ///
    /// A package read from a file ([`PackageOrigin::File`]) is watched: when the file changes,
    /// it is imported again and the deck built again through the fast path, which builds again
    /// the slides whose imported files changed ([`Session::poll`]). A file that cannot be
    /// watched is viewed as it was read.
    pub fn view_pptx(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
    ) -> Result<Self, DocError> {
        Session::view_pptx_unlocked(origin, limits, &Unlocking::default(), fonts, None)
    }

    /// [`Session::view_pptx`], its first build reporting into `progress` as
    /// [`Session::view_following`]'s does.
    pub fn view_pptx_following(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        Session::view_pptx_unlocked(origin, limits, &Unlocking::default(), fonts, progress)
    }

    /// [`Session::view_pptx_following`] of a package that may be encrypted with a password:
    /// `unlocking` decrypts it before it is imported. The password is used on import alone:
    /// the session keeps it with the watched file, so an import after the file changes opens
    /// it the same way, and an edit's build never reads it. `open_unverified` waives the
    /// integrity check for the bytes the file has when it is opened alone: an import after the
    /// file changed runs the check, and a file that fails it is refused as
    /// [`Session::take_reimport_problem`] reports.
    ///
    /// # Errors
    ///
    /// As [`Session::view_pptx`]; an encrypted package without a password is refused as
    /// [`slideglance_pptx::PptxError::Encrypted`], one the password does not open, that fails
    /// its integrity check without `open_unverified`, or that is encrypted in a way reading
    /// does not implement as [`slideglance_pptx::PptxError::Encryption`].
    pub fn view_pptx_unlocked(
        origin: PackageOrigin,
        limits: &ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        #[cfg(not(target_arch = "wasm32"))]
        let followed = match &origin {
            // Watched before it is read, so a save made while it is imported is taken.
            PackageOrigin::File(file) => FolderWatch::file(file).ok().map(|watch| Followed {
                watch: Some(watch),
                waker: None,
                place: Place::Package(Package {
                    file: file.clone(),
                    limits: *limits,
                    unlocking: Unlocking {
                        open_unverified: false,
                        ..unlocking.clone()
                    },
                    waived: None,
                    own: Own::default(),
                }),
            }),
            PackageOrigin::Memory(_) => None,
        };
        let held = held_of(&origin, limits, unlocking);
        let file = match &origin {
            #[cfg(not(target_arch = "wasm32"))]
            PackageOrigin::File(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            PackageOrigin::Memory(_) => String::new(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let (files, slide_ids, waived) = match &origin {
            PackageOrigin::File(path) => {
                let waiver = if unlocking.open_unverified {
                    Waiver::Now
                } else {
                    Waiver::Off
                };
                let imported = import_file(&SlidesProduct, path, limits, unlocking, waiver)?;
                let slide_ids = imported
                    .product
                    .downcast::<SlideIds>()
                    .map(|ids| ids.0)
                    .unwrap_or_default();
                (imported.files, slide_ids, imported.waived)
            }
            PackageOrigin::Memory(_) => {
                let (files, slide_ids) = import_pptx(origin, limits, unlocking)?;
                (files, slide_ids, None)
            }
        };
        #[cfg(target_arch = "wasm32")]
        let (files, slide_ids) = import_pptx(origin, limits, unlocking)?;
        #[cfg(not(target_arch = "wasm32"))]
        let followed = followed.map(|mut f| {
            if let Place::Package(package) = &mut f.place {
                package.waived = waived;
            }
            f
        });
        let mut session =
            Session::with_sources(slides_product(), files, ENTRY, fonts, progress, Use::View);
        session.slides_mut().held = held;
        session.slides_mut().package = Some(Arc::new(PackageNames { file, slide_ids }));
        #[cfg(not(target_arch = "wasm32"))]
        {
            session.followed = followed;
            session.read_linked();
        }
        Ok(session)
    }

    /// [`Session::view_pptx`] of a package that is not watched, its first build run in steps and
    /// reporting into `progress` ([`Session::with_sources_stepping`]): what the browser opens
    /// between its frames. The import runs in the first step.
    ///
    /// # Errors
    ///
    /// Why the package could not be imported, as [`Session::view_pptx`] says.
    pub async fn view_pptx_stepping(
        origin: PackageOrigin,
        limits: ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        Session::view_pptx_stepping_unlocked(origin, limits, Unlocking::default(), fonts, progress)
            .await
    }

    /// [`Session::view_pptx_stepping`] of a package that may be encrypted with a password,
    /// decrypted with `unlocking` in the first step.
    ///
    /// # Errors
    ///
    /// As [`Session::view_pptx_unlocked`].
    pub async fn view_pptx_stepping_unlocked(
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

    /// What names the slides of the PPTX package the session views; `None` for a deck folder.
    pub fn package(&self) -> Option<&Arc<PackageNames>> {
        self.slides().package.as_ref()
    }

    /// Names the PPTX package the session views `file` (a file name, not a path), as a
    /// locator names it: a package read from memory comes with no name of its own.
    pub fn name_package(&mut self, file: &str) {
        if let Some(names) = &mut self.slides_mut().package {
            Arc::make_mut(names).file = file.to_string();
        }
    }

    /// The slides of the last build that succeeded by key, shared until a build changes the
    /// slide count or the key or slide layout at an index.
    pub fn slide_keys(&self) -> &Arc<SlideKeys> {
        &self.slides().slide_keys
    }

    /// What reading the builds' changes cost so far.
    pub fn change_work(&self) -> ChangeWork {
        self.slides().change_work
    }
}
