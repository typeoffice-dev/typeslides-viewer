//! The system's file dialogs: the open dialog 「열기」 asks for (`App::take_open_request`) and
//! the save dialog the PDF export's 「위치」 asks for (`App::take_location_request`).
//! The app has one host of them for all its windows, [`FileDialogs`] (viewer.md 「여러 창」
//! 대화상자): a window hands it what its app asked for after the app's frame, never inside
//! it ([`take_ask`]), and the host shows one dialog at a time without waiting for it, so every
//! window keeps drawing and answering screen readers while the dialog is up; a request made
//! meanwhile waits for it to close. On macOS the dialog is a sheet on the app's main window, so
//! the window that asked is brought forward first and the dialog is shown once it is in front. The user's answer goes back to the
//! window that asked on the first frame after it arrives ([`Answered`]); a window closed
//! meanwhile is not there to take it.

use std::collections::VecDeque;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context as TaskContext, Poll, Wake, Waker};

use eframe::egui::Context;
use rfd::AsyncFileDialog;
use typecore_app::App;
use typecore_app::export::LocationRequest;
use typecore_app::keys::VIEWER_OPEN_DIALOG_TITLE;

/// The answer of a dialog shown: the path the user chose, or `None` when they cancelled.
pub type Answer = Pin<Box<dyn Future<Output = Option<PathBuf>>>>;

/// What the system shows: each call starts a dialog and returns at once, with the answer to
/// come.
pub trait System {
    /// The open dialog titled `title`, its files named `filter`: a document folder or a
    /// document file.
    fn open(&self, title: &str, filter: &str) -> Answer;

    /// The save dialog `request` describes.
    fn save(&self, request: &LocationRequest) -> Answer;
}

/// The system's dialogs as `rfd` shows them, opening the files with `extensions` and the
/// folders whose entry module has the extension `entry`.
#[derive(Clone, Copy)]
pub struct Rfd {
    extensions: &'static [&'static str],
    #[cfg_attr(
        target_os = "macos",
        expect(dead_code, reason = "macOS's dialog picks the folder itself")
    )]
    entry: &'static str,
}

impl Rfd {
    /// The dialogs of an app that opens files with `extensions` and folders whose entry module
    /// has the extension `entry`.
    #[must_use]
    pub const fn new(extensions: &'static [&'static str], entry: &'static str) -> Self {
        Rfd { extensions, entry }
    }
}

impl System for Rfd {
    /// macOS picks a folder or a file in one dialog. The other desktops' dialogs pick a file
    /// or a folder, not both, so they pick a file: a document file, or a folder's entry module,
    /// which opens its folder (`App::open_path`).
    fn open(&self, title: &str, filter: &str) -> Answer {
        let dialog = AsyncFileDialog::new().set_title(title);
        #[cfg(target_os = "macos")]
        let picked = dialog
            .add_filter(filter, self.extensions)
            .pick_file_or_folder();
        #[cfg(not(target_os = "macos"))]
        let picked = {
            let mut extensions = self.extensions.to_vec();
            extensions.push(self.entry);
            dialog.add_filter(filter, &extensions).pick_file()
        };
        Box::pin(async move { picked.await.map(PathBuf::from) })
    }

    fn save(&self, request: &LocationRequest) -> Answer {
        let dialog = AsyncFileDialog::new()
            .set_title(&request.title)
            .set_file_name(&request.file_name)
            .add_filter("PDF", &["pdf"]);
        let dialog = match &request.folder {
            Some(folder) => dialog.set_directory(folder),
            None => dialog,
        };
        let chosen = dialog.save_file();
        Box::pin(async move { chosen.await.map(PathBuf::from) })
    }
}

/// A dialog a window asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The open dialog, with its title and the name of its files in the window's language.
    Open { title: String, filter: String },
    /// The save dialog of the PDF export.
    Location(LocationRequest),
}

/// What the user answered a dialog with: the path chosen, `None` when they cancelled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answered {
    Open(Option<PathBuf>),
    Location(Option<PathBuf>),
}

/// The dialog `app` asked for since the last call, if it did: the open dialog before the save
/// dialog when it asked for both.
pub fn take_ask(app: &mut App) -> Option<Ask> {
    if app.take_open_request() {
        let l10n = app.localizer();
        return Some(Ask::Open {
            title: l10n.text(VIEWER_OPEN_DIALOG_TITLE).as_str().to_owned(),
            filter: l10n
                .text(app.texts().open_dialog_filter)
                .as_str()
                .to_owned(),
        });
    }
    app.take_location_request().map(Ask::Location)
}

/// Which dialog a shown one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Open,
    Location,
}

/// The app's one host of the system's file dialogs, for windows named `W`.
///
/// Bound: one dialog shown, and one waiting request per window that asked while it is up (a
/// window asks again only after its app's frame, and an app keeps one request of each
/// kind).
pub struct FileDialogs<S, W> {
    system: S,
    shown: Option<(W, Kind, Answer)>,
    waiting: VecDeque<(W, Ask)>,
}

impl<S: System, W: Copy + PartialEq> FileDialogs<S, W> {
    /// The host showing `system`'s dialogs.
    pub fn new(system: S) -> Self {
        FileDialogs {
            system,
            shown: None,
            waiting: VecDeque::new(),
        }
    }

    /// Takes the dialog the window `window` asked for, shown when the one up closes.
    pub fn ask(&mut self, window: W, ask: Ask) {
        self.waiting.push_back((window, ask));
    }

    /// Forgets what the window `window` asked for: it closed.
    pub fn forget(&mut self, window: W) {
        self.waiting.retain(|(w, _)| *w != window);
    }

    /// Runs once a frame of the app's first window: shows the next dialog asked for when none is
    /// shown and its window is `ready` (in front, so the sheet goes on it), else names that
    /// window to bring forward first; and gives back the answer of the one shown once the user
    /// gave it, with the window that asked. The answer arriving asks `ctx` for a frame, which
    /// hands it over.
    pub fn update(
        &mut self,
        ctx: &Context,
        ready: impl Fn(W) -> bool,
    ) -> (Option<W>, Option<(W, Answered)>) {
        let mut opened = None;
        if self.shown.is_none()
            && let Some((window, _)) = self.waiting.front()
            && !ready(*window)
        {
            return (Some(*window), None);
        }
        if self.shown.is_none()
            && let Some((window, ask)) = self.waiting.pop_front()
        {
            let (kind, answer) = match &ask {
                Ask::Open { title, filter } => (Kind::Open, self.system.open(title, filter)),
                Ask::Location(request) => (Kind::Location, self.system.save(request)),
            };
            self.shown = Some((window, kind, answer));
            opened = Some(window);
        }
        let Some((window, kind, answer)) = &mut self.shown else {
            return (opened, None);
        };
        let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
        let Poll::Ready(chosen) = answer.as_mut().poll(&mut TaskContext::from_waker(&waker)) else {
            return (opened, None);
        };
        let answered = match kind {
            Kind::Open => Answered::Open(chosen),
            Kind::Location => Answered::Location(chosen),
        };
        let window = *window;
        self.shown = None;
        // The next request waits for the next frame, which this answer asks for.
        ctx.request_repaint();
        (opened, Some((window, answered)))
    }
}

/// Wakes the app when a dialog answers: a frame, which hands the answer over.
struct Repaint(Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}
