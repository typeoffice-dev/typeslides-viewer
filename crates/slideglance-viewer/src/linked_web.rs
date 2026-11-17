//! A presentation a link opens in a show, in a browser (viewer.md 「연결된 프레젠테이션」 웹).
//!
//! A page holds only what the person gave it: the files of the presentation folder picked or
//! dropped, or one PPTX file. A link plays a presentation only when it names a `pptx` or `ppsx`
//! among the files of the folder shown, by a path inside that folder
//! (`crate::linked_target::in_folder`); its bytes are read from the presentation's own files,
//! built between the frames within [`crate::READ_LIMITS`] and played as a show of its own, as on
//! the desktop. A link from a PPTX file opened alone, or to a file outside the folder, reaches no
//! file the page was given: the status line says so, as for every other file link. A linked
//! presentation that cannot be read, one encrypted with a password among them, is told on the
//! status line too; the page asks for no password for a linked presentation.
//!
//! Bound: [`slideglance_panels::show::LINKED_DEPTH`] sessions, one per linked show, and one
//! build under way.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use egui::Context;
use slideglance_doc::DocError;
use slideglance_doc::steps::step;
use slideglance_l10n::{Args, Message};
use slideglance_panels::Shown;
use slideglance_panels::show::{LINKED_DEPTH, LinkRequest, LinkedShow};
use slideglance_pptx::{PackageOrigin, Unlocking};
use slideglance_session::{Session, Snapshot};
use web_time::Instant;

use crate::linked_target::{in_folder, plays, slide_named};
use crate::stepped::completion_budget;
use crate::{READ_LIMITS, Viewer, keys, reason, render_language};

/// A linked presentation being built between the frames.
struct Building {
    build: Pin<Box<dyn Future<Output = Result<Session, DocError>>>>,
    /// Its path below the folder shown.
    path: String,
    /// The slide to start on, from 0.
    slide: usize,
}

/// The page's side of the linked shows: the session of each, by its path below the folder
/// shown, in the order of the shared stack, and the one being built.
#[derive(Default)]
pub(crate) struct LinkedWeb {
    sessions: Vec<(Session, String)>,
    building: Option<Building>,
}

/// The folder below the folder shown that a path below it stands in.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

impl Viewer {
    /// Plays the presentation `request` names when it is a file of the folder shown the show
    /// plays; says whether it was taken. A link pressed meanwhile, or past the depth, opens
    /// nothing and the status line says why.
    pub(crate) fn open_linked_web(&mut self, request: &LinkRequest) -> bool {
        let (link, slide) = match request {
            LinkRequest::File { file } => (file.as_str(), None),
            LinkRequest::Presentation { file, slide } => (file.as_str(), *slide),
            _ => return false,
        };
        let (file, slide) = match slide_named(link) {
            Some((file, named)) => (file, named.or(slide)),
            None => (link, slide),
        };
        // A link in a linked presentation is read beside it.
        let base = self
            .linked_web
            .sessions
            .last()
            .map_or("", |(_, path)| folder_of(path));
        let joined = match base.is_empty() {
            true => file.to_owned(),
            false => format!("{base}/{file}"),
        };
        let Some(path) = in_folder(&joined) else {
            return false;
        };
        if !plays(Path::new(&path)) {
            return false;
        }
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        let Ok(bytes) = session.files().read(&path) else {
            return false;
        };
        if self.linked_web.building.is_some() {
            return true;
        }
        if self.linked_web.sessions.iter().any(|(_, p)| *p == path) {
            // A presentation already playing is not opened again; the one on top goes to its
            // first slide.
            if self
                .linked_web
                .sessions
                .last()
                .is_some_and(|(_, p)| *p == path)
            {
                self.step_to_end(false);
            }
            return true;
        }
        if !self.linked.can_open() {
            self.notify(Message::new(
                keys::VIEWER_LINK_DEPTH,
                Args::new().number("count", LINKED_DEPTH as f64),
            ));
            return true;
        }
        let origin = PackageOrigin::Memory(bytes.to_vec().into());
        let fonts = session.fonts().cloned();
        let build = Session::view_pptx_stepping_unlocked(
            origin,
            READ_LIMITS,
            Unlocking::default(),
            fonts,
            None,
        );
        self.linked_web.building = Some(Building {
            build: Box::pin(build),
            path,
            slide: slide.map_or(0, |s| s.saturating_sub(1) as usize),
        });
        true
    }

    /// Runs the build of the linked presentation for a frame's budget; plays it once built, or
    /// says on the status line why it could not be.
    pub(crate) fn step_linked(&mut self, ctx: &Context) {
        let Some(building) = &mut self.linked_web.building else {
            return;
        };
        let until = Instant::now() + completion_budget(ctx);
        let ended = loop {
            if let Some(ended) = step(building.build.as_mut()) {
                break ended;
            }
            if Instant::now() >= until {
                ctx.request_repaint();
                return;
            }
        };
        let Some(Building { path, slide, .. }) = self.linked_web.building.take() else {
            return;
        };
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        match ended {
            Ok(mut session) => {
                let snapshot = Snapshot::take(&mut session, reason::doc_error);
                let shown = Shown::new(snapshot, render_language(self.l10n.language()));
                let linked = LinkedShow::new(shown, name, slide, self.images.clone());
                if self.linked.push(linked).is_err() {
                    return;
                }
                self.linked_web.sessions.push((session, path));
                let view = self.view;
                let start = self.show_start();
                self.with_show(None, |cx| cx.set_view(view, &start));
                // A presentation whose first build made no deck has no show to play.
                if !self.linked.top().is_some_and(LinkedShow::running) {
                    let name = self.linked_name().unwrap_or_default();
                    self.linked_web_ended();
                    self.notify(Message::new(
                        keys::VIEWER_LINK_UNREADABLE,
                        Args::new().text("name", name),
                    ));
                }
            }
            Err(error) => {
                // The page's log keeps why; the status line names the presentation.
                web_sys::console::warn_1(&format!("{path}: {error}").into());
                self.notify(Message::new(
                    keys::VIEWER_LINK_UNREADABLE,
                    Args::new().text("name", name),
                ));
            }
        }
        ctx.request_repaint();
    }

    /// The linked show on top ended: its session goes.
    pub(crate) fn linked_web_ended(&mut self) {
        self.linked.pop();
        self.linked_web.sessions.pop();
    }

    /// Every linked show and the build under way go.
    pub(crate) fn forget_linked_web(&mut self) {
        self.linked.clear();
        self.linked_web.sessions.clear();
        self.linked_web.building = None;
    }
}
