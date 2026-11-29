//! What a product gives the session that owns its documents: the memoized build of its
//! documents, its authoring queries, the folder it keeps beside a document, and the rules a
//! session reads a build with. The session holds it as `Arc<dyn SessionProduct>`, so no
//! session type takes the product as a parameter.

use std::any::Any;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;

use typecore_doc::{Built, Changed, DocError, FolderFace, Memo, Sources, UnreadFace};
use typecore_lang::ProductLang;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{ReadLimits, Unlocking};
use typecore_registry::part::PartChanges;
use typecore_registry::variants::VariantChoices;

#[cfg(not(target_arch = "wasm32"))]
use crate::Waker;
use crate::{DocumentFolder, Session};

/// A package imported into a document's files, with what the product keeps of the import
/// (TypeSlides: each slide's identifier in the package's slide list).
pub struct PackageImport {
    pub files: Sources,
    pub product: Box<dyn Any + Send>,
}

/// What a product gives a session.
pub trait SessionProduct: Send + Sync + 'static {
    /// An empty memoized build of the product's documents.
    fn new_memo(&self) -> Memo;

    /// What the authoring queries read of the product.
    fn lang(&self) -> &'static dyn ProductLang;

    /// What the product keeps in and beside a document folder.
    fn folder(&self) -> &'static DocumentFolder;

    /// The document path of the module a document is evaluated from.
    fn entry(&self) -> &'static str;

    /// Whether a build of `changed` reads the document's configuration again.
    fn reads_config(&self, changed: &Changed) -> bool;

    /// The document's variant settings as its configuration names them; none where it names
    /// none or does not read.
    fn variant_choices(&self, files: &Sources) -> VariantChoices;

    /// How many parts the screens count of `built` (TypeSlides: its slides).
    fn part_count(&self, built: &Built) -> usize;

    /// Whether `shown` and `kept` are the same build, so the parts the memo names fresh
    /// against `kept` are fresh against `shown`.
    fn same_build(&self, shown: &Built, kept: &Built) -> bool;

    /// What the product keeps of a session, empty: read back by the product with
    /// `downcast_mut`.
    fn new_state(&self) -> Box<dyn Any + Send>;

    /// Takes `new` after `old` into the product's `state`: the parts whose applied values may
    /// differ, and the parts whose drawing may differ. `fresh` names the parts the memo built
    /// fresh against `old` where it knows them.
    fn take_built(
        &self,
        state: &mut (dyn Any + Send),
        old: Option<&Built>,
        new: &Built,
        fresh: Option<&[usize]>,
    ) -> (PartChanges, PartChanges);

    /// The parts `memo`'s last build made fresh against the build it kept, by position.
    fn fresh_parts<'m>(&self, memo: &'m Memo) -> &'m [usize];

    /// Imports the package at `origin`, read within `limits` and opened with `unlocking`,
    /// into a document's files.
    ///
    /// # Errors
    ///
    /// Why the package could not be imported.
    fn import_package(
        &self,
        origin: PackageOrigin,
        limits: &ReadLimits,
        unlocking: &Unlocking,
    ) -> Result<PackageImport, DocError>;

    /// Takes what the product kept of an import of the package the session views again,
    /// after the file changed, into the product's `state`.
    fn take_import(&self, state: &mut (dyn Any + Send), import: Box<dyn Any + Send>);

    /// The refusal of a package whose integrity check was waived for bytes it no longer has.
    fn integrity_failed(&self) -> DocError;

    /// The faces of the fonts `built` asked for that were not read and those its folder
    /// supplies, for the screens to report.
    fn faces(&self, built: &Built) -> (Vec<UnreadFace>, Vec<FolderFace>);

    /// What the product adds to a snapshot of `session` ([`Snapshot::product`](crate::Snapshot::product)).
    fn snapshot_part(&self, session: &Session) -> Option<Arc<dyn Any + Send + Sync>>;

    /// Finishes the product's writes apart from the session before the package file the
    /// session views is imported again.
    #[cfg(not(target_arch = "wasm32"))]
    fn before_reimport(&self, session: &mut Session);

    /// Starts the product's work apart from a session that lives on a thread; `woke` is called
    /// each time a step of it ends, and the thread then settles it ([`SessionProduct::settle`]).
    #[cfg(not(target_arch = "wasm32"))]
    fn thread_started(&self, session: &mut Session, woke: Waker);

    /// Takes what the product's work apart from the session finished, without waiting.
    #[cfg(not(target_arch = "wasm32"))]
    fn settle(&self, session: &mut Session);

    /// The product's writes answered and not yet where the document lives; a thread that ends
    /// waits for them.
    #[cfg(not(target_arch = "wasm32"))]
    fn pending_writes(&self, session: &Session) -> usize;

    /// What the product's work apart from the session found that the window is told, each with
    /// whether the build after it is sent too.
    #[cfg(not(target_arch = "wasm32"))]
    fn reports(&self, session: &mut Session) -> Vec<(Box<dyn Any + Send>, bool)>;

    /// Whether `problem` refused a package file viewed because its integrity check failed for
    /// bytes the person's answer no longer covers.
    #[cfg(not(target_arch = "wasm32"))]
    fn integrity_refused(&self, problem: &DocError) -> bool;

    /// What the window is told of a package file viewed that was refused by its integrity check,
    /// to ask the person again.
    #[cfg(not(target_arch = "wasm32"))]
    fn unverified(&self, file: PathBuf, unlocking: Unlocking) -> Box<dyn Any + Send>;
}
