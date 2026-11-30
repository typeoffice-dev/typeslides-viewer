//! The presentation's session on a thread of its own: what the thread opens ([`Opening`]) and the
//! presentation's own changes the window asks of it ([`SlidesThread`]), each run on the session
//! in the order asked and answered as a [`SlidesEvent`] in [`Event::Product`].

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use slideglance_doc::InkEdit;
use slideglance_font::AppFonts;
use typecore_doc::DocError;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{ReadLimits, Unlocking};
#[cfg(doc)]
use typecore_session::Event;
use typecore_session::{OpenError, Opener, Session, SessionThread};

use crate::{SlidesEvent, SlidesSession};

/// What the thread opens.
#[derive(Clone, Debug)]
pub enum Opening {
    /// A deck folder, viewed ([`Session::view`]).
    Folder(PathBuf),
    /// A deck folder, opened to write it under its write lock ([`Session::open`]); refused
    /// with the holder named when another session writes it
    /// (`SessionError::Locked`).
    Write(PathBuf),
    /// A PPTX file, imported within these limits ([`Session::view_pptx`]).
    Pptx(PathBuf, ReadLimits),
    /// A PPTX file that may be encrypted with a password, decrypted with what the
    /// [`Unlocking`] holds and imported within these limits ([`Session::view_pptx_unlocked`]).
    PptxUnlocked(PathBuf, ReadLimits, Unlocking),
}

impl Opening {
    /// What opens it on the session's thread, measured in `fonts`.
    pub fn opener(self, fonts: Option<Arc<AppFonts>>) -> Opener {
        Box::new(move |progress| match self {
            Opening::Folder(root) => {
                Session::view_following(&root, fonts, Some(progress)).map_err(OpenError::Session)
            }
            Opening::Write(root) => {
                Session::open_following(&root, fonts, Some(progress)).map_err(OpenError::Session)
            }
            Opening::Pptx(file, limits) => Session::view_pptx_following(
                PackageOrigin::File(file),
                &limits,
                fonts,
                Some(progress),
            )
            .map_err(OpenError::Doc),
            Opening::PptxUnlocked(file, limits, unlocking) => Session::view_pptx_unlocked(
                PackageOrigin::File(file),
                &limits,
                &unlocking,
                fonts,
                Some(progress),
            )
            .map_err(OpenError::Doc),
        })
    }
}

/// The presentation's part of a session thread.
pub trait SlidesThread: Sized {
    /// Starts a thread that opens `opening` measured in `fonts`, saying the deck's problems
    /// with `describe`; it reports [`Event::Opened`] first.
    ///
    /// # Errors
    ///
    /// The thread could not be started.
    fn start(
        opening: Opening,
        fonts: Option<Arc<AppFonts>>,
        describe: fn(&DocError) -> Self::Problem,
    ) -> Result<Self, std::io::Error>;

    /// What the window is told the deck's problems as.
    type Problem;

    /// Hides the slides at `slides` from the slide show (`hidden`) or shows them there again
    /// ([`SlidesSession::set_slides_hidden`]); the thread answers [`SlidesEvent::Hidden`].
    fn set_slides_hidden(&self, slides: BTreeSet<usize>, hidden: bool);

    /// Applies `edits` to the ink of the slide at `slide` ([`SlidesSession::set_slide_ink`]);
    /// the thread answers [`SlidesEvent::Ink`].
    fn set_slide_ink(&self, slide: usize, edits: Vec<InkEdit>);
}

impl<P: Send + 'static> SlidesThread for SessionThread<P> {
    type Problem = P;

    fn start(
        opening: Opening,
        fonts: Option<Arc<AppFonts>>,
        describe: fn(&DocError) -> P,
    ) -> Result<Self, std::io::Error> {
        SessionThread::spawn(opening.opener(fonts), describe)
    }

    fn set_slides_hidden(&self, slides: BTreeSet<usize>, hidden: bool) {
        self.run_product(Box::new(move |session| {
            let result = session.set_slides_hidden(&slides, hidden);
            let kept = result.is_ok();
            let report = SlidesEvent::Hidden {
                slides,
                hidden,
                result,
            };
            (Box::new(report), kept)
        }));
    }

    fn set_slide_ink(&self, slide: usize, edits: Vec<InkEdit>) {
        self.run_product(Box::new(move |session| {
            let result = session.set_slide_ink(slide, &edits);
            let kept = result.is_ok();
            let report = SlidesEvent::Ink {
                slide,
                edits,
                result,
            };
            (Box::new(report), kept)
        }));
    }
}
