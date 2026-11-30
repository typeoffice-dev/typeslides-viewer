//! The presentation's part of `stepped`.

use crate::AppCore;
use crate::recent::presentation_name;
use crate::refusal::{OpenRefusal, SlidesRefusal};
use crate::stepped::Completing;
use crate::stepped::defers;
use crate::unlocking::UnlockingCore;
use crate::{Viewer, reason};
use egui::Context;
use slideglance_session::SlidesSession;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use typecore_panels::stepping::completion_budget;
use typecore_registry::steps::step;
use typecore_session::BuildState;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

impl Viewer {
    /// Runs the first build in steps for a frame's budget; shows the presentation once it
    /// ended, or why it could not be made.
    pub(crate) fn step_open(&mut self, ctx: &Context) {
        let Some(open) = &mut self.app.stepped else {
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
            if let Some(reading) = &mut self.app.reading {
                reading.progress = state;
            }
            ctx.request_repaint();
            return;
        };
        let Some(open) = self.app.stepped.take() else {
            return;
        };
        match ended {
            Ok((mut session, completion)) => {
                if let Some(file) = &open.package {
                    session.name_package(file);
                }
                self.open(session);
                if let Some(completion) = completion {
                    self.app.completing = Some(Completing {
                        completion,
                        wanted: vec![open.start],
                    });
                    self.go_to(open.start);
                }
                let (name, kind) = open.chosen;
                if let Some((_, unlocking)) = &open.locked {
                    self.tell_if_repaired(unlocking, name.clone());
                }
                self.app.named = Some(presentation_name(Path::new(&name), kind));
            }
            Err(e) => match open.locked {
                Some((from, unlocking)) => self.refuse_package(&e, from, unlocking),
                None => self.refuse(OpenRefusal::from(SlidesRefusal::UnreadablePptx {
                    reason: reason::doc_error(&e),
                })),
            },
        }
        ctx.request_repaint();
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
        let Some(completing) = &mut self.app.completing else {
            return true;
        };
        completing.wanted.push(index);
        self.rejump();
        true
    }

    /// Builds the slides wanted so far again ([`Session::jump`]) and starts the rest again: for a
    /// slide wanted, and for faces that arrived while the slide shown waits for them.
    fn rejump(&mut self) {
        let Some(completing) = self.app.completing.take() else {
            return;
        };
        let wanted = completing.wanted.clone();
        let Some(session) = &mut self.app.session else {
            return;
        };
        let jumped = session.jump(completing.completion, &wanted);
        crate::take_shown(
            &mut self.app.shown,
            session,
            self.app.l10n.language(),
            self.app.new_shown,
        );
        self.app.completion_waiting_since = None;
        match jumped {
            Some(completion) => self.app.completing = Some(Completing { completion, wanted }),
            None => self.slides.frameless.completed = true,
        }
        // A slide that waited for faces is drawn again, whether or not the build changed it.
        self.slides.deck_view.canvas.cache_mut().retry_failed();
        self.forget_ahead();
        self.rebuilt(true);
    }

    /// Runs the rest of the build of the presentation shown for a frame's budget; shows it once
    /// it ended, and builds the deck again when faces arrived meanwhile.
    pub(crate) fn step_completion(&mut self, ctx: &Context) {
        if self.app.completing.is_none() {
            return;
        }
        // Faces that arrived while the slide shown waits for them are laid out in a build of the
        // slides wanted, which the rest does not wait for.
        if self.slides.faces_late && self.slides.frameless.drawing {
            self.slides.faces_late = false;
            self.rejump();
            ctx.request_repaint();
            return;
        }
        // A step cannot be cut short, and when the preview stood in for slide modules the first
        // of them evaluates those: the slide shown first is drawn before it starts, for at most
        // [`COMPLETION_WAIT_SECONDS`] seconds (a slide waiting for a font is not waited for longer).
        let waits = self.app.completing.as_ref().is_some_and(|completing| {
            completing.completion.has_stand_ins() && !completing.completion.has_started()
        });
        let now = ctx.input(|i| i.time);
        if defers(
            waits,
            self.slides.frameless.drawing,
            &mut self.app.completion_waiting_since,
            now,
        ) {
            ctx.request_repaint();
            return;
        }
        let Some(completing) = &mut self.app.completing else {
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
        self.app.completing = None;
        self.app.completion_waiting_since = None;
        if let Some(session) = &mut self.app.session {
            session.finish(done);
            crate::take_shown(
                &mut self.app.shown,
                session,
                self.app.l10n.language(),
                self.app.new_shown,
            );
        }
        self.rebuilt(true);
        self.slides.frameless.completed = true;
        if std::mem::take(&mut self.slides.faces_late) {
            self.faces_arrived();
        }
        ctx.request_repaint();
    }
}

impl Viewer {
    /// Whether the slide `index` (kept within the deck) is built whole: always, once the rest of
    /// the presentation is built; before, only the slide shown first and those asked for since.
    #[must_use]
    pub fn slide_is_built(&self, index: usize) -> bool {
        let Some(completing) = &self.app.completing else {
            return true;
        };
        let last = self.slide_count().saturating_sub(1);
        completing.wanted.contains(&index.min(last))
    }
}
