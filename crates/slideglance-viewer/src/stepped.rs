//! The web's first build of a presentation run between frames (viewer.md 「웹」 읽는 중): the
//! browser has no thread to spare, so the session's first build runs in steps
//! ([`Session::view_files_stepping`], [`Session::view_pptx_stepping`]), [`STEP_BUDGET`] of
//! them a frame, and the status line and the slide area show its step and its slide count
//! meanwhile, as the desktop's 「빌드하는 중」 does. The steps are the build run at once, so
//! what it makes is the same; an edit's build is not stepped.
//!
//! Bound: one build in steps, holding the session it makes until it ends; a presentation
//! chosen meanwhile drops it.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use egui::Context;
use slideglance_doc::steps::step;
use slideglance_doc::{BuildProgress, DocError};
use slideglance_pptx::Unlocking;
use slideglance_session::{BuildState, Session};
use web_time::Instant;

use crate::recent::{RecentKind, presentation_name};
use crate::refusal::OpenRefusal;
use crate::unlocking::LockedFrom;
use crate::{Viewer, reason};

/// The time a frame gives the build: half a 60 Hz frame, the rest left to drawing.
pub const STEP_BUDGET: Duration = Duration::from_millis(8);

/// A first build running in steps, and what the presentation it makes is named.
pub(crate) struct SteppedOpen {
    build: Pin<Box<dyn Future<Output = Result<Session, DocError>>>>,
    progress: Arc<BuildProgress>,
    /// The name it was chosen by and whether it is a folder.
    chosen: (String, RecentKind),
    /// The file name a package read from memory is named by.
    package: Option<String>,
    /// For a package, where it is read from and what it was opened with, so one that asks for
    /// its password waits for it ([`crate::unlocking`]).
    locked: Option<(LockedFrom, Unlocking)>,
}

impl Viewer {
    /// Starts the first build of a presentation chosen as `chosen` in steps; `build` makes its
    /// session reporting into `progress`. A build in steps running already is dropped.
    pub(crate) fn start_stepped(
        &mut self,
        build: impl Future<Output = Result<Session, DocError>> + 'static,
        progress: Arc<BuildProgress>,
        chosen: (String, RecentKind),
        package: Option<String>,
        locked: Option<(LockedFrom, Unlocking)>,
    ) {
        if let Some(reading) = &mut self.reading {
            reading.making = true;
        }
        self.stepped = Some(SteppedOpen {
            build: Box::pin(build),
            progress,
            chosen,
            package,
            locked,
        });
    }

    /// Runs the first build in steps for [`STEP_BUDGET`]; shows the presentation once it
    /// ended, or why it could not be made.
    pub(crate) fn step_open(&mut self, ctx: &Context) {
        let Some(open) = &mut self.stepped else {
            return;
        };
        let until = Instant::now() + STEP_BUDGET;
        let ended = loop {
            if let Some(ended) = step(open.build.as_mut()) {
                break Some(ended);
            }
            if Instant::now() >= until {
                break None;
            }
        };
        let Some(ended) = ended else {
            let state = BuildState::of(&open.progress);
            if let Some(reading) = &mut self.reading {
                reading.progress = state;
            }
            ctx.request_repaint();
            return;
        };
        let Some(open) = self.stepped.take() else {
            return;
        };
        match ended {
            Ok(mut session) => {
                if let Some(file) = &open.package {
                    session.name_package(file);
                }
                self.open(session);
                let (name, kind) = open.chosen;
                if let Some((_, unlocking)) = &open.locked {
                    self.tell_if_repaired(unlocking, name.clone());
                }
                self.named = Some(presentation_name(Path::new(&name), kind));
            }
            Err(e) => match open.locked {
                Some((from, unlocking)) => self.refuse_package(&e, from, unlocking),
                None => self.refuse(OpenRefusal::UnreadablePptx {
                    reason: reason::doc_error(&e),
                }),
            },
        }
        ctx.request_repaint();
    }
}
