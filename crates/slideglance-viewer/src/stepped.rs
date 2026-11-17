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
use crate::unlocking::LockedFrom;
use crate::{Viewer, reason};

/// The time a frame gives the build: half a 60 Hz frame, the rest left to drawing.
pub const STEP_BUDGET: Duration = Duration::from_millis(8);

/// The seconds the rest of a build waits for the slide shown first to be drawn.
const COMPLETION_WAIT_SECONDS: f64 = 1.5;

/// Whether the first step of the rest waits another frame: `stood_in` says it is the step that
/// evaluates the modules a preview stood in for, `drawing` that the slide shown is not drawn yet,
/// `since` when the waiting began (set by the first frame that waits, cleared when the wait ends)
/// and `now` the time. It waits at most [`COMPLETION_WAIT_SECONDS`].
fn defers(stood_in: bool, drawing: bool, since: &mut Option<f64>, now: f64) -> bool {
    if !stood_in || !drawing {
        return false;
    }
    let began = *since.get_or_insert(now);
    now - began < COMPLETION_WAIT_SECONDS
}

/// The time a frame gives the rest of the build while the window gets no input.
pub const IDLE_STEP_BUDGET: Duration = Duration::from_millis(32);

/// What a first build in steps makes: the session, and when it holds a preview, the rest of
/// the build.
pub(crate) type Opened = (Session, Option<Completion>);

/// The rest of the build of a presentation whose preview is shown.
pub(crate) struct Completing {
    completion: Completion,
    /// The slides built whole while the rest is built: the one shown first and those asked for
    /// since ([`Viewer::want_slide`]).
    wanted: Vec<usize>,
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
                    self.completing = Some(Completing {
                        completion,
                        wanted: vec![open.start],
                    });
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

    /// Whether the slide `index` (kept within the deck) is built whole: always, once the rest of
    /// the presentation is built; before, only the slide shown first and those asked for since.
    #[must_use]
    pub fn slide_is_built(&self, index: usize) -> bool {
        let Some(completing) = &self.completing else {
            return true;
        };
        let last = self.slide_count().saturating_sub(1);
        completing.wanted.contains(&index.min(last))
    }

    /// Wants the slide `index` (kept within the deck) built whole now, ahead of the rest of the
    /// presentation ([`Session::jump`]): the rest is dropped between two of its steps, a build
    /// of the slides wanted so far replaces the one shown, and the rest starts again. Costs that
    /// build (the engine holds the evaluation once the rest began, so a slide and the layout of
    /// the others empty) and what the rest had built, which it builds again. Nothing when the
    /// slide is built already. Answers whether the slide is built whole now.
    pub fn want_slide(&mut self, index: usize) -> bool {
        if self.slide_is_built(index) {
            return true;
        }
        let index = index.min(self.slide_count().saturating_sub(1));
        let Some(completing) = &mut self.completing else {
            return true;
        };
        completing.wanted.push(index);
        self.rejump();
        true
    }

    /// Builds the slides wanted so far again ([`Session::jump`]) and starts the rest again: for a
    /// slide wanted, and for faces that arrived while the slide shown waits for them.
    fn rejump(&mut self) {
        let Some(completing) = self.completing.take() else {
            return;
        };
        let wanted = completing.wanted.clone();
        let Some(session) = &mut self.session else {
            return;
        };
        let jumped = session.jump(completing.completion, &wanted);
        crate::take_shown(&mut self.shown, session, self.l10n.language());
        self.completion_waiting_since = None;
        match jumped {
            Some(completion) => self.completing = Some(Completing { completion, wanted }),
            None => self.frame.completed = true,
        }
        // A slide that waited for faces is drawn again, whether or not the build changed it.
        self.deck_view.canvas.cache_mut().retry_failed();
        self.forget_ahead();
        self.rebuilt(true);
    }

    /// Runs the rest of the build of the presentation shown for a frame's budget; shows it once
    /// it ended, and builds the deck again when faces arrived meanwhile.
    pub(crate) fn step_completion(&mut self, ctx: &Context) {
        if self.completing.is_none() {
            return;
        }
        // Faces that arrived while the slide shown waits for them are laid out in a build of the
        // slides wanted, which the rest does not wait for.
        if self.faces_late && self.frame.drawing {
            self.faces_late = false;
            self.rejump();
            ctx.request_repaint();
            return;
        }
        // A step cannot be cut short, and when the preview stood in for slide modules the first
        // of them evaluates those: the slide shown first is drawn before it starts, for at most
        // [`COMPLETION_WAIT_SECONDS`] seconds (a slide waiting for a font is not waited for longer).
        let waits = self.completing.as_ref().is_some_and(|completing| {
            completing.completion.has_stand_ins() && !completing.completion.has_started()
        });
        let now = ctx.input(|i| i.time);
        if defers(
            waits,
            self.frame.drawing,
            &mut self.completion_waiting_since,
            now,
        ) {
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
        self.completion_waiting_since = None;
        if let Some(session) = &mut self.session {
            session.finish(done);
            crate::take_shown(&mut self.shown, session, self.l10n.language());
        }
        self.rebuilt(true);
        self.frame.completed = true;
        if std::mem::take(&mut self.faces_late) {
            self.faces_arrived();
        }
        ctx.request_repaint();
    }
}

/// Steps `build` for the time a frame gives a build ([`completion_budget`]); what it ended with,
/// or `None` while it goes on.
pub(crate) fn step_for_a_frame<T>(
    build: Pin<&mut (dyn Future<Output = T> + '_)>,
    ctx: &Context,
) -> Option<T> {
    let until = Instant::now() + completion_budget(ctx);
    let mut build = build;
    loop {
        if let Some(ended) = step(build.as_mut()) {
            return Some(ended);
        }
        if Instant::now() >= until {
            return None;
        }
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

    /// The first step of the rest after a preview with stand-ins waits for the slide shown first
    /// to be drawn, for at most [`COMPLETION_WAIT_SECONDS`]; a drawn slide, a preview with no
    /// stand-in, a step that ran already, or a slide asked for (which ends the wait for the one
    /// shown before: the jump clears it) do not wait.
    #[test]
    fn the_first_step_waits_for_the_slide_shown_first_to_be_drawn_for_a_while() {
        let mut since = None;
        // Waits while the slide is drawn, from the first frame that waits.
        assert!(defers(true, true, &mut since, 10.0));
        assert!(defers(
            true,
            true,
            &mut since,
            10.0 + COMPLETION_WAIT_SECONDS - 0.1
        ));
        // Not for longer than the limit.
        assert!(!defers(
            true,
            true,
            &mut since,
            10.0 + COMPLETION_WAIT_SECONDS
        ));
        // A slide that is drawn, or no stand-in, does not wait.
        let mut fresh = None;
        assert!(!defers(true, false, &mut fresh, 20.0));
        assert!(!defers(false, true, &mut fresh, 20.0));
        assert_eq!(
            fresh, None,
            "a step that does not wait does not start a wait"
        );
        // A jump clears `since`: the wait begins again for the slide asked for.
        let mut since = Some(10.0);
        since = since.filter(|_| false);
        assert!(defers(true, true, &mut since, 30.0));
        assert_eq!(since, Some(30.0));
    }

    /// A slide asked for while the first step of the rest waits for the slide shown first ends
    /// that wait: the rest starts again from its first step, which waits for the slide asked for.
    #[test]
    fn a_slide_asked_for_ends_the_wait_of_the_rest() {
        let dir = std::env::var_os("SLIDEGLANCE_FONTS").expect("SLIDEGLANCE_FONTS names the fonts");
        let fonts = std::sync::Arc::new(
            slideglance_font::AppFonts::checked(slideglance_font::DirectorySource::new(dir))
                .expect("the app fonts read a face"),
        );
        let files = slideglance_doc::read_folder(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../slideglance-canvas/tests/deck"),
        )
        .unwrap();
        let (session, completion) = slideglance_doc::steps::block_on(Session::view_files_preview(
            files,
            slideglance_doc::ENTRY,
            Some(fonts),
            None,
            0,
        ));
        let mut viewer = Viewer::default();
        viewer.open(session);
        viewer.completing = Some(Completing {
            completion: completion.expect("a rest"),
            wanted: vec![0],
        });
        viewer.completion_waiting_since = Some(5.0);
        let last = viewer.slide_count() - 1;
        assert!(viewer.want_slide(last));
        assert_eq!(viewer.completion_waiting_since, None);
        let completing = viewer.completing.as_ref().expect("the rest goes on");
        assert!(!completing.completion.has_started());
        assert_eq!(completing.wanted, vec![0, last]);
    }

    /// The first build in steps takes 8 ms of a frame the person is using (viewer.md 「읽는 중」: 한
    /// 프레임에는 8 ms까지 빌드한다), half of a 60 Hz frame.
    #[test]
    fn a_frame_the_person_is_using_gives_the_build_eight_milliseconds() {
        assert_eq!(STEP_BUDGET, Duration::from_millis(8));
        assert_eq!(
            budget_of(vec![Event::PointerMoved(pos2(10.0, 10.0))]),
            Duration::from_millis(8)
        );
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
