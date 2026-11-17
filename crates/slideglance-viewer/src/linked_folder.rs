//! A presentation a link opens in a show when the presentation shown was given as files rather
//! than opened from a path (viewer.md 「연결된 프레젠테이션」): a browser page's picked or dropped
//! folder, or a folder of files an app hands the viewer in memory.
//!
//! Such a viewer holds only the files it was given. A link plays a presentation only when it names
//! a `pptx` or `ppsx` among the files of the folder shown, by a path inside that folder
//! (`slideglance_panels::show::link_target::in_folder`); its bytes are read from the presentation's
//! own files, built between the frames within [`crate::READ_LIMITS`] and played as a show of its
//! own, as a file on the disk is. A link from a PPTX file given alone, or to a file outside the
//! folder, reaches no file the viewer was given and keeps what the viewer does for every other
//! file link. A linked presentation that cannot be read, one encrypted with a password among them,
//! is told on the status line; no password is asked for a linked presentation here.
//!
//! The linked presentation is read only: its session is the viewer's alone, never written, and
//! nothing of it reaches the session of the presentation shown.
//!
//! Bound: [`slideglance_panels::show::LINKED_DEPTH`] sessions, one per linked show, and one
//! build under way; the linked package's bytes are copied once from the folder's files into its
//! build.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use egui::Context;
use slideglance_doc::DocError;
use slideglance_l10n::{Args, Message};
use slideglance_panels::Shown;
use slideglance_panels::show::link_target::{in_folder, plays, slide_named};
use slideglance_panels::show::{LINKED_DEPTH, LinkRequest, LinkedShow};
use slideglance_pptx::{PackageOrigin, Unlocking};
use slideglance_session::{Session, Snapshot};

use crate::stepped::step_for_a_frame;
use crate::{READ_LIMITS, Viewer, keys, reason, render_language};

/// A linked presentation being built between the frames.
struct Building {
    build: Pin<Box<dyn Future<Output = Result<Session, DocError>>>>,
    /// Its path below the folder shown.
    path: String,
    /// The slide to start on, from 0.
    slide: usize,
}

/// The linked shows of a viewer given its files: the session of each, by its path below the
/// folder shown, in the order of the shared stack, and the one being built.
#[derive(Default)]
pub(crate) struct LinkedFolder {
    sessions: Vec<(Session, String)>,
    building: Option<Building>,
}

impl LinkedFolder {
    /// Whether a linked show of the folder stands.
    pub(crate) fn holds(&self) -> bool {
        !self.sessions.is_empty()
    }
}

/// The folder below the folder shown that a path below it stands in.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The file below the folder shown and the slide (from 1) `request` names, a link read beside
/// the presentation at `base` (a path below the folder, empty for the presentation shown), when it
/// names a presentation the show plays.
fn named_in_folder(request: &LinkRequest, base: &str) -> Option<(String, Option<u32>)> {
    let (link, slide) = match request {
        LinkRequest::File { file } => (file.as_str(), None),
        LinkRequest::Presentation { file, slide } => (file.as_str(), *slide),
        _ => return None,
    };
    let (file, slide) = match slide_named(link) {
        Some((file, named)) => (file, named.or(slide)),
        None => (link, slide),
    };
    let joined = match folder_of(base) {
        "" => file.to_owned(),
        folder => format!("{folder}/{file}"),
    };
    let path = in_folder(&joined)?;
    plays(Path::new(&path)).then_some((path, slide))
}

impl Viewer {
    /// Plays the presentation `request` names when it is a file of the folder shown the show
    /// plays; says whether it was taken. A link pressed while one is built, or past the depth,
    /// opens nothing and the status line says why.
    pub(crate) fn open_linked_in_folder(&mut self, request: &LinkRequest) -> bool {
        let base = self
            .linked_folder
            .sessions
            .last()
            .map_or("", |(_, path)| path.as_str());
        let Some((path, slide)) = named_in_folder(request, base) else {
            return false;
        };
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        let Ok(bytes) = session.files().read(&path) else {
            return false;
        };
        if self.linked_folder.building.is_some() {
            return true;
        }
        if self.linked_folder.sessions.iter().any(|(_, p)| *p == path) {
            // A presentation already playing is not opened again; the one on top goes to its
            // first slide.
            if self
                .linked_folder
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
        self.linked_folder.building = Some(Building {
            build: Box::pin(build),
            path,
            slide: slide.map_or(0, |s| s.saturating_sub(1) as usize),
        });
        true
    }

    /// Whether a linked presentation of the folder is being built.
    #[must_use]
    pub fn linked_building(&self) -> bool {
        self.linked_folder.building.is_some()
    }

    /// Runs the build of the linked presentation for a frame's budget; plays it once built, or
    /// says on the status line why it could not be.
    pub(crate) fn step_linked(&mut self, ctx: &Context) {
        let Some(building) = &mut self.linked_folder.building else {
            return;
        };
        let Some(ended) = step_for_a_frame(building.build.as_mut(), ctx) else {
            ctx.request_repaint();
            return;
        };
        let Some(Building { path, slide, .. }) = self.linked_folder.building.take() else {
            return;
        };
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let unreadable = Message::new(
            keys::VIEWER_LINK_UNREADABLE,
            Args::new().text("name", name.as_str()),
        );
        match ended {
            Ok(mut session) => {
                let snapshot = Snapshot::take(&mut session, reason::doc_error);
                let shown = Shown::new(snapshot, render_language(self.l10n.language()));
                let linked = LinkedShow::new(shown, name, slide, self.images.clone());
                // The show on screen stops where it stands under the linked one.
                self.with_show(None, |cx| cx.cover_show());
                if self.linked.push(linked).is_err() {
                    return;
                }
                self.linked_folder.sessions.push((session, path));
                let view = self.view;
                let start = self.show_start();
                self.with_show(None, |cx| cx.set_view(view, &start));
                // A presentation whose first build made no deck has no show to play.
                if !self.linked.top().is_some_and(LinkedShow::running) {
                    self.linked_folder_ended();
                    self.notify(unreadable);
                }
            }
            Err(_) => self.notify(unreadable),
        }
        ctx.request_repaint();
    }

    /// The linked show of the folder on top ended: its session goes.
    pub(crate) fn linked_folder_ended(&mut self) {
        self.linked.pop();
        self.linked_folder.sessions.pop();
    }

    /// Every linked show of the folder and the build under way go.
    pub(crate) fn forget_linked_folder(&mut self) {
        self.linked_folder.sessions.clear();
        self.linked_folder.building = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link of the folder shown names a presentation of the folder by a path inside it, read
    /// beside the linked presentation that holds it; a slide after `#` or by `slideindex` is kept.
    #[test]
    fn a_link_names_a_presentation_of_the_folder_by_a_path_inside_it() {
        let file = |f: &str| LinkRequest::File { file: f.to_owned() };
        assert_eq!(
            named_in_folder(&file("talks/other.pptx"), ""),
            Some(("talks/other.pptx".to_owned(), None))
        );
        assert_eq!(
            named_in_folder(&file("third.pptx#-1,2,"), "talks/other.pptx"),
            Some(("talks/third.pptx".to_owned(), Some(2)))
        );
        assert_eq!(
            named_in_folder(&file("../outside.pptx"), ""),
            None,
            "outside the folder"
        );
        assert_eq!(named_in_folder(&file("/abs/other.pptx"), ""), None);
        assert_eq!(
            named_in_folder(&file("notes.txt"), ""),
            None,
            "no presentation"
        );
        assert_eq!(
            named_in_folder(
                &LinkRequest::Presentation {
                    file: "other.ppsx".to_owned(),
                    slide: Some(3)
                },
                ""
            ),
            Some(("other.ppsx".to_owned(), Some(3)))
        );
    }
}
