//! A first build that shows some slides before the deck is built: the browser's open, which has
//! no thread to spare, shows the slide a host asked for as soon as it is built and builds the
//! others after, between its frames.
//!
//! The first step makes a preview ([`Memo::build_preview_stepping`]): the deck
//! with its slides, sections and links, built with the content of the slides wanted only. The
//! session shows those slides from it. The rest is a [`Completion`] the owner runs a step at a
//! time while it keeps showing the session; the build it ends with is made from the same memo,
//! takes the slides back and builds the others, and is what the build at once makes
//! ([`Session::finish`]). A slide wanted while the rest is built jumps the queue
//! ([`Session::jump`]): the rest is dropped between two steps, a preview of the slides wanted
//! so far is made, and the rest starts again.

use crate::product::SlidesOf;
use crate::product::slides_product;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use slideglance_font::AppFonts;
use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Memo;
use typecore_doc::{Files, Sources};
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_registry::BuildProgress;
use typecore_registry::part::PartChanges;
use typecore_registry::steps::step;
use typecore_session::SessionProduct;

use super::slides::held_of;
use super::{PackageNames, Session, Use, import_pptx};
use slideglance_doc::ENTRY;

/// Holds the memo a build runs on and gives it back where it was put when the build ends or is
/// dropped between two of its steps.
struct Lent {
    memo: Option<Memo>,
    home: Rc<RefCell<Option<Memo>>>,
}

impl Drop for Lent {
    fn drop(&mut self) {
        if let Some(memo) = self.memo.take() {
            *self.home.borrow_mut() = Some(memo);
        }
    }
}

/// The rest of a first build after its preview: the build of the whole deck, run a step at a
/// time by [`Completion::step`] and installed by [`Session::finish`].
pub struct Completion {
    build: Pin<Box<dyn Future<Output = Result<Built, DocError>>>>,
    home: Rc<RefCell<Option<Memo>>>,
    stand_ins: bool,
    started: bool,
}

/// What a [`Completion`] made, for [`Session::finish`] to install.
pub struct Completed {
    memo: Memo,
    built: Result<Built, DocError>,
}

impl Completion {
    /// Whether the preview evaluated slide modules as stand-ins, so the first step of the rest
    /// evaluates them as written: a step an owner that draws the slide shown first before it runs
    /// the rest does not make wait.
    pub fn has_stand_ins(&self) -> bool {
        self.stand_ins
    }

    /// Whether a step of the rest ran: the modules the preview stood in for are evaluated as
    /// written once it has.
    pub fn has_started(&self) -> bool {
        self.started
    }

    /// Runs the build until it yields; what it made once it ended.
    pub fn step(&mut self) -> Option<Completed> {
        let ended = step(self.build.as_mut());
        self.started = true;
        let built = ended?;
        let memo = self.home.take()?;
        Some(Completed { memo, built })
    }

    /// Drops the build between two of its steps and gives back the memo it ran on.
    fn cancel(self) -> Option<Memo> {
        let Completion { build, home, .. } = self;
        drop(build);
        home.take()
    }
}

impl Session {
    /// [`Session::view_files_stepping`] that shows the slide at `start` before the rest of the
    /// deck is built: the session holds the preview, and the completion, when there is one
    /// (a preview that does not build is followed by the build of the whole at once, which
    /// reports what keeps the deck from building), makes the rest. A `start` past the last
    /// slide is the last slide.
    pub async fn view_files_preview(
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

    /// [`Session::view_pptx_stepping_unlocked`] that shows the slide at `start` before the rest
    /// of the deck is built ([`Session::view_files_preview`]).
    ///
    /// # Errors
    ///
    /// As [`Session::view_pptx_unlocked`].
    pub async fn view_pptx_preview_unlocked(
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

    async fn with_sources_preview(
        product: Arc<dyn SessionProduct>,
        files: Sources,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
        using: Use,
    ) -> (Self, Option<Completion>) {
        let mut session = Session::unbuilt(product, files, entry, fonts, using);
        session.memo.set_progress(progress);
        session.read_variants();
        let completion = session.preview_and_completion(&[start], true).await;
        if completion.is_none() {
            // What keeps the deck from building is what the whole's build reports.
            session.build_stepping().await;
            session.memo.set_progress(None);
        }
        (session, completion)
    }

    /// Makes the preview of the slides at `wanted`, shows them as the session's build and hands
    /// the memo to the completion that makes the rest; `None` when the preview does not build,
    /// the memo then stays with the session.
    async fn preview_and_completion(
        &mut self,
        wanted: &[usize],
        stand_ins: bool,
    ) -> Option<Completion> {
        let stubbed = self.memo.work().modules_stubbed;
        let shown = self
            .memo
            .build_preview_stepping(
                &self.files,
                &self.entry,
                self.fonts.as_ref(),
                &Changed::All,
                &self.variant,
                wanted,
                stand_ins,
            )
            .await;
        let Ok(preview) = shown else {
            return None;
        };
        let stand_ins = self.memo.work().modules_stubbed > stubbed;
        self.install(Ok(preview));
        self.changed = Changed::Files(BTreeSet::new());
        let home = Rc::new(RefCell::new(None));
        let lent = Lent {
            memo: Some(std::mem::replace(&mut self.memo, self.product.new_memo())),
            home: Rc::clone(&home),
        };
        let files = self.files.clone();
        let entry = self.entry.clone();
        let fonts = self.fonts.clone();
        let selection = self.variant.clone();
        let build = async move {
            let mut lent = lent;
            let Some(memo) = lent.memo.as_mut() else {
                return Err(DocError::Model(Vec::new()));
            };
            memo.build_variant_stepping(
                &files,
                &entry,
                fonts.as_ref(),
                &Changed::Files(BTreeSet::new()),
                &selection,
            )
            .await
        };
        Some(Completion {
            build: Box::pin(build),
            home,
            stand_ins,
            started: false,
        })
    }

    /// Wants the slides at `wanted` built now, ahead of the rest of the deck: the rest
    /// `completion` makes is dropped between two of its steps, what it had built is built again
    /// after, and a preview of `wanted` replaces the build the session shows. Costs the preview
    /// (the engine already holds the evaluation once the rest began) and the rest's progress so
    /// far. Answers the completion that makes the rest now; `None` when the preview did not
    /// build, in which case the whole deck was built at once, and what it reports is the
    /// session's problem.
    pub fn jump(&mut self, completion: Completion, wanted: &[usize]) -> Option<Completion> {
        let stand_ins = !completion.started && completion.stand_ins;
        let memo = completion.cancel()?;
        self.memo = memo;
        let made = slideglance_doc::steps::block_on(self.preview_and_completion(wanted, stand_ins));
        if made.is_none() {
            slideglance_doc::steps::block_on(self.build_stepping());
            self.memo.set_progress(None);
        }
        made
    }

    /// Installs the build of the whole a [`Completion`] made as the session's build: what
    /// differs from the preview it replaces is what the next [`Session::take_drawn_changes`]
    /// reports, and a deck that does not build is the session's problem, as a first build that
    /// failed.
    pub fn finish(&mut self, done: Completed) {
        self.memo = done.memo;
        self.memo.set_progress(None);
        self.install(done.built);
        self.files.release();
    }

    /// Takes `built` as the session's build.
    fn install(&mut self, built: Result<Built, DocError>) {
        self.take_bakes(built.is_ok());
        match built {
            Ok(built) => {
                // A preview and the whole after it are each read from every file.
                self.fonts_stale = true;
                self.take_built(built, None);
            }
            Err(e) => {
                self.part_changes.merge(PartChanges::everything());
                self.drawn_changes.merge(PartChanges::everything());
                self.built = None;
                self.problem = Some(e);
            }
        }
        // A preview and the whole after it are each read from every file.
        self.update_source_index(None);
    }
}
