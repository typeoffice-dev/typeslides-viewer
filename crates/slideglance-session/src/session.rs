//! The session: the one owner of an open deck's sources and the build made from them.

use slideglance_lang::SLIDES_LANG;
use std::collections::{BTreeMap, BTreeSet};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use slideglance_doc::PRESENTATION_VARIANTS;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_doc::read_sources;
use slideglance_doc::steps::block_on;
use slideglance_doc::{
    AssetError, Axis, BuildProgress, CONFIG, ChangeWork, DeckModel, Evaluated, Fresh, ImportForm,
    ImportOptions, Memo, SlideKeys, VariantSelection, changes_between_counting, deck_config,
    drawn_changes_between, import_pptx_deferred, place_diagnostics,
};
use slideglance_font::AppFonts;
use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::PartMemo;
use typecore_doc::Work;
use typecore_doc::is_font_path;
use typecore_doc::variants::variant_settings;
use typecore_doc::{DiagnosticPlace, PlacedDiagnostic};
use typecore_doc::{Files, Sources};
#[cfg(not(target_arch = "wasm32"))]
use typecore_doc::{LinkedReader, disk_path, read_deck_file, remove_deck_file, write_deck_file};
use typecore_lang::SourceIndex;
use typecore_model::assets::ASSET_BUDGET;
use typecore_model::linked::LinkedSource;
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_registry::part::PartChanges;
use typecore_registry::variants::VariantChoices;

#[cfg(not(target_arch = "wasm32"))]
use crate::PRESENTATION_FOLDER;
use typecore_session::FontFiles;
use typecore_session::Holder;
use typecore_session::SessionError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::WriteLock;
#[cfg(target_arch = "wasm32")]
use typecore_session::{BrowserFolder, BrowserLock, BrowserPlace, BrowserPoll, BrowserWrites};
use typecore_session::{BuildState, SourceState, State};
use typecore_session::{
    Change, ComposedWords, ElementPatches, Entry, History, Origin, Part, PartError, Typing,
};
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::{DRAIN_INTERVAL, FolderWatch, Report, Waker};
use typecore_session::{PatchError, SourcePatch};

mod baking;
mod draft;
mod held;
mod hidden;
mod preview;
mod source_index;
pub use baking::BAKE_THREADS;
#[cfg(not(target_arch = "wasm32"))]
use baking::Baking;
pub use preview::{Completed, Completion};
mod ink;
#[cfg(not(target_arch = "wasm32"))]
mod waiver;
#[cfg(not(target_arch = "wasm32"))]
mod writer;

#[cfg(not(target_arch = "wasm32"))]
use hidden::Own;
pub use hidden::Saved;
pub use ink::InkSaved;
#[cfg(not(target_arch = "wasm32"))]
pub use ink::{InkLost, UNWRITTEN_LIMIT};
use slideglance_doc::ENTRY;
#[cfg(not(target_arch = "wasm32"))]
use waiver::{FileDigest, Imported, Waiver, import_file};

/// A deck folder a session reads, and writes to unless it only views it.
#[cfg(not(target_arch = "wasm32"))]
struct Folder {
    root: PathBuf,
    // Held for as long as the session; dropping it releases the deck. `None` for a session
    // that only views the deck.
    _lock: Option<WriteLock>,
    /// The program holding the write lock, for a session that only views the deck.
    writer: Option<Holder>,
}

/// A PPTX file a session views, imported again when it changes.
#[cfg(not(target_arch = "wasm32"))]
struct Package {
    file: PathBuf,
    limits: ReadLimits,
    /// What opened the package when it is encrypted with a password: its import again after a
    /// change takes the same password. Its `open_unverified` is always off: the answer to an
    /// integrity check that fails is [`Package::waived`].
    unlocking: Unlocking,
    /// The bytes of the file the person let open though its integrity check failed. An import
    /// again waives the check only while the file still has them; a file that changed is
    /// checked, and refused as the first open was when it fails.
    waived: Option<FileDigest>,
    /// The file as the session last wrote it ([`Session::set_slides_hidden`], the ink): a change the
    /// watch reports of the file still so is the session's own and is not imported again.
    own: Own,
    /// The part names the file holds once the ink edits answered are written, which an ink
    /// part added must not take; read from the file at the first edit, then kept by the
    /// edits, and read again after the file was imported again or an edit was rolled back.
    names: Option<BTreeSet<String>>,
}

/// Where a session's deck lives on disk, with the watch on it.
#[cfg(not(target_arch = "wasm32"))]
struct Followed {
    place: Place,
    /// `None` while the folder or the file is gone: the watch on it is dropped, and made
    /// again when it is back.
    watch: Option<FolderWatch>,
    /// What the watch calls when it takes a change ([`Session::set_waker`]).
    waker: Option<Waker>,
}

#[cfg(not(target_arch = "wasm32"))]
enum Place {
    Folder(Folder),
    Package(Package),
}

#[cfg(not(target_arch = "wasm32"))]
impl Followed {
    /// Whether the folder or the file is where the session opened it.
    fn here(&self) -> bool {
        match &self.place {
            Place::Folder(f) => f.root.is_dir(),
            Place::Package(p) => p.file.is_file(),
        }
    }

    fn watch_again(&self) -> Result<FolderWatch, SessionError> {
        let watch = match &self.place {
            Place::Folder(f) => FolderWatch::new(&f.root, &PRESENTATION_FOLDER),
            Place::Package(p) => FolderWatch::file(&p.file),
        }?;
        watch.set_waker(self.waker.clone());
        Ok(watch)
    }
}

/// An open deck: its files, the last build, the history of changes, and for a deck opened
/// from a folder, the write lock and the watch on it.
///
/// Every change goes through the session: an edit applies its source patches, writes the
/// files it changed when the deck has a folder, records how to undo it and builds the deck
/// again through the fast path.
///
/// Bound: the module sources whole, and of every other file its bytes up to the asset budget
/// in one store the session's files, the memo's build and the session's build share
/// ([`Sources`]); released after every build, for a deck opened from a folder or a package.
pub struct Session {
    files: Sources,
    entry: String,
    fonts: Option<Arc<AppFonts>>,
    memo: Memo,
    /// The last build that succeeded.
    built: Option<Built>,
    /// Why the current files do not build, when they do not.
    problem: Option<DocError>,
    /// Why the PPTX file the session views could not be imported again when it last changed;
    /// the deck as imported before stays.
    reimport: Option<DocError>,
    /// Whether `reimport` is a problem the last import again found and nobody took yet
    /// ([`Session::take_reimport_problem`]).
    reimport_fresh: bool,
    history: History,
    /// The files changed since the last build.
    changed: Changed,
    /// The slides whose applied values the builds since the last [`Session::take_changes`]
    /// changed.
    part_changes: PartChanges,
    /// The slides whose drawing the builds since the last [`Session::take_drawn_changes`]
    /// changed.
    drawn_changes: PartChanges,
    /// The font files of the last build that succeeded ([`Session::font_files`]).
    font_files: Arc<FontFiles>,
    /// Whether a font file changed since `font_files` was read.
    fonts_stale: bool,
    /// Whether the session only views the deck: it takes changes made from outside and
    /// refuses every change of its own.
    viewing: bool,
    /// The document variant the session builds in (viewer.md 「문서 변형」): the default of every
    /// axis until a window chooses another.
    variant: VariantSelection,
    /// The deck's variant settings as its config last read; none for a deck without them.
    variants: Arc<VariantChoices>,
    /// Where the files the deck's pictures link are read from ([`Session::linked`]).
    linked: Option<Arc<dyn LinkedSource>>,
    #[cfg(not(target_arch = "wasm32"))]
    followed: Option<Followed>,
    /// What a drain found changed from outside while a window held the changes
    /// ([`Session::outside_change`]), taken with the next drain.
    #[cfg(not(target_arch = "wasm32"))]
    stashed: Option<Report>,
    /// The browser folder a writing session in the browser writes ([`Session::open_browser`]).
    #[cfg(target_arch = "wasm32")]
    browser: Option<BrowserPlace>,
    /// The value chip query's index, brought to each tree the session installs
    /// ([`Session::value_source`]).
    source_index: SourceIndex,
    /// The files written since `source_index` was last brought to a tree: `None` once a build
    /// of every file came between.
    index_changed: Option<BTreeSet<String>>,
    /// The change a drag shows before it is let go ([`Session::draft`]).
    draft: Option<draft::Draft>,
    /// What the presentation keeps of the session: its slides by key, its PPTX package and the
    /// ink written into it.
    slides: SlidesState,
    /// The corrected pictures the builds put off, computed apart ([`Session::poll_bakes`]);
    /// none in the browser, where no thread computes them.
    #[cfg(not(target_arch = "wasm32"))]
    baking: Baking,
}

/// What the presentation keeps of a session.
#[derive(Default)]
struct SlidesState {
    /// The slides of the last build that succeeded by key ([`Session::slide_keys`]).
    slide_keys: Arc<SlideKeys>,
    /// What reading the builds' changes cost ([`Session::change_work`]).
    change_work: ChangeWork,
    /// What names the slides of the PPTX package the session views; `None` for a deck folder.
    package: Option<Arc<PackageNames>>,
    /// The PPTX package the session views from memory, with the changes it holds for it
    /// ([`Session::export_package`]).
    held: Option<held::Held>,
    /// The ink edits written into a PPTX file in the background.
    #[cfg(not(target_arch = "wasm32"))]
    inks: ink::InkWrites,
}

/// What a session is opened for, fixed before its first build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Use {
    /// To write the deck: its builds put off computing corrected pictures.
    Write,
    /// To view it: its builds compute them.
    View,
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
fn held_of(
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

impl Session {
    /// A session over files held in memory, with no folder to write to; built at once.
    pub fn from_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        Session::with_sources(Sources::from_files(files), entry, fonts, None, Use::Write)
    }

    /// A session over `files`, built at once; the build reports into `progress` when one is
    /// given, and the builds after it into nothing.
    fn with_sources(
        files: Sources,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        using: Use,
    ) -> Self {
        block_on(Session::with_sources_stepping(
            files, entry, fonts, progress, using,
        ))
    }

    /// A session over `files` that nothing is built of yet, for `using`: a session that writes
    /// its deck has its builds put off computing corrected pictures (`Bakes::set_deferred`), one
    /// that views it computes them in its builds.
    pub(crate) fn unbuilt(
        files: Sources,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        using: Use,
    ) -> Self {
        let viewing = using == Use::View;
        let memo = Memo::default();
        memo.bakes().set_deferred(!viewing);
        Session {
            files,
            entry: entry.to_string(),
            fonts,
            memo,
            built: None,
            problem: None,
            reimport: None,
            reimport_fresh: false,
            history: History::default(),
            changed: Changed::All,
            part_changes: PartChanges::default(),
            drawn_changes: PartChanges::default(),
            font_files: FontFiles::none(),
            fonts_stale: true,
            viewing,
            variant: VariantSelection::default(),
            variants: Arc::default(),
            linked: None,
            #[cfg(not(target_arch = "wasm32"))]
            followed: None,
            #[cfg(not(target_arch = "wasm32"))]
            stashed: None,
            #[cfg(target_arch = "wasm32")]
            browser: None,
            source_index: SourceIndex::new(&SLIDES_LANG),
            index_changed: None,
            draft: None,
            slides: SlidesState::default(),
            #[cfg(not(target_arch = "wasm32"))]
            baking: Baking::default(),
        }
    }

    /// [`Session::with_sources`] whose first build runs in steps
    /// ([`slideglance_doc::Memo::build_stepping`]): it yields after the evaluation, after each
    /// slide built and as the layout starts, so an owner with no thread to spare (the browser)
    /// runs it between its frames. Run to its end it makes what the build at once makes.
    async fn with_sources_stepping(
        files: Sources,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        using: Use,
    ) -> Self {
        let mut session = Session::unbuilt(files, entry, fonts, using);
        let followed = progress.is_some();
        session.memo.set_progress(progress);
        session.build_stepping().await;
        if followed {
            session.memo.set_progress(None);
        }
        session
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
        Session::from_folder(root, fonts, Some(lock), progress)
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
        let mut session = Session::from_folder(root, fonts, None, progress)?;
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

    /// The files the changes since the last call touched, with the bytes the session holds for
    /// them, for the host to write into the browser folder before it answers the job
    /// ([`BrowserWrites::write`]); `None` when nothing waits or the session writes no browser
    /// folder. When the writes fail, [`Session::refuse_writes`] takes back what the folder
    /// holds. A file the session no longer has is written as a removal.
    ///
    /// # Errors
    ///
    /// [`SessionError::Asset`] when the bytes of a file to write cannot be read; the paths stay
    /// to be taken again.
    #[cfg(target_arch = "wasm32")]
    pub fn take_writes(&mut self) -> Result<Option<BrowserWrites>, SessionError> {
        let Some(place) = self.browser.as_ref() else {
            return Ok(None);
        };
        let mut files = Vec::new();
        for path in place.unwritten.borrow().iter() {
            let bytes = match self.files.read(path) {
                Ok(bytes) => Some(bytes.to_vec()),
                Err(AssetError::Unknown(_)) => None,
                Err(e) => return Err(SessionError::Asset(e)),
            };
            files.push((path.clone(), bytes));
        }
        place.unwritten.borrow_mut().clear();
        Ok((!files.is_empty()).then(|| place.folder.writes(files)))
    }

    /// A look at what other programs changed in the local browser folder since the session
    /// last read or wrote it, which the host reads every [`QUIET`](crate::QUIET) while idle and
    /// gives to [`Session::take_outside`]; `None` for a folder of the origin private file
    /// system, which only this tab writes, and for a session that writes no browser folder.
    #[cfg(target_arch = "wasm32")]
    pub fn outside_poll(&self) -> Option<BrowserPoll> {
        self.browser.as_ref()?.folder.poll()
    }

    /// A session over files held in memory that only views them: every change is refused
    /// with [`SessionError::Viewing`].
    pub fn view_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        Session::with_sources(Sources::from_files(files), entry, fonts, None, Use::View)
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
                    names: None,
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
                let imported = import_file(path, limits, unlocking, waiver)?;
                (imported.files, imported.slide_ids, imported.waived)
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
        let mut session = Session::with_sources(files, ENTRY, fonts, progress, Use::View);
        session.slides.held = held;
        session.slides.package = Some(Arc::new(PackageNames { file, slide_ids }));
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
        let mut session =
            Session::with_sources_stepping(files, ENTRY, fonts, progress, Use::View).await;
        session.slides.held = held;
        session.slides.package = Some(Arc::new(PackageNames {
            file: String::new(),
            slide_ids,
        }));
        Ok(session)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn from_folder(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        lock: Option<WriteLock>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        let watch = FolderWatch::new(root, &PRESENTATION_FOLDER)?;
        let files = read_sources(root, ASSET_BUDGET).map_err(|error| SessionError::Io {
            path: root.to_path_buf(),
            error,
        })?;
        let using = match lock {
            Some(_) => Use::Write,
            None => Use::View,
        };
        let mut session = Session::with_sources(files, ENTRY, fonts, progress, using);
        session.followed = Some(Followed {
            place: Place::Folder(Folder {
                root: root.to_path_buf(),
                _lock: lock,
                writer: None,
            }),
            watch: Some(watch),
            waker: None,
        });
        session.read_linked();
        Ok(session)
    }

    /// Where the files the deck's pictures link (`a:blip@r:link`, `asvg:svgBlip@r:link`)
    /// are read from, for the renderer's `RenderOptions::linked`: the deck folder, or the
    /// folder of the PPTX file, each file read when a drawn picture first needs it, as
    /// PowerPoint 16.114 loads a reachable linked picture without asking. Made again when a
    /// viewed PPTX file is imported again, so a linked file changed meanwhile is read again;
    /// an edit keeps it, since no edit makes a link. `None` for a deck held in memory and in
    /// the browser, which reach no file.
    pub fn linked(&self) -> Option<&Arc<dyn LinkedSource>> {
        self.linked.as_ref()
    }

    /// Makes the reader of the deck's linked files for where the deck lives.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_linked(&mut self) {
        let Some(followed) = &self.followed else {
            return;
        };
        let reader = match &followed.place {
            Place::Folder(folder) => Some(LinkedReader::new(&folder.root)),
            Place::Package(package) => LinkedReader::beside(&package.file),
        };
        self.linked = reader.map(|reader| Arc::new(reader) as Arc<dyn LinkedSource>);
    }

    /// The states of the deck the screens draw: where its builds stand, the program writing
    /// it, and whether it is still where it was opened from.
    pub fn state(&self) -> State<'_> {
        let build = match (&self.built, &self.problem) {
            (Some(built), None) => BuildState::Built {
                parts: DeckModel::of(built).deck.slides.len(),
            },
            (Some(_), Some(_)) => BuildState::Stale,
            (None, _) => BuildState::Failed,
        };
        State {
            build,
            writer: self.writer(),
            source: self.source(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn writer(&self) -> Option<&Holder> {
        match &self.followed.as_ref()?.place {
            Place::Folder(f) => f.writer.as_ref(),
            Place::Package(_) => None,
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn writer(&self) -> Option<&Holder> {
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn source(&self) -> SourceState {
        match &self.followed {
            Some(Followed { watch: None, .. }) => SourceState::Gone,
            Some(_) => SourceState::Followed,
            None => SourceState::Fixed,
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn source(&self) -> SourceState {
        SourceState::Fixed
    }

    /// Reads again who holds the write lock, for a session that only views a deck folder.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_writer(&mut self) {
        if !self.viewing {
            return;
        }
        if let Some(Followed {
            place: Place::Folder(f),
            watch,
            ..
        }) = &mut self.followed
        {
            f.writer = watch
                .as_ref()
                .and_then(|_| Holder::of(&f.root, &PRESENTATION_FOLDER));
        }
    }

    /// Whether the session only views its deck ([`Session::view`]).
    pub fn is_viewing(&self) -> bool {
        self.viewing
    }

    /// The deck's files, by deck path.
    pub fn files(&self) -> &Sources {
        &self.files
    }

    /// The app font set the deck is measured in, which its drawing takes too.
    pub fn fonts(&self) -> Option<&Arc<AppFonts>> {
        self.fonts.as_ref()
    }

    /// What names the slides of the PPTX package the session views; `None` for a deck folder.
    pub fn package(&self) -> Option<&Arc<PackageNames>> {
        self.slides.package.as_ref()
    }

    /// Names the PPTX package the session views `file` (a file name, not a path), as a
    /// locator names it: a package read from memory comes with no name of its own.
    pub fn name_package(&mut self, file: &str) {
        if let Some(names) = &mut self.slides.package {
            Arc::make_mut(names).file = file.to_string();
        }
    }

    /// The last build that succeeded.
    pub fn built(&self) -> Option<&Built> {
        self.built.as_ref()
    }

    /// The tree the last build evaluated from the files held, with the selection of the
    /// variant viewed applied, by borrow: it is the tree the memo keeps for its next build, so
    /// reading it evaluates and copies nothing, and an edit replaces it with its own build's
    /// tree, per edit and not per deck. `None` when no tree stands for the files held: the
    /// deck was never built, or the files fail before evaluation (a module that does not
    /// transform or does not run) and the memo's tree is an older files' tree. A build that
    /// evaluated and failed after it (a model error) leaves its tree, so an editor still finds
    /// where the diagnostics stand.
    ///
    /// `slideglance_author::literal_of` and `typecore_lang::value_source` take its
    /// [`Evaluated::root`] to find where a value written through a binding, a function
    /// parameter or a map item comes from.
    #[must_use]
    pub fn evaluated(&self) -> Option<&Evaluated> {
        match &self.problem {
            None | Some(DocError::Model(_)) => self.memo.evaluated(),
            Some(_) => None,
        }
    }

    /// Why the current files do not build; `None` when the last build is theirs.
    pub fn problem(&self) -> Option<&DocError> {
        self.problem.as_ref()
    }

    /// The diagnostics of [`Session::problem`], each with the slide and the element it stands
    /// on as a reader finds them ([`place_diagnostics`]); empty while the files build. Only an
    /// evaluation that ran on the files held places them: what failed before it (a module that
    /// does not transform or does not run) stands on no slide, since the tree kept is an older
    /// files' tree.
    #[must_use]
    pub fn placed_problems(&self) -> Vec<PlacedDiagnostic> {
        let Some(problem) = &self.problem else {
            return Vec::new();
        };
        let diagnostics = problem.diagnostics();
        match self.evaluated() {
            Some(evaluated) => place_diagnostics(&evaluated.root, &diagnostics),
            None => diagnostics
                .into_iter()
                .map(|diagnostic| PlacedDiagnostic {
                    diagnostic,
                    place: DiagnosticPlace {
                        slide: None,
                        slide_key: None,
                        element: None,
                    },
                })
                .collect(),
        }
    }

    /// Why the PPTX file viewed could not be imported again when it last changed; `None` once
    /// an import of it succeeds. The deck as imported before stays, built as it was: the
    /// screens show it as they did (viewer.md, the PPTX row of 「열기」).
    pub fn reimport_problem(&self) -> Option<&DocError> {
        self.reimport.as_ref()
    }

    /// The problem the last import again of the PPTX file viewed found, once: `None` when it
    /// was taken already or no import failed since. The viewer asks the integrity question
    /// again of a file that changed and fails its check.
    pub fn take_reimport_problem(&mut self) -> Option<&DocError> {
        if std::mem::take(&mut self.reimport_fresh) {
            self.reimport.as_ref()
        } else {
            None
        }
    }

    /// The file of the PPTX package viewed and how it is unlocked: its password, and never an
    /// integrity answer, which is bound to the bytes it was given for. `None` for a deck that
    /// is no PPTX file.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn package_file(&self) -> Option<(PathBuf, Unlocking)> {
        match &self.followed.as_ref()?.place {
            Place::Package(package) => Some((package.file.clone(), package.unlocking.clone())),
            Place::Folder(_) => None,
        }
    }

    /// The work the builds have done, counted per step.
    pub fn work(&self) -> Work {
        self.memo.work()
    }

    /// What the product's step of the builds keeps, read as its own type `T`
    /// (`Memo::part_memo`).
    pub fn part_memo<T: PartMemo>(&self) -> Option<&T> {
        self.memo.part_memo()
    }

    /// The transformed modules the fast path holds.
    pub fn held_modules(&self) -> usize {
        self.memo.held()
    }

    /// Sets the bytes of the files that are not modules a deck opened from a folder or a
    /// package holds, with its builds, after building ([`ASSET_BUDGET`] by default), releasing
    /// past it now. A session over files in memory has nothing to read them again from and
    /// releases nothing.
    pub fn set_asset_budget(&mut self, budget: usize) {
        self.files.set_budget(budget);
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// Sets the bytes of change text the history may hold ([`HISTORY_LIMIT`] by default).
    ///
    /// [`HISTORY_LIMIT`]: typecore_session::HISTORY_LIMIT
    pub fn set_history_limit(&mut self, limit: usize) {
        self.history.set_limit(limit);
    }

    /// The slides whose applied values changed since the last call, for an
    /// [`AppliedCache`](crate::AppliedCache) to drop.
    pub fn take_changes(&mut self) -> PartChanges {
        std::mem::take(&mut self.part_changes)
    }

    /// The slides whose drawing changed since the last call, for a canvas to draw again:
    /// what [`Session::take_changes`] reports, and the slides whose pictures, charts or
    /// diagrams changed ([`drawn_changes_between`]).
    pub fn take_drawn_changes(&mut self) -> PartChanges {
        std::mem::take(&mut self.drawn_changes)
    }

    /// Builds again with no file changed, after faces the app font set was waiting for
    /// arrived ([`AppFonts::generation`]): the build measures with them, laying out again what
    /// the faces that stood in for them laid out, and the slides it changed are drawn again.
    /// No other slide is: a slide whose text asked for a face that had not arrived was not
    /// drawn (it waits, viewer.md D11), so nothing of it is kept, and a slide that was drawn
    /// used only faces that had arrived and draws the same.
    pub fn faces_arrived(&mut self) {
        self.build();
    }

    /// The deck's document variants: each axis's options as its config names them, none for a
    /// deck without them (an imported PPTX file has no config).
    pub fn variants(&self) -> &Arc<VariantChoices> {
        &self.variants
    }

    /// The document variant the session builds in.
    pub fn variant(&self) -> &VariantSelection {
        &self.variant
    }

    /// Builds the deck in `selection` from now on (viewer.md 「문서 변형」): the whole deck is
    /// built again once, and every build after it, an edit's included, is made in it. An option
    /// the deck does not have is its axis's default. Changes nothing of the deck's files, so a
    /// session that only views its deck takes it too.
    pub fn set_variant(&mut self, selection: VariantSelection) {
        let selection = known_selection(&self.variants, selection);
        if selection == self.variant {
            return;
        }
        self.variant = selection;
        self.changed = Changed::All;
        self.build();
    }

    /// Applies source patches as one step of the history and builds again.
    pub fn edit(&mut self, patches: &[SourcePatch]) -> Result<(), SessionError> {
        self.writable()?;
        let changes = patches.iter().cloned().map(Change::Patch).collect();
        self.change(changes, Origin::Edit, Vec::new())
    }

    /// Applies file changes of every kind (a file created or removed, a text range patched, a
    /// non-text file written) as ONE step of the history, in order, so a change may patch a
    /// file an earlier change of the same call created, and builds once.
    ///
    /// All or nothing: a change that does not apply (a patch outside its file, a path that
    /// leaves the deck, a file that cannot be written to the deck folder) leaves the files
    /// held, the deck folder, the history and the build as they were. One undo takes the whole
    /// step back and one redo applies it again. The build is the fast path's, and rebuilds the
    /// slides whose modules (and the modules importing them) the changes touch; a file that is
    /// no module (a picture, a font, a preserved part) builds the deck again, as any edit to
    /// one does.
    pub fn edit_changes(&mut self, changes: &[Change]) -> Result<(), SessionError> {
        self.writable()?;
        for change in changes {
            if let Change::Write { file, .. } = change
                && !inside_deck(file)
            {
                return Err(SessionError::BadPath(file.clone()));
            }
        }
        if changes.is_empty() {
            return Ok(());
        }
        self.change(changes.to_vec(), Origin::Edit, Vec::new())
    }

    /// Applies one typed letter, or one deleted, into the text `node` (its identifier from
    /// provenance) at time `at`, and builds again. Letters typed one after another into the
    /// same text are one step of the history ([`History::record_typed`]).
    pub fn type_text(
        &mut self,
        patch: &SourcePatch,
        node: &str,
        at: Duration,
    ) -> Result<(), SessionError> {
        self.writable()?;
        self.settle_draft()?;
        let back = patch.apply(&mut self.files)?;
        let touched = BTreeSet::from([patch.file.clone()]);
        if let Err(e) = self.write(&touched) {
            back.apply(&mut self.files)?;
            return Err(e);
        }
        self.history.record_typed(back, patch, node, at);
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Applies one typed edit written as several patches (a paragraph break, which writes the
    /// paragraph's tags around the caret, and the import of the component it names), in order,
    /// and builds again once. It is one step of the history with the letters typed before and
    /// after it when it continues the open typed run ([`History::record_typing`]). All or
    /// nothing: a patch that does not apply leaves the files, the history and the build as
    /// they were.
    pub fn type_patches(
        &mut self,
        patches: &[SourcePatch],
        typing: &Typing<'_>,
    ) -> Result<(), SessionError> {
        self.writable()?;
        self.settle_draft()?;
        if patches.is_empty() {
            return Ok(());
        }
        let mut backs: Vec<SourcePatch> = Vec::with_capacity(patches.len());
        for patch in patches {
            match patch.apply(&mut self.files) {
                Ok(back) => backs.push(back),
                Err(e) => {
                    for back in backs.iter().rev() {
                        back.apply(&mut self.files)?;
                    }
                    return Err(e.into());
                }
            }
        }
        let touched: BTreeSet<String> = patches.iter().map(|p| p.file.clone()).collect();
        if let Err(e) = self.write(&touched) {
            for back in backs.iter().rev() {
                back.apply(&mut self.files)?;
            }
            return Err(e);
        }
        self.history.record_typing(backs, typing);
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Applies the text an input method composed and committed, and builds again: one patch
    /// (the committed text's, the last of `words.texts`) and one build, and one step of the
    /// history for each text the composition showed ([`History::record_composed`]), so undo
    /// takes them back one at a time. The steps end the open typed run.
    pub fn type_composed(&mut self, words: &ComposedWords<'_>) -> Result<(), SessionError> {
        self.writable()?;
        self.settle_draft()?;
        let Some(committed) = words.texts.last() else {
            return Ok(());
        };
        let patch = &committed.patch;
        let steps = {
            let base = self.files.read(&patch.file).map_err(|e| match e {
                AssetError::Unknown(_) => PatchError::NoFile(patch.file.clone()),
                other => PatchError::Unreadable(other),
            })?;
            let base =
                std::str::from_utf8(&base).map_err(|_| PatchError::NotText(patch.file.clone()))?;
            words.steps(base)
        };
        let back = patch.apply(&mut self.files)?;
        let touched = BTreeSet::from([patch.file.clone()]);
        if let Err(e) = self.write(&touched) {
            back.apply(&mut self.files)?;
            return Err(e);
        }
        self.history
            .record_composed(steps, words.joins, words.node, words.at);
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Ends the open typed run: the caret moved or the text lost focus.
    pub fn break_typing(&mut self) {
        self.history.break_run();
    }

    /// Applies an agent's edit as one step of the history, labelled with the agent's name, and
    /// builds again. Each element the edit changes comes with its patches, so its part can be
    /// reverted on its own ([`Session::revert_part`]).
    pub fn agent_edit(
        &mut self,
        name: &str,
        elements: &[ElementPatches],
    ) -> Result<(), SessionError> {
        self.writable()?;
        let mut changes = Vec::new();
        let mut parts = Vec::new();
        for element in elements {
            let start = changes.len();
            changes.extend(element.patches.iter().cloned().map(Change::Patch));
            parts.push(Part {
                element: element.element.clone(),
                changes: (start..changes.len()).collect(),
            });
        }
        let origin = Origin::Agent {
            name: name.to_string(),
        };
        self.change(changes, origin, parts)
    }

    /// Reverts the part of an agent's edit that changed one element, as a new step of the
    /// history; the other elements and every later step are kept. `depth` counts undo steps
    /// back from the latest (0), `part` the entry's parts.
    pub fn revert_part(&mut self, depth: usize, part: usize) -> Result<(), SessionError> {
        self.writable()?;
        let entry = self
            .history
            .entries()
            .len()
            .checked_sub(depth + 1)
            .map(|i| &self.history.entries()[i]);
        let Some(Entry {
            origin: Origin::Agent { name },
            parts,
            ..
        }) = entry
        else {
            return Err(SessionError::Part(PartError::Missing));
        };
        let origin = Origin::Revert {
            agent: name.clone(),
            element: parts
                .get(part)
                .ok_or(SessionError::Part(PartError::Missing))?
                .element
                .clone(),
        };
        let changes = self
            .history
            .revert_part(depth, part)
            .map_err(SessionError::Part)?;
        self.change(changes, origin, Vec::new())
    }

    /// Applies an agent's changes of every kind (a file created or removed, a text range
    /// patched, a non-text file written) as one step of the history labelled with the agent's
    /// name, each of `parts` naming the changes of one element so it can be reverted on its own
    /// ([`Session::revert_part`]); a change no part names belongs to the step alone.
    ///
    /// The changes are built before anything is written: `judge` reads the session with them
    /// built (its build, problem and evaluated tree) and refuses them by returning its reason.
    /// A refused change is taken back from the files held and built again, and leaves the deck
    /// folder and the history as they were; the reason is returned. A kept change is written
    /// and recorded, and `Ok(None)` returned. The builds are the fast path's: the changes'
    /// modules, and those importing them, once forward and, when refused, once back.
    ///
    /// # Errors
    ///
    /// [`SessionError::Viewing`] for a session that only views; [`SessionError::BadPath`] for a
    /// write that leaves the deck; [`SessionError::Part`] for a part naming no change; what a
    /// change that does not apply or a write that fails refuses. The files held, the folder
    /// and the history are then as they were.
    pub fn agent_changes<R>(
        &mut self,
        name: &str,
        changes: Vec<Change>,
        parts: Vec<Part>,
        judge: impl FnOnce(&Session) -> Option<R>,
    ) -> Result<Option<R>, SessionError> {
        self.writable()?;
        for change in &changes {
            if let Change::Write { file, .. } = change
                && !inside_deck(file)
            {
                return Err(SessionError::BadPath(file.clone()));
            }
        }
        if parts
            .iter()
            .flat_map(|p| &p.changes)
            .any(|&i| i >= changes.len())
        {
            return Err(SessionError::Part(PartError::Missing));
        }
        if changes.is_empty() {
            return Ok(None);
        }
        let entry = Entry {
            origin: Origin::Agent {
                name: name.to_string(),
            },
            changes,
            parts,
            mark: None,
        };
        let back = entry.apply(&mut self.files)?;
        let touched = entry.files();
        self.mark(touched.clone());
        self.build();
        if let Some(reason) = judge(self) {
            back.apply(&mut self.files)?;
            self.mark(touched);
            self.build();
            return Ok(Some(reason));
        }
        if let Err(e) = self.write(&touched) {
            // Put the files held back, then the folder, then the build: a refused write
            // leaves none of them changed.
            back.apply(&mut self.files)?;
            self.write_back(&touched);
            self.mark(touched);
            self.build();
            return Err(e);
        }
        self.history.record(back);
        Ok(None)
    }

    /// Sets a file's bytes, or removes it (`None`), as one step of the history; a text file is
    /// recorded as the smallest patch between its old and new text.
    pub fn set_file(&mut self, path: &str, bytes: Option<Vec<u8>>) -> Result<(), SessionError> {
        self.writable()?;
        if !inside_deck(path) {
            return Err(SessionError::BadPath(path.to_string()));
        }
        let old = match self.files.read(path) {
            Ok(old) => Some(old.to_vec()),
            Err(AssetError::Unknown(_)) => None,
            Err(e) => return Err(SessionError::Asset(e)),
        };
        match Change::between(path, old.as_deref(), bytes.as_deref()) {
            Some(change) => self.change(vec![change], Origin::Edit, Vec::new()),
            None => Ok(()),
        }
    }

    /// Undoes the latest step. `Ok(false)` when there is none.
    pub fn undo(&mut self) -> Result<bool, SessionError> {
        self.writable()?;
        self.settle_draft()?;
        let Some(touched) = self.history.undo(&mut self.files)? else {
            return Ok(false);
        };
        self.after_change(touched)?;
        Ok(true)
    }

    /// Redoes the latest undone step. `Ok(false)` when there is none.
    pub fn redo(&mut self) -> Result<bool, SessionError> {
        self.writable()?;
        self.settle_draft()?;
        let Some(touched) = self.history.redo(&mut self.files)? else {
            return Ok(false);
        };
        self.after_change(touched)?;
        Ok(true)
    }

    /// Takes changes made to the deck folder from outside: reads each of `paths` again and
    /// records what differs from the files held as one step of the history. Returns whether
    /// anything differed.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn sync(&mut self, paths: &BTreeSet<String>) -> Result<bool, SessionError> {
        if self.root().is_none() {
            return Ok(false);
        }
        self.settle_draft()?;
        let Some(root) = self.root() else {
            return Ok(false);
        };
        let mut changes = Vec::new();
        // Files whose released bytes changed on disk: what they held cannot be read again.
        let mut lost = Vec::new();
        let mut missing = false;
        for path in paths {
            let file = disk_path(root, path);
            let now = match read_deck_file(root, path) {
                Ok(bytes) => Some(bytes),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    missing = true;
                    None
                }
                // A folder: its files are reported by their own paths.
                Err(_) if file.is_dir() => continue,
                Err(error) => return Err(SessionError::Io { path: file, error }),
            };
            let held = match self.files.read(path) {
                Ok(held) => Some(held.to_vec()),
                Err(AssetError::Unknown(_)) => None,
                Err(_) => {
                    lost.push((path.clone(), now));
                    continue;
                }
            };
            changes.extend(Change::between(path, held.as_deref(), now.as_deref()));
        }
        // Files missing because the whole folder went are not removed from the deck: the
        // next drain finds it gone and keeps the deck as it was.
        if missing && !root.is_dir() {
            return Ok(false);
        }
        if changes.is_empty() && lost.is_empty() {
            return Ok(false);
        }
        self.take_outside_changes(changes, lost)
    }

    /// Takes a change made to the deck's files from outside: each file at a path of `files` now
    /// holds those bytes, `None` for one taken out. Enters the history as one step
    /// ([`Origin::External`]) for a session that writes its deck, and builds again; answers
    /// whether anything differed from what the session holds. A file whose released bytes
    /// cannot be read again is taken whole, and the history before it is dropped.
    pub fn take_outside(
        &mut self,
        files: BTreeMap<String, Option<Vec<u8>>>,
    ) -> Result<bool, SessionError> {
        self.settle_draft()?;
        let mut changes = Vec::new();
        let mut lost = Vec::new();
        for (path, now) in files {
            if !inside_deck(&path) {
                return Err(SessionError::BadPath(path));
            }
            let held = match self.files.read(&path) {
                Ok(held) => Some(held.to_vec()),
                Err(AssetError::Unknown(_)) => None,
                Err(_) => {
                    lost.push((path, now));
                    continue;
                }
            };
            changes.extend(Change::between(&path, held.as_deref(), now.as_deref()));
        }
        if changes.is_empty() && lost.is_empty() {
            return Ok(false);
        }
        self.take_outside_changes(changes, lost)
    }

    /// Takes back what the deck's folder holds at the paths of `folder` after writes that did
    /// not reach it, so the session holds what the folder does: the edit that made them is
    /// refused. The history is dropped, as its steps no longer follow from the files; the deck
    /// is built again.
    pub fn refuse_writes(
        &mut self,
        folder: BTreeMap<String, Option<Vec<u8>>>,
    ) -> Result<(), SessionError> {
        let mut touched = BTreeSet::new();
        for (path, now) in folder {
            if !inside_deck(&path) {
                return Err(SessionError::BadPath(path));
            }
            match now {
                Some(bytes) => self.files.replace(&path, bytes),
                None => self.files.remove_unread(&path),
            }
            touched.insert(path);
        }
        self.history.clear();
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Applies outside `changes`, and takes the `lost` files whole, as one step.
    fn take_outside_changes(
        &mut self,
        changes: Vec<Change>,
        lost: Vec<(String, Option<Vec<u8>>)>,
    ) -> Result<bool, SessionError> {
        let mut touched: BTreeSet<String> = changes.iter().map(|c| c.file().to_string()).collect();
        if !lost.is_empty() {
            // The step cannot be undone, so no step before it can be either.
            self.history.clear();
            for (path, now) in lost {
                match now {
                    Some(bytes) => self.files.replace(&path, bytes),
                    None => self.files.remove_unread(&path),
                }
                touched.insert(path);
            }
        }
        let back = Entry {
            origin: Origin::External,
            changes,
            parts: Vec::new(),
            mark: None,
        }
        .apply(&mut self.files)?;
        // A session that only views its deck never undoes, so it keeps no history.
        if !self.viewing {
            self.history.record(back);
        }
        self.mark(touched);
        self.build();
        Ok(true)
    }

    /// Takes the changes the watch reported since the last call, without waiting. A canvas
    /// showing the session calls it every [`DRAIN_INTERVAL`](typecore_session::DRAIN_INTERVAL).
    ///
    /// A deck folder or a PPTX file that is no longer where it was opened from changes
    /// nothing: the files and the last build stay as they were and [`Session::state`] reports
    /// it gone. When it is back, it is watched again and read whole. A view of a deck folder
    /// reads the write lock's holder again when the lock file changes. Returns whether the
    /// deck was built again.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll(&mut self) -> Result<bool, SessionError> {
        self.follow(None)
    }

    /// Takes the changes the watch reports, waiting up to `timeout` for the first, as
    /// [`Session::poll`] takes them.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait_for_changes(&mut self, timeout: Duration) -> Result<bool, SessionError> {
        self.follow(Some(timeout))
    }

    /// Calls `waker` whenever the watch on the deck takes a change, from the watcher's thread:
    /// a window asks for a frame there and drains then ([`Session::needs_drain`]), so it asks
    /// for none while nothing changes.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_waker(&mut self, waker: Waker) {
        if let Some(followed) = &mut self.followed {
            if let Some(watch) = &followed.watch {
                watch.set_waker(Some(Arc::clone(&waker)));
            }
            followed.waker = Some(waker);
        }
    }

    /// Whether the folder or the file went from where it was opened, `Some(true)`, or came
    /// back there, `Some(false)`, since the session last looked; `None` while it stays as it
    /// was and for a deck nothing follows. One look at the file system.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn place_moved(&self) -> Option<bool> {
        let followed = self.followed.as_ref()?;
        let here = followed.here();
        match (followed.watch.is_some(), here) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }

    /// Whether a drain has something to take: the watch holds a change, or the deck is gone and
    /// a drain looks for it again; `false` for a deck nothing follows.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn needs_drain(&self) -> bool {
        self.followed
            .as_ref()
            .is_some_and(|f| f.watch.as_ref().is_none_or(FolderWatch::holds))
    }

    /// The changed paths the watch holds until the next drain, at most
    /// [`WATCH_CAPACITY`](typecore_session::WATCH_CAPACITY), 0 while the deck is gone; `None` for a deck
    /// nothing follows.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn watch_pending(&self) -> Option<usize> {
        let followed = self.followed.as_ref()?;
        Some(followed.watch.as_ref().map_or(0, FolderWatch::pending))
    }

    /// Drains the watch, or waits up to `wait` for its first report, and takes what it
    /// reports; follows the deck gone and back.
    #[cfg(not(target_arch = "wasm32"))]
    fn follow(&mut self, wait: Option<Duration>) -> Result<bool, SessionError> {
        // The file is imported as the ink written later makes it.
        self.wait_for_ink_writes();
        let Some(followed) = &mut self.followed else {
            return Ok(false);
        };
        let Some(watch) = &followed.watch else {
            if !followed.here() {
                if let Some(timeout) = wait {
                    std::thread::sleep(timeout.min(DRAIN_INTERVAL));
                }
                return Ok(false);
            }
            followed.watch = Some(followed.watch_again()?);
            self.read_writer();
            return self.take_whole();
        };
        let report = match wait {
            Some(timeout) => watch.wait(timeout),
            None => watch.drain(),
        };
        // Read after the drain: what a removal reported is left untaken once the deck is gone.
        if !followed.here() {
            followed.watch = None;
            self.read_writer();
            return Ok(false);
        }
        let mut report = report?;
        if let Some(stashed) = self.stashed.take() {
            report.everything |= stashed.everything;
            report.paths.extend(stashed.paths);
        }
        if report.lock {
            self.read_writer();
        }
        // A deck folder's own writes read as held, which its sync finds; a PPTX file is known
        // by how it was written, before it is imported again.
        let report = match &self.followed {
            Some(Followed {
                place: Place::Package(_),
                ..
            }) => self.without_own(report)?,
            _ => report,
        };
        self.take_report(report)
    }

    /// The deck folder's root, for a deck opened from one.
    #[cfg(not(target_arch = "wasm32"))]
    fn root(&self) -> Option<&Path> {
        match &self.followed.as_ref()?.place {
            Place::Folder(f) => Some(&f.root),
            Place::Package(_) => None,
        }
    }

    /// Syncs what a drain reported: its paths, or every file of the deck on disk and held
    /// when more changed than the watch holds; for a PPTX file, imports it again.
    #[cfg(not(target_arch = "wasm32"))]
    fn take_report(&mut self, report: Report) -> Result<bool, SessionError> {
        if report.paths.is_empty() && !report.everything {
            return Ok(false);
        }
        match &self.followed {
            Some(Followed {
                place: Place::Folder(_),
                ..
            }) if !report.everything => self.sync(&report.paths),
            _ => self.take_whole(),
        }
    }

    /// Takes the deck whole from where it lives: every file of the deck folder on disk and
    /// held, or the PPTX file imported again.
    #[cfg(not(target_arch = "wasm32"))]
    fn take_whole(&mut self) -> Result<bool, SessionError> {
        let Some(followed) = &self.followed else {
            return Ok(false);
        };
        match (&followed.place, &followed.watch) {
            (Place::Folder(_), Some(watch)) => {
                let mut paths = watch.files_on_disk()?;
                paths.extend(self.files.paths().into_iter().map(str::to_string));
                self.sync(&paths)
            }
            (Place::Package(package), Some(_)) => {
                let waiver = package.waived.map_or(Waiver::Off, Waiver::Bytes);
                match import_file(&package.file, &package.limits, &package.unlocking, waiver) {
                    Ok(Imported {
                        files, slide_ids, ..
                    }) => {
                        self.reimport = None;
                        self.forget_package_names();
                        self.reimport_fresh = false;
                        if let Some(names) = &mut self.slides.package
                            && names.slide_ids != slide_ids
                        {
                            Arc::make_mut(names).slide_ids = slide_ids;
                        }
                        let changed = self.take_import(files);
                        if changed {
                            self.read_linked();
                        }
                        Ok(changed)
                    }
                    Err(e) => {
                        // The deck as last imported stays shown, with no bar; the next change
                        // imports it again.
                        log::warn!("the viewed PPTX file could not be imported again: {e}");
                        self.reimport = Some(e);
                        self.reimport_fresh = true;
                        Ok(false)
                    }
                }
            }
            (_, None) => Ok(false),
        }
    }

    /// Takes the files a PPTX file was imported again into in place of those held, marking
    /// as changed the files whose content differs, and builds again. Returns whether any did.
    #[cfg(not(target_arch = "wasm32"))]
    fn take_import(&mut self, files: Sources) -> bool {
        let mut paths: BTreeSet<&str> = self.files.paths().into_iter().collect();
        paths.extend(files.paths());
        let touched: BTreeSet<String> = paths
            .into_iter()
            .filter(|p| self.files.id(p) != files.id(p))
            .map(str::to_string)
            .collect();
        if touched.is_empty() {
            return false;
        }
        self.files = files;
        self.mark(touched);
        self.build();
        true
    }

    /// Refuses a change of the session's own when it only views its deck.
    fn writable(&self) -> Result<(), SessionError> {
        match self.viewing {
            true => Err(SessionError::Viewing),
            false => Ok(()),
        }
    }

    /// Applies `changes` as one step of the history, writes them and builds again. When a
    /// change does not apply, the files are left as they were.
    fn change(
        &mut self,
        changes: Vec<Change>,
        origin: Origin,
        parts: Vec<Part>,
    ) -> Result<(), SessionError> {
        self.settle_draft()?;
        let entry = Entry {
            origin,
            changes,
            parts,
            mark: None,
        };
        let back = entry.apply(&mut self.files)?;
        let touched = entry.files();
        if let Err(e) = self.write(&touched) {
            // Put the files held back, then the folder: a refused change leaves neither.
            back.apply(&mut self.files)?;
            self.write_back(&touched);
            return Err(e);
        }
        self.history.record(back);
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Writes the files an undo or redo changed and builds again.
    fn after_change(&mut self, touched: BTreeSet<String>) -> Result<(), SessionError> {
        let written = self.write(&touched);
        self.mark(touched);
        self.build();
        written
    }

    /// Writes `paths` from the files held into the deck folder, if the deck has one, never
    /// through a link that leads out of the deck folder. Stops at the first path that fails.
    #[cfg(not(target_arch = "wasm32"))]
    fn write(&self, paths: &BTreeSet<String>) -> Result<(), SessionError> {
        let Some(root) = self.root() else {
            return Ok(());
        };
        paths.iter().try_for_each(|path| self.write_one(root, path))
    }

    /// Writes `paths` like [`Session::write`] and goes on past a path that fails, for putting
    /// the folder back after a change that was refused: what could not be put back differs from
    /// the files held, which the watch reports and the session takes as an outside change.
    #[cfg(not(target_arch = "wasm32"))]
    fn write_back(&self, paths: &BTreeSet<String>) {
        if let Some(root) = self.root() {
            for path in paths {
                if let Err(refused) = self.write_one(root, path) {
                    log::warn!("the deck folder keeps a file it could not put back: {refused}");
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_one(&self, root: &Path, path: &str) -> Result<(), SessionError> {
        let file = disk_path(root, path);
        let io = |error| SessionError::Io {
            path: file.clone(),
            error,
        };
        match self.files.read(path) {
            Ok(bytes) => write_deck_file(root, path, &bytes).map_err(io),
            Err(AssetError::Unknown(_)) => match remove_deck_file(root, path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
                _ => Ok(()),
            },
            Err(e) => Err(SessionError::Asset(e)),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn write_back(&self, _paths: &BTreeSet<String>) {}

    /// Notes `paths` for the host to write into the browser folder
    /// ([`Session::take_writes`]); a deck in memory has nowhere to write them.
    #[cfg(target_arch = "wasm32")]
    fn write(&self, paths: &BTreeSet<String>) -> Result<(), SessionError> {
        if let Some(place) = &self.browser {
            place.unwritten.borrow_mut().extend(paths.iter().cloned());
        }
        Ok(())
    }

    fn mark(&mut self, touched: BTreeSet<String>) {
        if let Changed::Files(paths) = &mut self.changed {
            paths.extend(touched);
        }
    }

    /// Takes `built` as the session's build: the slides it changed, read from its `fresh`
    /// slides ([`Memo::fresh_slides`]) when they are known against the session's build and no
    /// key names two slides, from every slide otherwise; its slide key index; and the font
    /// files it was made with where one changed since they were read.
    pub(crate) fn take_built(&mut self, built: Built, fresh: Option<&[usize]>) {
        let deck_model = DeckModel::of(&built);
        let keys = match (fresh, &self.built) {
            (Some(fresh), Some(_)) => {
                SlideKeys::after(&self.slides.slide_keys, &deck_model.deck, fresh)
            }
            _ => Arc::new(SlideKeys::of(&deck_model.deck)),
        };
        let (changes, drawn) = match (&self.built, fresh) {
            (Some(old), Some(fresh))
                if !self.slides.slide_keys.has_shared_keys() && !keys.has_shared_keys() =>
            {
                let read = Fresh {
                    old,
                    new: &built,
                    fresh,
                    old_keys: &self.slides.slide_keys,
                    new_keys: &keys,
                };
                let applied = read.between(&mut self.slides.change_work);
                let drawn = read.drawn_between(&applied, &mut self.slides.change_work);
                (applied, drawn)
            }
            (Some(old), _) => {
                let (applied, compared) = changes_between_counting(old, &built);
                let drawn = drawn_changes_between(old, &built, &applied);
                self.slides.change_work.whole_walks += 1;
                self.slides.change_work.slides_read += deck_model.deck.slides.len() as u64;
                self.slides.change_work.slides_compared += compared as u64;
                (applied, drawn)
            }
            (None, _) => (PartChanges::everything(), PartChanges::everything()),
        };
        self.slides.slide_keys = keys;
        self.part_changes.merge(changes);
        self.drawn_changes.merge(drawn);
        self.built = Some(built);
        self.problem = None;
        if std::mem::take(&mut self.fonts_stale) {
            self.font_files = FontFiles::read(&self.files, &self.font_files);
        }
    }

    /// The slides of the last build that succeeded by key, shared until a build changes the
    /// slide count or the key or slide layout at an index.
    pub fn slide_keys(&self) -> &Arc<SlideKeys> {
        &self.slides.slide_keys
    }

    /// What reading the builds' changes cost so far.
    pub fn change_work(&self) -> ChangeWork {
        self.slides.change_work
    }

    /// The deck's own font files as the last build that succeeded read them: the files under
    /// its `fonts/` folder, shared until a build reads a changed one.
    pub fn font_files(&self) -> &Arc<FontFiles> {
        &self.font_files
    }

    /// Builds the files through the fast path, in the variant viewed.
    fn build(&mut self) {
        block_on(self.build_stepping());
    }

    /// [`Session::build`] run in steps ([`slideglance_doc::Memo::build_stepping`]).
    async fn build_stepping(&mut self) {
        let changed = std::mem::replace(&mut self.changed, Changed::Files(BTreeSet::new()));
        let config_read = match &changed {
            Changed::All => true,
            Changed::Files(paths) => paths.contains(CONFIG),
        };
        self.fonts_stale |= match &changed {
            Changed::All => true,
            Changed::Files(paths) => paths.iter().any(|p| is_font_path(p)),
        };
        if config_read {
            self.read_variants();
        }
        // The memo names the slides its build made fresh against the build it keeps: read
        // against the session's build when that is the very build.
        let fresh_known = self
            .built
            .as_ref()
            .zip(self.memo.kept())
            .is_some_and(|(shown, kept)| {
                Arc::ptr_eq(&DeckModel::of(shown).deck, &DeckModel::of(kept).deck)
            });
        match self
            .memo
            .build_variant_stepping(
                &self.files,
                &self.entry,
                self.fonts.as_ref(),
                &changed,
                &self.variant,
            )
            .await
        {
            Ok(built) => {
                let fresh = fresh_known.then(|| self.memo.fresh_slides().to_vec());
                self.take_built(built, fresh.as_deref());
                self.take_bakes(true);
            }
            Err(e) => {
                self.problem = Some(e);
                self.take_bakes(false);
            }
        }
        // The index follows the tree in the step that installs it.
        self.update_source_index(match &changed {
            Changed::All => None,
            Changed::Files(paths) => Some(paths),
        });
        // The build shares the files' store: one release covers the files, the build the memo
        // keeps and the one the session shows.
        self.files.release();
    }
}

impl Session {
    /// Reads the variant settings from the config, keeping of the viewed variant only the
    /// options the deck still has. A config that does not read gives no variants; the build
    /// reports why.
    fn read_variants(&mut self) {
        let settings = deck_config(&self.files)
            .ok()
            .and_then(|config| {
                variant_settings(
                    &self.files,
                    &PRESENTATION_VARIANTS,
                    config.variants.as_ref(),
                )
                .ok()
                .map(|settings| settings.choices())
            })
            .unwrap_or_default();
        if *self.variants != settings {
            self.variants = Arc::new(settings);
        }
        self.variant = known_selection(&self.variants, std::mem::take(&mut self.variant));
    }
}

/// Whether `path` names a file inside the deck: relative, with no empty, `.` or `..` part.
fn inside_deck(path: &str) -> bool {
    path.split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..")
        && !path.contains('\\')
}

/// `selection` with each option `settings` does not name set back to its axis's default.
fn known_selection(settings: &VariantChoices, mut selection: VariantSelection) -> VariantSelection {
    for axis in Axis::ALL {
        if let Some(id) = selection.get(axis)
            && !settings.has(axis, id)
        {
            selection.set(axis, None);
        }
    }
    selection
}

/// Imports the PPTX package at `origin` in the literal form within `limits`, its binary files
/// left in the package ([`import_pptx_deferred`]) and released past [`ASSET_BUDGET`].
/// Returns the files with each slide's identifier in the package's slide list by its key.
fn import_pptx(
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
