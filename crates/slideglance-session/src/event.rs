//! What a session tells the window that holds it, and the jobs the window asks it to run. These
//! build on every target: the desktop's session thread sends them, and a host that runs its
//! session on the screen's thread (the browser) queues the same events, so a window reads one
//! sequence wherever its session lives.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use slideglance_doc::{DocError, InkEdit, VariantSelection};
use slideglance_pptx::Unlocking;

use crate::snapshot::Snapshot;
use crate::{InkSaved, Saved, Session, SessionError};

/// How long the deck must go without a change before the session builds what changed, and
/// how often a browser host reads a local folder for changes made from outside.
pub const QUIET: Duration = Duration::from_millis(500);

/// The number a window gives a [`Job`] it asks a session to run, which the answer
/// ([`Event::Done`]) carries back.
pub type RequestId = u64;

/// A change a window asks a session to make, run on the session where it lives: what the job
/// reads of the session (the build, the files, the evaluation) is read there, and a job that
/// gives back a value sends it through a sender it holds (`std::sync::mpsc::Sender`).
pub type Job = Box<dyn FnOnce(&mut Session) -> Result<(), SessionError> + Send>;

/// Why a session could not open the deck.
#[derive(Debug)]
pub enum OpenError {
    /// The folder could not be read or watched.
    Session(SessionError),
    /// The PPTX file could not be imported.
    Doc(DocError),
}

/// What a session tells the window that holds it: on the desktop the session's thread
/// (`SessionThread`), in the browser the host that runs the session on the screen's thread.
pub enum Event<P> {
    /// The deck opened and built: its first snapshot, or why it did not open.
    Opened(Result<Snapshot<P>, OpenError>),
    /// A change from outside was built: the new snapshot.
    Built(Snapshot<P>),
    /// A change from outside waits until the window applies it (`SessionThread::hold`).
    Waiting,
    /// The watch failed; the deck stays as it was built.
    Failed(SessionError),
    /// The slides asked to be hidden or shown again (`SessionThread::set_slides_hidden`):
    /// where the change was kept, or why it was refused. A change kept is followed by the
    /// snapshot of its build ([`Event::Built`]).
    Hidden {
        slides: BTreeSet<usize>,
        hidden: bool,
        result: Result<Saved, SessionError>,
    },
    /// The PPTX file viewed changed on disk and fails its integrity check, which the person had
    /// waived for the bytes it had before: it is not imported, and the window asks again. The
    /// unlocking holds the password alone.
    Unverified { file: PathBuf, unlocking: Unlocking },
    /// The deck is built in another document variant (`SessionThread::set_variant`); the
    /// snapshot of its build follows ([`Event::Built`]).
    Variant(VariantSelection),
    /// A slide's ink asked to change (`SessionThread::set_slide_ink`): where the change was
    /// kept and the files it added, or why it was refused. A change kept is followed by the
    /// snapshot of its build ([`Event::Built`]).
    Ink {
        slide: usize,
        edits: Vec<InkEdit>,
        result: Result<InkSaved, SessionError>,
    },
    /// The PPTX file could not take ink edits the thread answered: every edit answered with a
    /// ticket of `from` on ([`InkSaved::ticket`]) is taken back from the deck and the build,
    /// and `reason` is why the file could not be written. Followed by the snapshot of the
    /// build without them ([`Event::Built`]).
    InkUnsaved { from: u64, reason: SessionError },
    /// A write of the PPTX file's ink dropped the digital signature the file carried, as
    /// PowerPoint drops it; the edits answered stand.
    InkSignatureDropped,
    /// The job asked with `id` ran (`SessionThread::run`, or a host running a [`Job`] on a
    /// session it holds): what it returned. A job that succeeded is followed by the snapshot
    /// of its build ([`Event::Built`]); until then the snapshot before is the one drawn.
    Done {
        id: RequestId,
        result: Result<(), SessionError>,
    },
}
