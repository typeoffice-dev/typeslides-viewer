//! A presentation a link opened in a show, read by the viewer's own session and played by the
//! shared show as a show of its own (viewer.md 「연결된 프레젠테이션」,
//! `slideglance_panels::show::LinkedShows`).
//!
//! A file link or a hyperlink whose file is a presentation the show plays ([`plays`]), and a link
//! to a slide of one, is not asked about: the press opens it, as PowerPoint 16.114 does. The path
//! goes through the same checks as every linked file (`crate::link_target`) and the package
//! through the same read limits as a presentation the person opens ([`crate::READ_LIMITS`]), on a
//! session thread of its own; one that asks for its password, fails its integrity check or needs
//! repair is answered with the dialogs a presentation opened by the person gets, and any other
//! failure with a link dialog that says why. The show that linked it stays on the linking slide
//! while the presentation is read; a press on another link meanwhile opens nothing.
//!
//! The linked presentation is never written, watched for changes or added to the recent list.
//! Its session thread holds every change made on the disk and is let go when its show ends.
//!
//! Live editing: a linked show is no edit and is not edited. An edit of the presentation shown
//! made while a linked show runs reaches that presentation's own show and canvas only, through
//! `DeckView::rebuilt`; the linked show's canvas is its own and is not dropped.
//!
//! Bound: [`slideglance_panels::show::LINKED_DEPTH`] linked shows, each one session thread and
//! one snapshot; one presentation being read.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::Context;
use slideglance_l10n::Message;
use slideglance_panels::Shown;
use slideglance_panels::show::LinkedShow;
use slideglance_pptx::Unlocking;
use slideglance_session::{Event, OpenError, Opening, SessionThread};

use crate::hosts::ViewerDialog;
use crate::links::LinkDialog;
use crate::recent::RecentKind;
use crate::unlocking::{LockedFrom, path_name};
use crate::{READ_LIMITS, Viewer, reason, render_language, wake_window};

/// The presentation being read for a link.
struct Reading {
    thread: SessionThread<Message>,
    path: PathBuf,
    /// The slide to start on, from 0.
    slide: usize,
    unlocking: Unlocking,
    waking: bool,
}

/// The viewer's side of the linked shows: the session thread of each, in the order of the
/// shared stack, and the one being read.
#[derive(Default)]
pub(crate) struct LinkedSessions {
    threads: Vec<(SessionThread<Message>, PathBuf)>,
    reading: Option<Reading>,
}

impl LinkedSessions {
    /// The file of the linked show on top.
    pub(crate) fn top_path(&self) -> Option<&Path> {
        self.threads.last().map(|(_, path)| path.as_path())
    }

    /// Whether a presentation is being read for a link.
    pub(crate) fn reading(&self) -> bool {
        self.reading.is_some()
    }
}

impl Viewer {
    /// Whether a presentation is being read for a link pressed in the show.
    #[must_use]
    pub fn linked_reading(&self) -> bool {
        self.linked_sessions.reading()
    }

    /// Starts reading the presentation at `path`, checked and confirmed, to play it as a show
    /// of its own from the slide `slide` (from 1, as the link states it). Says why not with a
    /// link dialog when one more may not open or its thread does not start.
    pub(crate) fn open_linked_show(
        &mut self,
        path: PathBuf,
        slide: Option<u32>,
        unlocking: Unlocking,
    ) {
        if self.linked_sessions.reading() {
            return;
        }
        // A presentation already playing is not opened again: a link to the one on top takes its
        // show to the first slide, one to a presentation under it opens nothing (measured in
        // PowerPoint 16.114: a presentation linking itself went to its first slide; a linked
        // presentation's link to the one that linked it left the linked show as it stood).
        match self.playing(&path) {
            Some(true) => {
                self.step_to_end(false);
                return;
            }
            Some(false) => return,
            None => {}
        }
        if !self.linked.can_open() {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Depth));
            return;
        }
        let fonts = self.opening.fonts.clone();
        let opening = Opening::PptxUnlocked(path.clone(), READ_LIMITS, unlocking.clone());
        let Ok(thread) = SessionThread::start(opening, fonts, reason::doc_error) else {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Unreadable {
                    name: path_name(&path),
                    reason: None,
                }));
            return;
        };
        let slide = slide.map_or(0, |s| s.saturating_sub(1) as usize);
        self.linked_sessions.reading = Some(Reading {
            thread,
            path,
            slide,
            unlocking,
            waking: false,
        });
    }

    /// Takes what the linked presentations' threads reported: the one being read opens as a
    /// show of its own on top of the show, or is answered; the others' events are let go, as
    /// their changes on the disk are held.
    pub(crate) fn follow_linked(&mut self, ctx: &Context) {
        for (thread, _) in &self.linked_sessions.threads {
            let _ = thread.events();
        }
        let Some(reading) = &mut self.linked_sessions.reading else {
            return;
        };
        if !reading.waking {
            reading.thread.set_waker(Arc::new(wake_window(ctx)));
            reading.waking = true;
        }
        let mut answer = None;
        for event in reading.thread.events() {
            if let Event::Opened(opened) = event {
                answer = Some(opened);
            }
        }
        let Some(opened) = answer else {
            return;
        };
        let Some(Reading {
            thread,
            path,
            slide,
            unlocking,
            ..
        }) = self.linked_sessions.reading.take()
        else {
            return;
        };
        match opened {
            Ok(snapshot) => {
                // A linked presentation is shown as read: what changes on the disk meanwhile
                // waits on its thread until its show ends.
                thread.hold(true);
                let shown = Shown::new(snapshot, render_language(self.l10n.language()));
                let linked = LinkedShow::new(shown, path_name(&path), slide, self.images.clone());
                if self.linked.push(linked).is_err() {
                    self.hosts
                        .dialogs
                        .open(ViewerDialog::Link(LinkDialog::Depth));
                    return;
                }
                self.linked_sessions.threads.push((thread, path));
                self.start_linked_show();
                // A presentation whose first build made no deck has no show to play: it is
                // taken off at once and told.
                if !self.linked.top().is_some_and(LinkedShow::running) {
                    let name = self.linked_name().unwrap_or_default();
                    self.linked_show_ended();
                    self.hosts
                        .dialogs
                        .open(ViewerDialog::Link(LinkDialog::Unreadable {
                            name,
                            reason: None,
                        }));
                }
                ctx.request_repaint();
            }
            Err(OpenError::Doc(error)) => {
                self.refuse_package(&error, LockedFrom::Linked { path, slide }, unlocking);
            }
            Err(OpenError::Session(_)) => {
                self.hosts
                    .dialogs
                    .open(ViewerDialog::Link(LinkDialog::Unreadable {
                        name: path_name(&path),
                        reason: None,
                    }));
            }
        }
    }

    /// Starts the show of the linked presentation just put on top, in the view the show that
    /// linked it runs in.
    fn start_linked_show(&mut self) {
        let view = self.view;
        let start = self.show_start();
        self.with_show(None, |cx| cx.set_view(view, &start));
    }

    /// The linked show on top ended: it is taken off and its session let go, and the show under
    /// it is played again where it stood.
    pub(crate) fn linked_show_ended(&mut self) {
        self.linked.pop();
        self.linked_sessions.threads.pop();
    }

    /// Lets every linked show and the presentation being read go: the show of the presentation
    /// shown ended, or another presentation is shown.
    pub(crate) fn forget_linked_shows(&mut self) {
        self.linked.clear();
        self.linked_sessions.threads.clear();
        self.linked_sessions.reading = None;
    }

    /// Where the presentation at `path` (resolved) already plays: `Some(true)` when its show is
    /// the one on screen, `Some(false)` when it stands under it, `None` when it plays nowhere.
    fn playing(&self, path: &Path) -> Option<bool> {
        let same = |other: &Path| std::fs::canonicalize(other).is_ok_and(|p| p == path);
        let root = self
            .opened()
            .filter(|(_, kind)| *kind == RecentKind::Pptx)
            .is_some_and(|(p, _)| same(p));
        let threads = &self.linked_sessions.threads;
        match threads.iter().rposition(|(_, p)| same(p)) {
            Some(i) => Some(i + 1 == threads.len()),
            None if root => Some(threads.is_empty()),
            None => None,
        }
    }

    /// The presentation a link in the show on screen is read beside: the linked presentation
    /// on top, or the presentation shown.
    pub(crate) fn link_base(&self) -> Option<(&Path, RecentKind)> {
        match self.linked_sessions.top_path() {
            Some(path) => Some((path, RecentKind::Pptx)),
            None => self.opened(),
        }
    }
}
