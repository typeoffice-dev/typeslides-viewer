//! What a product gives the session that owns its documents: the memoized build of its
//! documents, its authoring queries, the folder it keeps beside a document, and the rules a
//! session reads a build with. The session holds it as `Arc<dyn SessionProduct>`, so no
//! session type takes the product as a parameter.

use std::any::Any;

use typecore_doc::{Built, Changed, Memo, Sources};
use typecore_lang::ProductLang;
use typecore_registry::part::PartChanges;
use typecore_registry::variants::VariantChoices;

use crate::DocumentFolder;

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
}
