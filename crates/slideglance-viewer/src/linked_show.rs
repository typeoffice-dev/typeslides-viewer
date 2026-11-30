//! The viewer's host of the presentations a link opens in a show (viewer.md 「연결된
//! 프레젠테이션」): the shared reader (`slideglance_session::LinkedReader`) reads each, the shared
//! show plays it (`slideglance_panels::show::LinkedShows`), and the viewer answers what goes
//! wrong with its dialogs.
//!
//! A file link or a hyperlink whose file is a presentation the show plays, and a link to a slide
//! of one, is not asked about once its path is proven to lie on this computer's own disks: the
//! press opens it, as PowerPoint 16.114 does. The path goes through the same checks as every
//! linked file (`slideglance_panels::show::link_target`) and the package
//! through the same read limits as a presentation the person opens ([`crate::READ_LIMITS`]), on a
//! session thread of its own; one that asks for its password, fails its integrity check or needs
//! repair is answered with the dialogs a presentation opened by the person gets, and any other
//! failure with a link dialog that says why. The show that linked it stays on the linking slide
//! while the presentation is read; a press on another link meanwhile opens nothing.
//!
//! The linked presentation is read only: never written, never watched for changes the show takes,
//! never added to the recent list, and nothing of it reaches the session of the presentation
//! shown or what the viewer keeps of it. Its thread is let go when its show ends.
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
use slideglance_panels::SlidesShownOf;
use slideglance_panels::show::LinkedShow;
use slideglance_session::PPTX;
use slideglance_session::{LinkedRead, LinkedReader};
use typecore_l10n::Message;
use typecore_package::Unlocking;
use typecore_panels::shown::Shown;
use typecore_session::OpenError;

use crate::hosts::ViewerDialog;
use crate::links::{LinkDialog, link_folder};
use crate::recent::RecentKind;
use crate::unlocking::{LockedFrom, path_name};
use typecore_app::jobs::wake_window;

use crate::{READ_LIMITS, Viewer, reason, render_language};

/// The viewer's reader of linked presentations.
pub(crate) type LinkedSessions = LinkedReader<Message>;

impl Viewer {
    /// Whether a presentation is being read for a link pressed in the show.
    #[must_use]
    pub fn linked_reading(&self) -> bool {
        self.slides.linked_sessions.reading()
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
        if self.slides.linked_sessions.reading() {
            return;
        }
        // A presentation already playing is not opened again: a link to the one on top takes its
        // show to the first slide, one to a presentation under it opens nothing (measured in
        // PowerPoint 16.114: a presentation linking itself went to its first slide; a linked
        // presentation's link to the one that linked it left the linked show as it stood).
        let root = self
            .opened()
            .filter(|(_, kind)| *kind == PPTX)
            .map(|(p, _)| p.to_path_buf());
        match self.slides.linked_sessions.playing(&path, root.as_deref()) {
            Some(true) => {
                self.step_to_end(false);
                return;
            }
            Some(false) => return,
            None => {}
        }
        if !self.slides.linked.can_open() {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Depth));
            return;
        }
        let fonts = self.opening.fonts.clone();
        let slide = slide.map_or(0, |s| s.saturating_sub(1) as usize);
        let started = self.slides.linked_sessions.start(
            path.clone(),
            slide,
            (READ_LIMITS, unlocking),
            fonts,
            reason::doc_error,
        );
        if started.is_err() {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Unreadable {
                    name: path_name(&path),
                    reason: None,
                }));
        }
    }

    /// Takes what the reader reported: the presentation being read opens as a show of its own on
    /// top of the show, or is answered.
    pub(crate) fn follow_linked(&mut self, ctx: &Context) {
        let Some(read) = self
            .slides
            .linked_sessions
            .poll(|| Arc::new(wake_window(ctx)))
        else {
            return;
        };
        match read {
            LinkedRead::Opened {
                snapshot,
                path,
                slide,
            } => {
                let shown = Shown::new(*snapshot, render_language(self.l10n.language()));
                let linked =
                    LinkedShow::new(shown, path_name(&path), slide, self.slides.images.clone());
                // The show on screen stops where it stands under the linked one.
                self.with_show(None, |cx| cx.cover_show());
                if self.slides.linked.push(linked).is_err() {
                    self.slides.linked_sessions.pop();
                    self.hosts
                        .dialogs
                        .open(ViewerDialog::Link(LinkDialog::Depth));
                    return;
                }
                self.start_linked_show();
                // A presentation whose first build made no deck has no show to play: it is
                // taken off at once and told.
                if !self.slides.linked.top().is_some_and(LinkedShow::running) {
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
            LinkedRead::Refused {
                error: OpenError::Doc(error),
                path,
                slide,
                unlocking,
            } => {
                self.refuse_package(&error, LockedFrom::Linked { path, slide }, unlocking);
            }
            LinkedRead::Refused { path, .. } => {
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
        self.slides.linked.pop();
        self.slides.linked_sessions.pop();
    }

    /// Lets every linked show and the presentation being read go: the show of the presentation
    /// shown ended, or another presentation is shown.
    pub(crate) fn forget_linked_shows(&mut self) {
        self.slides.linked.clear();
        self.slides.linked_sessions.clear();
    }

    /// The file of the presentation whose show is on screen, and its kind: the linked
    /// presentation on top, or the presentation shown. Its media and captions are read beside it.
    pub(crate) fn presentation_on_screen(&self) -> Option<(PathBuf, RecentKind)> {
        match self.slides.linked_sessions.top_path() {
            Some(path) => Some((path.to_path_buf(), PPTX)),
            None => self.opened().map(|(p, k)| (p.to_path_buf(), k)),
        }
    }

    /// The folder a link in the show on screen is read in: the linked presentation's on top, or
    /// the presentation shown's.
    pub(crate) fn link_base(&self) -> Option<PathBuf> {
        match self.slides.linked_sessions.top_path() {
            Some(path) => path.parent().map(Path::to_path_buf),
            None => link_folder(self.opened()),
        }
    }
}
