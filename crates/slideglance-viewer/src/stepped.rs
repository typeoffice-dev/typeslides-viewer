//! The web's first build of a presentation run between frames (viewer.md 「웹」 읽는 중): the
//! browser has no thread to spare, so the session's first build runs in steps
//! ([`Session::view_files_stepping`], [`Session::view_pptx_stepping`]), [`STEP_BUDGET`] of
//! them a frame ([`IDLE_STEP_BUDGET`] while the window gets no input), and the status line and the slide area show its step and its slide count
//! meanwhile, as the desktop's 「빌드하는 중」 does. The steps are the build run at once, so
//! what it makes is the same; an edit's build is not stepped.
//!
//! A presentation opened with a slide first ([`Viewer::open_bytes_from`]) is shown once that
//! slide is built, from a preview of the deck ([`Session::view_pptx_preview_unlocked`]); the
//! rest of the deck is built after it ([`Completing`]), a step at a time between the frames
//! as the first build is, and replaces the preview as an incremental build does: the slides
//! that differ are drawn again and the slide shown, which the preview had built, is not.
//!
//! Bound: one build in steps, holding the session it makes until it ends; a presentation
//! chosen meanwhile drops it.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use egui::Context;
use slideglance_doc::steps::step;
use slideglance_doc::{BuildProgress, DocError};
use slideglance_pptx::Unlocking;
use slideglance_session::{BuildState, Completion, Session};
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

use crate::recent::{RecentKind, presentation_name};
use crate::refusal::OpenRefusal;
use crate::shown::Shown;
use crate::unlocking::LockedFrom;
use crate::{Viewer, reason};

/// The time a frame gives the build: half a 60 Hz frame, the rest left to drawing.
pub const STEP_BUDGET: Duration = Duration::from_millis(8);

/// The frames the rest of a build waits for the slide shown first to be drawn.
const COMPLETION_WAIT_FRAMES: u32 = 30;

/// The time a frame gives the rest of the build while the window gets no input.
pub const IDLE_STEP_BUDGET: Duration = Duration::from_millis(32);

/// What a first build in steps makes: the session, and when it holds a preview, the rest of
/// the build.
pub(crate) type Opened = (Session, Option<Completion>);

/// The rest of the build of a presentation whose preview is shown.
pub(crate) struct Completing {
    completion: Completion,
}

/// A first build running in steps, and what the presentation it makes is named.
pub(crate) struct SteppedOpen {
    build: Pin<Box<dyn Future<Output = Result<Opened, DocError>>>>,
    /// The slide shown first.
    start: usize,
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
        build: impl Future<Output = Result<Opened, DocError>> + 'static,
        start: usize,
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
            start,
            progress,
            chosen,
            package,
            locked,
        });
    }

    /// Runs the first build in steps for a frame's budget; shows the presentation once it
    /// ended, or why it could not be made.
    pub(crate) fn step_open(&mut self, ctx: &Context) {
        let Some(open) = &mut self.stepped else {
            return;
        };
        let until = Instant::now() + completion_budget(ctx);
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
            Ok((mut session, completion)) => {
                if let Some(file) = &open.package {
                    session.name_package(file);
                }
                self.open(session);
                if let Some(completion) = completion {
                    self.completing = Some(Completing { completion });
                    self.go_to(open.start);
                }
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

    /// Runs the rest of the build of the presentation shown for a frame's budget; shows it once
    /// it ended, and builds the deck again when faces arrived meanwhile.
    pub(crate) fn step_completion(&mut self, ctx: &Context) {
        if self.completing.is_none() {
            return;
        }
        // A step cannot be cut short, and when the preview stood in for slide modules the first
        // of them evaluates those: the slide shown first is drawn before it starts, for at most
        // [`COMPLETION_WAIT_FRAMES`] frames (a slide waiting for a font is not waited for longer).
        let stood_in = self
            .completing
            .as_ref()
            .is_some_and(|completing| completing.completion.has_stand_ins());
        if stood_in && self.frame.drawing && self.completion_waited < COMPLETION_WAIT_FRAMES {
            self.completion_waited += 1;
            ctx.request_repaint();
            return;
        }
        let Some(completing) = &mut self.completing else {
            return;
        };
        let until = Instant::now() + completion_budget(ctx);
        let done = loop {
            if let Some(done) = completing.completion.step() {
                break done;
            }
            if Instant::now() >= until {
                ctx.request_repaint();
                return;
            }
        };
        self.completing = None;
        self.completion_waited = 0;
        if let Some(session) = &mut self.session {
            session.finish(done);
            self.shown = Some(Shown::of(session));
        }
        self.rebuilt(true);
        self.frame.completed = true;
        if std::mem::take(&mut self.faces_late) {
            self.faces_arrived();
        }
        ctx.request_repaint();
    }
}

/// The time a frame gives the rest of a presentation's build: [`STEP_BUDGET`], more while the
/// person gives the window no input.
fn completion_budget(ctx: &Context) -> Duration {
    let idle = ctx.input(|i| i.events.is_empty() && !i.pointer.is_moving());
    if idle { IDLE_STEP_BUDGET } else { STEP_BUDGET }
}

#[cfg(test)]
mod tests {
    use egui::{Event, pos2};

    use super::*;

    fn budget_of(events: Vec<Event>) -> Duration {
        let ctx = Context::default();
        ctx.input_mut(|input| input.events.extend(events));
        completion_budget(&ctx)
    }

    /// A frame with no input gives the build more of its time than one the person is using.
    #[test]
    fn a_frame_without_input_gives_the_build_more_time() {
        assert_eq!(budget_of(Vec::new()), IDLE_STEP_BUDGET);
        assert_eq!(
            budget_of(vec![Event::PointerMoved(pos2(10.0, 10.0))]),
            STEP_BUDGET
        );
        assert!(IDLE_STEP_BUDGET > STEP_BUDGET);
    }
}
