//! The presentation's operations on the shared session ([`SlidesSession`]).

use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::Arc;

use typecore_doc::{DocError, Files};
use typecore_font::AppFonts;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{ReadLimits, Unlocking};
use typecore_registry::BuildProgress;
#[cfg(target_arch = "wasm32")]
use typecore_session::BrowserFolder;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Waker;
use typecore_session::{Change, Completion, Session, SessionError};
use typeslides_doc::{ChangeWork, InkEdit, SlideKeys};
use typeslides_pptx::Written;

#[cfg(not(target_arch = "wasm32"))]
use crate::InkLost;
use crate::product::SlidesOf;
use crate::slides::SlidesOps;
use crate::slides::held::HeldOps;
use crate::slides::hidden::HiddenOps;
use crate::slides::ink::InkOps;
use crate::{InkSaved, PackageNames, SaveClock};
use typecore_session::Saved;

/// The presentation's part of a session: its constructors, its PPTX package, its slides by key,
/// hiding slides and the slides' ink. Implemented on the shared session for the presentation
/// ([`SlidesProduct`](crate::SlidesProduct)).
// The futures are not Send: a session never leaves its thread.
#[allow(async_fn_in_trait)]
pub trait SlidesSession: Sized {
    /// A session over files held in memory, with no folder to write to; built at once.
    fn from_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self;

    /// [`Session::view_files`] whose first build runs in steps and reports into `progress`
    /// ([`Session::with_sources_stepping`]): what the browser opens between its frames.
    async fn view_files_stepping(
        files: Files,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Self;

    /// Opens the deck folder `root`: takes its write lock, watches it, reads its files and
    /// builds them. Refused with the holder named when another session holds the deck. The
    /// files that are not modules, and the builds made from them, are released past
    /// [`ASSET_BUDGET`] as they are read and after every build, and read again from the folder
    /// when they are loaded.
    #[cfg(not(target_arch = "wasm32"))]
    fn open(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError>;

    /// [`Session::open`], its first build reporting its step and the slides it built into
    /// `progress`, which another thread reads ([`BuildState::of`]); the builds after it
    /// report nothing. The write lock is taken before anything is read, so a deck another
    /// session writes is refused at once.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError>;

    /// Opens the deck folder `root` to view it: watches it, reads its files and builds them
    /// as [`Session::open`] does, but takes no write lock, so the session that writes the deck
    /// may hold it. Changes made from outside are taken as they are written; every change of
    /// its own is refused with [`SessionError::Viewing`].
    #[cfg(not(target_arch = "wasm32"))]
    fn view(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError>;

    /// [`Session::view`], its first build reporting its step and the slides it built into
    /// `progress`, which another thread reads ([`BuildState::of`]); the builds after it
    /// report nothing.
    #[cfg(not(target_arch = "wasm32"))]
    fn view_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError>;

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
    async fn open_browser(
        folder: BrowserFolder,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError>;

    /// A session over files held in memory that only views them: every change is refused
    /// with [`SessionError::Viewing`].
    fn view_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self;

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
    fn view_pptx(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
    ) -> Result<Self, DocError>;

    /// [`Session::view_pptx`], its first build reporting into `progress` as
    /// [`Session::view_following`]'s does.
    fn view_pptx_following(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError>;

    /// [`Session::view_pptx_following`] of a package that may be encrypted with a password:
    /// `uunlocking` decrypts it before it is imported. The password is used on import alone:
    /// the session keeps it with the watched file, so an import after the file changes opens
    /// it the same way, and an edit's build never reads it. `open_unverified` waives the
    /// integrity check for the bytes the file has when it is opened alone: an import after the
    /// file changed runs the check, and a file that fails it is refused as
    /// [`Session::take_reimport_problem`] reports.
    ///
    /// # Errors
    ///
    /// As [`Session::view_pptx`]; an encrypted package without a password is refused as
    /// [`typeslides_pptx::PptxError::Encrypted`], one the password does not open, that fails
    /// its integrity check without `open_unverified`, or that is encrypted in a way reading
    /// does not implement as [`typeslides_pptx::PptxError::Encryption`].
    fn view_pptx_unlocked(
        origin: PackageOrigin,
        limits: &ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError>;

    /// [`Session::view_pptx`] of a package that is not watched, its first build run in steps and
    /// reporting into `progress` ([`Session::with_sources_stepping`]): what the browser opens
    /// between its frames. The import runs in the first step.
    ///
    /// # Errors
    ///
    /// Why the package could not be imported, as [`Session::view_pptx`] says.
    async fn view_pptx_stepping(
        origin: PackageOrigin,
        limits: ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError>;

    /// [`Session::view_pptx_stepping`] of a package that may be encrypted with a password,
    /// decrypted with `uunlocking` in the first step.
    ///
    /// # Errors
    ///
    /// As [`Session::view_pptx_unlocked`].
    async fn view_pptx_stepping_unlocked(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError>;

    /// What names the slides of the PPTX package the session views; `None` for a deck folder.
    fn package(&self) -> Option<&Arc<PackageNames>>;

    /// Names the PPTX package the session views `file` (a file name, not a path), as a
    /// locator names it: a package read from memory comes with no name of its own.
    fn name_package(&mut self, file: &str);

    /// Has every PPTX package this session writes from now on say when it was saved, by the time
    /// `clock` gives as it is written: the file followed, at each write of its ink or of the slides
    /// hidden, and the package [`Session::export_package`] gives. The session reads no clock
    /// itself; until it is given one, a package keeps the time it states.
    fn date_saves(&mut self, clock: SaveClock);

    /// The slides of the last build that succeeded by key, shared until a build changes the
    /// slide count or the key or slide layout at an index.
    fn slide_keys(&self) -> &Arc<SlideKeys>;

    /// What reading the builds' changes cost so far.
    fn change_work(&self) -> ChangeWork;

    /// [`Session::view_pptx_stepping_unlocked`] that shows the slide at `start` before the rest
    /// of the deck is built ([`Session::view_files_preview`]).
    ///
    /// # Errors
    ///
    /// As [`Session::view_pptx_unlocked`].
    async fn view_pptx_preview_unlocked(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> Result<(Self, Option<Completion>), DocError>;

    /// [`Session::view_files_stepping`] that shows the slide at `start` before the rest of the
    /// deck is built: the session holds the preview, and the completion, when there is one
    /// (a preview that does not build is followed by the build of the whole at once, which
    /// reports what keeps the deck from building), makes the rest. A `start` past the last
    /// slide is the last slide.
    async fn view_files_preview(
        files: Files,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> (Self, Option<Completion>);

    /// Hides the slides at `slides` from the slide show (`hidden`) or shows them there again,
    /// writing the change where the deck lives, and builds again. A slide already so is left
    /// as it is. Refused when the current sources do not build ([`SessionError::Unbuilt`]),
    /// when a slide's state is not written on the slide's own element
    /// ([`SlidesError::Hidden`]), and for a deck folder another session writes
    /// ([`SessionError::Locked`]).
    fn set_slides_hidden(
        &mut self,
        slides: &BTreeSet<usize>,
        hidden: bool,
    ) -> Result<Saved, SessionError>;

    /// Applies `edits` in order to the ink of the slide at `slide`, writing the change where
    /// the deck lives, and builds again. Refused when the current sources do not build
    /// ([`SessionError::Unbuilt`]), when the slide's source does not hold the ink where the
    /// edit reaches it ([`SlidesError::Ink`]), when the package cannot take it
    /// ([`SlidesError::InkPackage`]), and for a deck folder another session writes
    /// ([`SessionError::Locked`]).
    fn set_slide_ink(&mut self, slide: usize, edits: &[InkEdit]) -> Result<InkSaved, SessionError>;

    /// Applies each slide's edits to its ink as one step of the history: one undo takes the
    /// whole change back. Each slide's change is the one [`Session::set_slide_ink`] makes of
    /// the same edits (the same InkML part and ink element); the deck is built once, which
    /// builds again the slides whose sources changed. Refused, with nothing changed, as
    /// [`Session::set_slide_ink`] refuses any of the slides, and for a session that only views
    /// its deck ([`SessionError::Viewing`]), which keeps ink slide by slide. A slide named twice
    /// takes both lists of edits, in the order given.
    fn set_ink_of_slides(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<Vec<String>, SessionError>;

    /// The changes of the files each slide's ink edits make, as [`Session::set_ink_of_slides`]
    /// makes them, without making them: for an owner that makes them one step of its own history
    /// (the editor's command table). Refused as [`Session::set_ink_of_slides`] refuses, with
    /// nothing changed, a session that only views its deck included.
    fn ink_edit_changes(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<Vec<Change>, SessionError>;

    /// Writes the ink of the PPTX file the session views on a thread of its own from now on:
    /// [`Session::set_slide_ink`] answers once the sources take the edit and the slide is
    /// built, and `done` is called, from the writer's thread, after each write. What a deck
    /// folder or a deck in memory takes is written where the edit is answered as before.
    #[cfg(not(target_arch = "wasm32"))]
    fn write_ink_in_background(&mut self, done: Waker);

    /// Reads what the background writes ended with: the edits they made good are let go, and
    /// when one failed, the edits not yet written are rolled back and the deck is built once;
    /// the loss waits for [`Session::take_ink_lost`]. Does not wait.
    #[cfg(not(target_arch = "wasm32"))]
    fn settle_ink_writes(&mut self);

    /// Waits for the background writes to end, then [`Session::settle_ink_writes`].
    #[cfg(not(target_arch = "wasm32"))]
    fn finish_ink_writes(&mut self);

    /// The loss the last settled writes left, once: the edits of a ticket from [`InkLost::from`]
    /// on are no longer in the sources, the build or the file.
    #[cfg(not(target_arch = "wasm32"))]
    fn take_ink_lost(&mut self) -> Option<InkLost>;

    /// Whether a background write dropped the file's digital signature since the last call,
    /// once: the edit that began it was answered as kept in the file ([`Saved::File`]).
    #[cfg(not(target_arch = "wasm32"))]
    fn take_ink_signature_dropped(&mut self) -> bool;

    /// How many ink edits were answered and are not in the file yet.
    #[cfg(not(target_arch = "wasm32"))]
    fn unwritten_ink(&self) -> usize;

    /// Writes the changes this session holds in memory only into the PPTX package it was
    /// opened from and returns the package: the ink edits and the slides hidden from the show,
    /// each written as a file is written ([`typeslides_pptx::set_slide_ink`]), the time it is saved
    /// when the session has a clock ([`Session::date_saves`]), every other
    /// entry as it was stored. `Written::warnings` names what the write lost: a digital
    /// signature over a part it changed is dropped. A package protected with a password comes
    /// back protected with the same password, its salts and keys filled from `random`; the
    /// session reads no randomness itself, so the owner gives bytes from the platform's source
    /// (`random` is not called for a package that is not protected). Afterwards
    /// [`Session::package_changed`] is false until the next change.
    ///
    /// # Errors
    ///
    /// [`SlidesError::NoPackage`] for a session that did not open a PPTX package from memory
    /// (a package read from a file is written as it changes); [`SlidesError::Unverified`] for a
    /// protected package opened though its integrity check failed, which holds changes; the
    /// package refusing a change as
    /// [`SlidesError::InkPackage`] or [`SlidesError::Package`].
    fn export_package(
        &mut self,
        random: &mut dyn FnMut(&mut [u8]),
    ) -> Result<Written, SessionError>;

    /// Whether the session opened a PPTX package from memory, which [`Session::export_package`]
    /// writes its changes into.
    #[must_use]
    fn holds_package(&self) -> bool;

    /// Whether the package [`Session::export_package`] would write differs from the one its last
    /// export wrote, the opened one before the first: an ink edit undone and a slide hidden and
    /// shown again are no change. False for a session that holds no package from memory.
    #[must_use]
    fn package_changed(&self) -> bool;
}

impl SlidesSession for Session {
    fn from_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        <Session as SlidesOps>::from_files(files, entry, fonts)
    }

    async fn view_files_stepping(
        files: Files,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Self {
        <Session as SlidesOps>::view_files_stepping(files, entry, fonts, progress).await
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError> {
        <Session as SlidesOps>::open(root, fonts)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        <Session as SlidesOps>::open_following(root, fonts, progress)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn view(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError> {
        <Session as SlidesOps>::view(root, fonts)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn view_following(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        <Session as SlidesOps>::view_following(root, fonts, progress)
    }

    #[cfg(target_arch = "wasm32")]
    async fn open_browser(
        folder: BrowserFolder,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, SessionError> {
        <Session as SlidesOps>::open_browser(folder, fonts, progress).await
    }

    fn view_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        <Session as SlidesOps>::view_files(files, entry, fonts)
    }

    fn view_pptx(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
    ) -> Result<Self, DocError> {
        <Session as SlidesOps>::view_pptx(origin, limits, fonts)
    }

    fn view_pptx_following(
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        <Session as SlidesOps>::view_pptx_following(origin, limits, fonts, progress)
    }

    fn view_pptx_unlocked(
        origin: PackageOrigin,
        limits: &ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        <Session as SlidesOps>::view_pptx_unlocked(origin, limits, unlocking, fonts, progress)
    }

    async fn view_pptx_stepping(
        origin: PackageOrigin,
        limits: ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        <Session as SlidesOps>::view_pptx_stepping(origin, limits, fonts, progress).await
    }

    async fn view_pptx_stepping_unlocked(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
    ) -> Result<Self, DocError> {
        <Session as SlidesOps>::view_pptx_stepping_unlocked(
            origin, limits, unlocking, fonts, progress,
        )
        .await
    }

    fn package(&self) -> Option<&Arc<PackageNames>> {
        <Session as SlidesOps>::package(self)
    }

    fn name_package(&mut self, file: &str) {
        SlidesOps::name_package(self, file)
    }

    fn date_saves(&mut self, clock: SaveClock) {
        self.slides_mut().clock = Some(clock);
    }

    fn slide_keys(&self) -> &Arc<SlideKeys> {
        <Session as SlidesOps>::slide_keys(self)
    }

    fn change_work(&self) -> ChangeWork {
        <Session as SlidesOps>::change_work(self)
    }

    async fn view_pptx_preview_unlocked(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> Result<(Self, Option<Completion>), DocError> {
        <Session as SlidesOps>::view_pptx_preview_unlocked(
            origin, limits, unlocking, fonts, progress, start,
        )
        .await
    }

    async fn view_files_preview(
        files: Files,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> (Self, Option<Completion>) {
        <Session as SlidesOps>::view_files_preview(files, entry, fonts, progress, start).await
    }

    fn set_slides_hidden(
        &mut self,
        slides: &BTreeSet<usize>,
        hidden: bool,
    ) -> Result<Saved, SessionError> {
        HiddenOps::set_slides_hidden(self, slides, hidden)
    }

    fn set_slide_ink(&mut self, slide: usize, edits: &[InkEdit]) -> Result<InkSaved, SessionError> {
        InkOps::set_slide_ink(self, slide, edits)
    }

    fn set_ink_of_slides(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<Vec<String>, SessionError> {
        InkOps::set_ink_of_slides(self, slides)
    }

    fn ink_edit_changes(
        &mut self,
        slides: &[(usize, &[InkEdit])],
    ) -> Result<Vec<Change>, SessionError> {
        InkOps::edited_ink_changes(self, slides).map(|(changes, _)| changes)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_ink_in_background(&mut self, done: Waker) {
        InkOps::write_ink_in_background(self, done)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn settle_ink_writes(&mut self) {
        <Session as InkOps>::settle_ink_writes(self)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn finish_ink_writes(&mut self) {
        <Session as InkOps>::finish_ink_writes(self)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn take_ink_lost(&mut self) -> Option<InkLost> {
        <Session as InkOps>::take_ink_lost(self)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn take_ink_signature_dropped(&mut self) -> bool {
        <Session as InkOps>::take_ink_signature_dropped(self)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn unwritten_ink(&self) -> usize {
        <Session as InkOps>::unwritten_ink(self)
    }

    fn export_package(
        &mut self,
        random: &mut dyn FnMut(&mut [u8]),
    ) -> Result<Written, SessionError> {
        HeldOps::export_package(self, random)
    }

    fn holds_package(&self) -> bool {
        <Session as HeldOps>::holds_package(self)
    }

    fn package_changed(&self) -> bool {
        <Session as HeldOps>::package_changed(self)
    }
}
