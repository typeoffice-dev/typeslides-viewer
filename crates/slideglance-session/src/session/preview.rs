//! A first build that shows one slide before the deck is built: the browser's open, which has
//! no thread to spare, shows the slide a host asked for as soon as it is built and builds the
//! others after, between its frames.
//!
//! The first step makes a preview ([`slideglance_doc::Memo::build_preview_stepping`]): the deck
//! with its slides, sections and links, built with the content of one slide only. The session
//! shows that slide from it. The rest is a [`Completion`] the owner runs a step at a time
//! while it keeps showing the session; the build it ends with is made from the same memo, takes
//! the slide back and builds the others, and is what the build at once makes
//! ([`Session::finish`]).

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use slideglance_doc::steps::step;
use slideglance_doc::{BuildProgress, Built, Changed, DocError, Files, Memo, Sources};
use slideglance_font::AppFonts;
use slideglance_pptx::{PackageOrigin, ReadLimits, Unlocking};

use super::{PackageNames, Session, held_of, import_pptx};
use crate::cache::PartChanges;

/// What the build of the whole makes, with the memo it was made from.
type Made = (Memo, Result<Built, DocError>);

/// The rest of a first build after its preview: the build of the whole deck, run a step at a
/// time by [`Completion::step`] and installed by [`Session::finish`].
pub struct Completion {
    build: Pin<Box<dyn Future<Output = Made>>>,
    stand_ins: bool,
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

    /// Runs the build until it yields; what it made once it ended.
    pub fn step(&mut self) -> Option<Completed> {
        step(self.build.as_mut()).map(|(memo, built)| Completed { memo, built })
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
        let (mut session, completion) = Session::with_sources_preview(
            Sources::from_files(files),
            entry,
            fonts,
            progress,
            start,
        )
        .await;
        session.viewing = true;
        (session, completion)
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
        let (mut session, completion) =
            Session::with_sources_preview(files, slideglance_doc::ENTRY, fonts, progress, start)
                .await;
        session.viewing = true;
        session.held = held;
        session.package = Some(Arc::new(PackageNames {
            file: String::new(),
            slide_ids,
        }));
        Ok((session, completion))
    }

    async fn with_sources_preview(
        files: Sources,
        entry: &str,
        fonts: Option<Arc<AppFonts>>,
        progress: Option<Arc<BuildProgress>>,
        start: usize,
    ) -> (Self, Option<Completion>) {
        let mut session = Session::unbuilt(files, entry, fonts);
        session.memo.set_progress(progress);
        session.read_variants();
        let shown = session
            .memo
            .build_preview_stepping(
                &session.files,
                &session.entry,
                session.fonts.as_ref(),
                &Changed::All,
                &session.variant,
                start,
            )
            .await;
        let Ok(preview) = shown else {
            // What keeps the deck from building is what the whole's build reports.
            session.build_stepping().await;
            session.memo.set_progress(None);
            return (session, None);
        };
        session.part_changes.merge(PartChanges::everything());
        session.drawn_changes.merge(PartChanges::everything());
        session.built = Some(preview);
        session.changed = Changed::Files(BTreeSet::new());
        let stand_ins = session.memo.work().modules_stubbed > 0;
        let memo = std::mem::take(&mut session.memo);
        let files = session.files.clone();
        let entry = session.entry.clone();
        let fonts = session.fonts.clone();
        let selection = session.variant.clone();
        let build = async move {
            let mut memo = memo;
            let built = memo
                .build_variant_stepping(
                    &files,
                    &entry,
                    fonts.as_ref(),
                    &Changed::Files(BTreeSet::new()),
                    &selection,
                )
                .await;
            (memo, built)
        };
        (
            session,
            Some(Completion {
                build: Box::pin(build),
                stand_ins,
            }),
        )
    }

    /// Installs the build a [`Completion`] made as the session's build: what differs from the
    /// preview it replaces is what the next [`Session::take_drawn_changes`] reports, and a
    /// deck that does not build is the session's problem, as a first build that failed.
    pub fn finish(&mut self, done: Completed) {
        self.memo = done.memo;
        self.memo.set_progress(None);
        match done.built {
            Ok(built) => {
                let old = self.built.take();
                let (changes, drawn) = match &old {
                    Some(old) => {
                        let applied = PartChanges::between(old, &built);
                        let drawn = PartChanges::drawn_between(old, &built, &applied);
                        (applied, drawn)
                    }
                    None => (PartChanges::everything(), PartChanges::everything()),
                };
                self.part_changes.merge(changes);
                self.drawn_changes.merge(drawn);
                self.built = Some(built);
                self.problem = None;
            }
            Err(e) => {
                self.part_changes.merge(PartChanges::everything());
                self.drawn_changes.merge(PartChanges::everything());
                self.built = None;
                self.problem = Some(e);
            }
        }
        self.files.release();
    }
}
