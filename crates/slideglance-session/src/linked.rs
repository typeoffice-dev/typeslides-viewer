//! The presentations a link opens in a show, read for the show of an app (viewer.md 「연결된
//! 프레젠테이션」): each on a session thread of its own ([`SessionThread`]), within the read limits
//! the app gives, and kept as read. The app plays each as a show of its own over its show and asks
//! the reader for nothing else; both apps read them through this one reader.
//!
//! A linked presentation is read only: its thread holds every change made on the disk from the
//! moment it opened, it is never written, and nothing of it reaches the session of the
//! presentation that linked it, its history or anything the app keeps of that presentation.
//!
//! Bound: one thread for each linked presentation the app keeps ([`LinkedReader::pop`] lets the
//! top one go) and one being read.

use crate::{Opening, SlidesThread};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use slideglance_font::AppFonts;
use typecore_doc::DocError;
use typecore_package::ReadLimits;
use typecore_package::Unlocking;

use typecore_session::SessionThread;
use typecore_session::Snapshot;
use typecore_session::Waker;
use typecore_session::{Event, OpenError};

/// A presentation being read.
struct Reading<P> {
    thread: SessionThread<P>,
    path: PathBuf,
    slide: usize,
    unlocking: Unlocking,
    waking: bool,
}

/// What reading a linked presentation came to.
pub enum LinkedRead<P> {
    /// It opened: its first build, to be played from the slide `slide` (from 0). Its thread is
    /// kept on top of the reader's.
    Opened {
        snapshot: Box<Snapshot<P>>,
        path: PathBuf,
        slide: usize,
    },
    /// It did not open: why, and what it was read with, so a password or a repair can read it
    /// again.
    Refused {
        error: OpenError,
        path: PathBuf,
        slide: usize,
        unlocking: Unlocking,
    },
}

/// The linked presentations an app keeps, the last one on top, and the one being read.
pub struct LinkedReader<P> {
    threads: Vec<(SessionThread<P>, PathBuf)>,
    reading: Option<Reading<P>>,
}

impl<P> Default for LinkedReader<P> {
    fn default() -> Self {
        LinkedReader {
            threads: Vec::new(),
            reading: None,
        }
    }
}

impl<P: Send + 'static> LinkedReader<P> {
    /// Whether a presentation is being read.
    #[must_use]
    pub fn reading(&self) -> bool {
        self.reading.is_some()
    }

    /// The file of the linked presentation on top.
    #[must_use]
    pub fn top_path(&self) -> Option<&Path> {
        self.threads.last().map(|(_, path)| path.as_path())
    }

    /// The files of the linked presentations kept, the bottom one first.
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.threads.iter().map(|(_, path)| path.as_path())
    }

    /// How many linked presentations are kept.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.threads.len()
    }

    /// Starts reading the presentation at `path` (resolved and checked by the app) within
    /// `limits`, measured in `fonts`, decrypted with `unlocking`, to play it from the slide
    /// `slide` (from 0); its problems are said with `describe`. Nothing starts while another is
    /// being read.
    ///
    /// # Errors
    ///
    /// The error of the thread that did not start.
    pub fn start(
        &mut self,
        path: PathBuf,
        slide: usize,
        reading: (ReadLimits, Unlocking),
        fonts: Option<Arc<AppFonts>>,
        describe: fn(&DocError) -> P,
    ) -> Result<(), std::io::Error> {
        if self.reading.is_some() {
            return Ok(());
        }
        let (limits, unlocking) = reading;
        let opening = Opening::PptxUnlocked(path.clone(), limits, unlocking.clone());
        let thread = SessionThread::start(opening, fonts, describe)?;
        self.reading = Some(Reading {
            thread,
            path,
            slide,
            unlocking,
            waking: false,
        });
        Ok(())
    }

    /// Takes what the threads reported: the answer of the presentation being read, when it came.
    /// The threads of the presentations kept report only changes they hold, which are let go;
    /// `waker` is called when the one being read has news.
    pub fn poll(&mut self, waker: impl FnOnce() -> Waker) -> Option<LinkedRead<P>> {
        for (thread, _) in &self.threads {
            let _ = thread.events();
        }
        let reading = self.reading.as_mut()?;
        if !reading.waking {
            reading.thread.set_waker(waker());
            reading.waking = true;
        }
        let opened = reading
            .thread
            .events()
            .into_iter()
            .find_map(|event| match event {
                Event::Opened(opened) => Some(opened),
                _ => None,
            })?;
        let Reading {
            thread,
            path,
            slide,
            unlocking,
            ..
        } = self.reading.take()?;
        Some(match opened {
            Ok(snapshot) => {
                // What changes on the disk while it is shown waits on its thread.
                thread.hold(true);
                self.threads.push((thread, path.clone()));
                LinkedRead::Opened {
                    snapshot: Box::new(snapshot),
                    path,
                    slide,
                }
            }
            Err(error) => LinkedRead::Refused {
                error,
                path,
                slide,
                unlocking,
            },
        })
    }

    /// Where the presentation at `path` (resolved) already plays: `Some(true)` when its show is
    /// the one on screen, `Some(false)` when it stands under it, `None` when it plays nowhere.
    /// `root` is the file of the presentation the app shows, when it was opened from a PPTX file.
    #[must_use]
    pub fn playing(&self, path: &Path, root: Option<&Path>) -> Option<bool> {
        let same = |other: &Path| std::fs::canonicalize(other).is_ok_and(|p| p == path);
        match self.threads.iter().rposition(|(_, p)| same(p)) {
            Some(i) => Some(i + 1 == self.threads.len()),
            None if root.is_some_and(same) => Some(self.threads.is_empty()),
            None => None,
        }
    }

    /// Lets the linked presentation on top go: its show ended.
    pub fn pop(&mut self) {
        self.threads.pop();
    }

    /// Lets every linked presentation and the one being read go.
    pub fn clear(&mut self) {
        self.threads.clear();
        self.reading = None;
    }
}
