//! A presentation a link opens in a show when the presentation shown was given as files rather
//! than opened from a path (viewer.md 「연결된 프레젠테이션」): a browser page's picked or dropped
//! folder, or a folder of files an app hands the viewer in memory. The shared show names the file
//! (`slideglance_panels::show::linked_folder`), the session's reader builds it
//! (`slideglance_session::LinkedFolder`); the viewer plays it and says on the status line what
//! goes wrong.
//!
//! A link plays a presentation only when it names a `pptx` or `ppsx` among the files of the folder
//! shown, by a path inside that folder. A link from a PPTX file given alone, or to a file outside
//! the folder, reaches no file the viewer was given and keeps what the viewer does for every other
//! file link. A linked presentation that cannot be read, one encrypted with a password among them,
//! is told on the status line; no password is asked for a linked presentation here.
//!
//! Bound: as the shared reader's, [`slideglance_panels::show::LINKED_DEPTH`] sessions and one
//! build under way.

use egui::Context;
use slideglance_panels::SlidesShownOf;
use slideglance_panels::show::linked_folder::named_in_folder;
use slideglance_panels::show::{LINKED_DEPTH, LinkRequest, LinkedShow};
use slideglance_session::FolderRead;
use typecore_l10n::{Args, Message};
use typecore_panels::shown::Shown;
use typecore_panels::stepping::step_for_a_frame;

use crate::Viewer;
use crate::keys;
use crate::reason;
use typecore_app::render_language;

/// The last segment of a path below the folder shown.
fn name_of(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

impl Viewer {
    /// Plays the presentation `request` names when it is a file of the folder shown the show
    /// plays; says whether it was taken. A link pressed while one is built, or past the depth,
    /// opens nothing and the status line says why.
    pub(crate) fn open_linked_in_folder(&mut self, request: &LinkRequest) -> bool {
        let base = self.slides.linked_folder.top_path().unwrap_or("");
        let Some((path, slide)) = named_in_folder(request, base) else {
            return false;
        };
        let Some(session) = self.app.session() else {
            return false;
        };
        let Ok(bytes) = session.files().read(&path) else {
            return false;
        };
        if self.slides.linked_folder.building() {
            return true;
        }
        if let Some(top) = self.slides.linked_folder.playing(&path) {
            // A presentation already playing is not opened again; the one on top goes to its
            // first slide.
            if top {
                self.step_to_end(false);
            }
            return true;
        }
        if !self.slides.linked.can_open() {
            self.notify(Message::new(
                keys::VIEWER_LINK_DEPTH,
                Args::new().number("count", LINKED_DEPTH as f64),
            ));
            return true;
        }
        let fonts = session.fonts().cloned();
        let slide = slide.map_or(0, |s| s.saturating_sub(1) as usize);
        self.slides
            .linked_folder
            .start((path, slide), &bytes, fonts, reason::doc_error);
        true
    }

    /// Whether a linked presentation of the folder is being built.
    #[must_use]
    pub fn linked_building(&self) -> bool {
        self.slides.linked_folder.building()
    }

    /// Runs the build of the linked presentation for a frame's budget; plays it once built, or
    /// says on the status line why it could not be.
    pub(crate) fn step_linked(&mut self, ctx: &Context) {
        if !self.slides.linked_folder.building() {
            return;
        }
        let Some(read) = self
            .slides
            .linked_folder
            .step(|build| step_for_a_frame(build.as_mut(), ctx))
        else {
            ctx.request_repaint();
            return;
        };
        let unreadable =
            |name: &str| Message::new(keys::VIEWER_LINK_UNREADABLE, Args::new().text("name", name));
        match read {
            FolderRead::Opened {
                snapshot,
                path,
                slide,
            } => {
                let name = name_of(&path);
                let shown = Shown::new(*snapshot, render_language(self.app.l10n().language()));
                let message = unreadable(&name);
                let linked = LinkedShow::new(shown, name, slide, self.slides.images.clone());
                // The show on screen stops where it stands under the linked one.
                self.with_show(None, |cx| cx.cover_show());
                if self.slides.linked.push(linked).is_err() {
                    self.slides.linked_folder.pop();
                    return;
                }
                let view = self.slides.view;
                let start = self.show_start();
                self.with_show(None, |cx| cx.set_view(view, &start));
                // A presentation whose first build made no deck has no show to play.
                if !self.slides.linked.top().is_some_and(LinkedShow::running) {
                    self.linked_folder_ended();
                    self.notify(message);
                }
            }
            FolderRead::Refused { path } => self.notify(unreadable(&name_of(&path))),
        }
        ctx.request_repaint();
    }

    /// The linked show of the folder on top ended: its session goes.
    pub(crate) fn linked_folder_ended(&mut self) {
        self.slides.linked.pop();
        self.slides.linked_folder.pop();
    }

    /// Every linked show of the folder and the build under way go.
    pub(crate) fn forget_linked_folder(&mut self) {
        self.slides.linked_folder.clear();
    }
}
