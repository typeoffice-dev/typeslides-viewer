//! The presentations a link plays in a show when the presentation shown was given as a folder of
//! files rather than opened from a path on the disk (viewer.md 「연결된 프레젠테이션」): a browser
//! page's folder, or a folder of files an app holds in memory. Both apps read them through this
//! one reader; which file a link names is the shared show's to say
//! (`slideglance_panels::show::linked_folder`).
//!
//! The app reads the linked package's bytes from the presentation's own files and hands them
//! here; the reader builds it in steps, which the app runs between its frames, within
//! [`typecore_session::READ_LIMITS`], and keeps the session it made for the show the app plays of it. No
//! password is asked for a linked presentation here: one that cannot be read, one encrypted with
//! a password among them, comes back refused.
//!
//! The linked presentation is read only: its session is the reader's alone, never written, and
//! nothing of it reaches the session of the presentation shown.
//!
//! Bound: one session for each linked presentation the app keeps ([`LinkedFolder::pop`] lets the
//! top one go) and one build under way; the linked package's bytes are copied once from the
//! folder's files into its build.

use crate::SlidesSession;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use slideglance_font::AppFonts;
use typecore_doc::DocError;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;

use typecore_session::READ_LIMITS;
use typecore_session::Session;
use typecore_session::Snapshot;

/// The build of a linked presentation, run in steps.
pub type FolderBuild = Pin<Box<dyn Future<Output = Result<Session, DocError>>>>;

/// A linked presentation being built.
struct Building<P> {
    build: FolderBuild,
    /// Its path below the folder shown.
    path: String,
    /// The slide to start on, from 0.
    slide: usize,
    describe: fn(&DocError) -> P,
}

/// What building a linked presentation of the folder came to.
pub enum FolderRead<P> {
    /// It was built: its first build, the file at `path` below the folder, to be played from the
    /// slide `slide` (from 0). Its session is kept on top of the reader's.
    Opened {
        snapshot: Box<Snapshot<P>>,
        path: String,
        slide: usize,
    },
    /// It could not be built: the file at `path` below the folder.
    Refused { path: String },
}

/// The linked presentations of a folder an app keeps: the session of each, by its path below the
/// folder shown, the bottom one first, and the one being built.
pub struct LinkedFolder<P> {
    sessions: Vec<(Session, String)>,
    building: Option<Building<P>>,
}

impl<P> Default for LinkedFolder<P> {
    fn default() -> Self {
        LinkedFolder {
            sessions: Vec::new(),
            building: None,
        }
    }
}

impl<P> LinkedFolder<P> {
    /// Whether a linked presentation of the folder is kept.
    #[must_use]
    pub fn holds(&self) -> bool {
        !self.sessions.is_empty()
    }

    /// Whether a linked presentation of the folder is being built.
    #[must_use]
    pub fn building(&self) -> bool {
        self.building.is_some()
    }

    /// The path below the folder of the linked presentation on top.
    #[must_use]
    pub fn top_path(&self) -> Option<&str> {
        self.sessions.last().map(|(_, path)| path.as_str())
    }

    /// Where the presentation at `path` (below the folder shown) already plays: `Some(true)` when
    /// it is the linked one on top, `Some(false)` when it stands under it, `None` when it is kept
    /// as no linked presentation.
    #[must_use]
    pub fn playing(&self, path: &str) -> Option<bool> {
        let i = self.sessions.iter().rposition(|(_, p)| p == path)?;
        Some(i + 1 == self.sessions.len())
    }

    /// Starts building the presentation `bytes` hold, the file at `path` below the folder shown,
    /// measured in `fonts`, to play it from the slide `slide` (from 0); its problems are said with
    /// `describe`. Nothing starts while another is being built.
    pub fn start(
        &mut self,
        (path, slide): (String, usize),
        bytes: &[u8],
        fonts: Option<Arc<AppFonts>>,
        describe: fn(&DocError) -> P,
    ) {
        if self.building.is_some() {
            return;
        }
        let origin = PackageOrigin::Memory(bytes.to_vec().into());
        let build = Session::view_pptx_stepping_unlocked(
            origin,
            READ_LIMITS,
            Unlocking::default(),
            fonts,
            None,
        );
        self.building = Some(Building {
            build: Box::pin(build),
            path,
            slide,
            describe,
        });
    }

    /// Runs the build under way through `step`, which steps it for the time the app gives it and
    /// answers what it ended with, or `None` while it goes on: what the build came to once it
    /// ended, `None` while it goes on or when none runs. A presentation built is kept on top.
    pub fn step(
        &mut self,
        step: impl FnOnce(&mut FolderBuild) -> Option<Result<Session, DocError>>,
    ) -> Option<FolderRead<P>> {
        let building = self.building.as_mut()?;
        let ended = step(&mut building.build)?;
        let Building {
            path,
            slide,
            describe,
            ..
        } = self.building.take()?;
        Some(match ended {
            Ok(mut session) => {
                let snapshot = Snapshot::take(&mut session, describe);
                self.sessions.push((session, path.clone()));
                FolderRead::Opened {
                    snapshot: Box::new(snapshot),
                    path,
                    slide,
                }
            }
            Err(_) => FolderRead::Refused { path },
        })
    }

    /// Lets the linked presentation on top go: its show ended.
    pub fn pop(&mut self) {
        self.sessions.pop();
    }

    /// Lets every linked presentation of the folder and the build under way go.
    pub fn clear(&mut self) {
        self.sessions.clear();
        self.building = None;
    }
}
