//! The system's file dialogs: the open dialog 「열기」 asks for (`viewer.take_open_request()`)
//! and the save dialog the PDF export's 「위치」 asks for (`viewer.take_location_request()`).
//! The app has one host of them for all its windows, [`FileDialogs`] (viewer.md 「여러 창」
//! 대화상자): a window hands it what its viewer asked for after the viewer's frame, never inside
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
use slideglance_session::PPTX_EXTENSIONS;
use slideglance_viewer::Viewer;
use slideglance_viewer::keys::{VIEWER_OPEN_DIALOG_FILTER, VIEWER_OPEN_DIALOG_TITLE};
use typecore_app::export::LocationRequest;

/// The answer of a dialog shown: the path the user chose, or `None` when they cancelled.
pub type Answer = Pin<Box<dyn Future<Output = Option<PathBuf>>>>;

/// What the system shows: each call starts a dialog and returns at once, with the answer to
/// come.
pub trait System {
    /// The open dialog titled `title`, its files named `filter`: a presentation folder or a
    /// PPTX file.
    fn open(&self, title: &str, filter: &str) -> Answer;

    /// The save dialog `request` describes.
    fn save(&self, request: &LocationRequest) -> Answer;
}

/// The system's dialogs as `rfd` shows them.
pub struct Rfd;

impl System for Rfd {
    /// macOS picks a folder or a file in one dialog. The other desktops' dialogs pick a file
    /// or a folder, not both, so they pick a file: a PPTX file, or a folder's deck module,
    /// which opens its folder (`viewer.open_path()`).
    fn open(&self, title: &str, filter: &str) -> Answer {
        let dialog = AsyncFileDialog::new().set_title(title);
        #[cfg(target_os = "macos")]
        let picked = dialog
            .add_filter(filter, &PPTX_EXTENSIONS)
            .pick_file_or_folder();
        #[cfg(not(target_os = "macos"))]
        let picked = {
            let mut extensions = PPTX_EXTENSIONS.to_vec();
            extensions.push("tsx");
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

/// The dialog `viewer` asked for since the last call, if it did: the open dialog before the
/// save dialog when it asked for both.
pub fn take_ask(viewer: &mut Viewer) -> Option<Ask> {
    if viewer.take_open_request() {
        let l10n = viewer.localizer();
        return Some(Ask::Open {
            title: l10n.text(VIEWER_OPEN_DIALOG_TITLE).as_str().to_owned(),
            filter: l10n.text(VIEWER_OPEN_DIALOG_FILTER).as_str().to_owned(),
        });
    }
    viewer.take_location_request().map(Ask::Location)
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
/// window asks again only after its viewer's frame, and a viewer keeps one request of each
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

    /// The windows whose requests wait for their turn, in the order they asked.
    #[cfg(test)]
    pub fn waiting_windows(&self) -> Vec<W> {
        self.waiting.iter().map(|(window, _)| *window).collect()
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

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use slideglance_viewer::commands::Command;
    use typecore_app::dispatch::DispatchCore;
    use typecore_commands::CoreCommand;

    use super::*;

    /// An answer the test gives when it chooses: pending until then.
    #[derive(Clone, Default)]
    struct Later(Rc<RefCell<Option<Option<PathBuf>>>>);

    impl Future for Later {
        type Output = Option<PathBuf>;

        fn poll(self: Pin<&mut Self>, _: &mut TaskContext<'_>) -> Poll<Self::Output> {
            match self.0.borrow_mut().take() {
                Some(chosen) => Poll::Ready(chosen),
                None => Poll::Pending,
            }
        }
    }

    /// A system that writes down each dialog it is asked for and answers it with `answer`.
    #[derive(Default)]
    struct Recording {
        asked: RefCell<Vec<String>>,
        answer: Later,
    }

    impl System for Rc<Recording> {
        fn open(&self, title: &str, _: &str) -> Answer {
            self.asked.borrow_mut().push(format!("open {title}"));
            Box::pin(self.answer.clone())
        }

        fn save(&self, request: &LocationRequest) -> Answer {
            self.asked
                .borrow_mut()
                .push(format!("save {}", request.file_name));
            Box::pin(self.answer.clone())
        }
    }

    /// 「열기」 is handed over after the frame that gave it and shown once, naming the window to
    /// bring forward; frames go on while it is up, and the path chosen goes back to the window
    /// that asked.
    #[test]
    fn the_open_dialog_is_shown_once_and_answers_the_window_that_asked() {
        let ctx = Context::default();
        let system = Rc::new(Recording::default());
        let mut dialogs = FileDialogs::new(Rc::clone(&system));
        let mut viewer = Viewer::default();
        viewer.answer_open();
        assert!(viewer.run(&ctx, Command::Core(CoreCommand::Open)));
        assert!(
            system.asked.borrow().is_empty(),
            "nothing shown inside the frame"
        );
        let ask = take_ask(&mut viewer).expect("the viewer asked for the open dialog");
        assert!(take_ask(&mut viewer).is_none(), "asked once");
        dialogs.ask(7, ask);

        assert_eq!(dialogs.update(&ctx, |_| true), (Some(7), None));
        assert_eq!(system.asked.borrow().len(), 1);
        for _ in 0..3 {
            assert_eq!(dialogs.update(&ctx, |_| true), (None, None));
        }
        assert_eq!(system.asked.borrow().len(), 1);

        let chosen = std::env::temp_dir().join("slideglance-dialogs-test");
        *system.answer.0.borrow_mut() = Some(Some(chosen.clone()));
        assert_eq!(
            dialogs.update(&ctx, |_| true),
            (None, Some((7, Answered::Open(Some(chosen)))))
        );
    }

    /// One dialog is up at a time: a second window's request waits for the first to close, and
    /// a window that closed meanwhile is forgotten.
    #[test]
    fn requests_of_several_windows_wait_their_turn() {
        let ctx = Context::default();
        let system = Rc::new(Recording::default());
        let mut dialogs = FileDialogs::new(Rc::clone(&system));
        let open = || Ask::Open {
            title: "열기".to_owned(),
            filter: "프레젠테이션".to_owned(),
        };
        dialogs.ask(1, open());
        dialogs.ask(2, open());
        dialogs.ask(3, open());
        assert_eq!(dialogs.update(&ctx, |_| true).0, Some(1));
        dialogs.forget(2);
        *system.answer.0.borrow_mut() = Some(None);
        assert_eq!(
            dialogs.update(&ctx, |_| true),
            (None, Some((1, Answered::Open(None))))
        );
        assert_eq!(dialogs.update(&ctx, |_| true).0, Some(3));
        assert_eq!(system.asked.borrow().len(), 2);
    }

    /// A sheet opens on the window that asked and only once that window is in front: until then
    /// the host names the window to bring forward and shows nothing; then it is shown once.
    #[test]
    fn a_dialog_waits_for_its_window_to_be_in_front_and_is_shown_once_it_is() {
        let ctx = Context::default();
        let system = Rc::new(Recording::default());
        let mut dialogs = FileDialogs::new(Rc::clone(&system));
        dialogs.ask(
            4,
            Ask::Open {
                title: "열기".to_owned(),
                filter: "프레젠테이션".to_owned(),
            },
        );
        for _ in 0..3 {
            assert_eq!(
                dialogs.update(&ctx, |window| window == 9),
                (Some(4), None),
                "the window is named to come forward"
            );
            assert!(system.asked.borrow().is_empty(), "nothing is shown yet");
        }
        assert_eq!(dialogs.update(&ctx, |window| window == 4), (Some(4), None));
        assert_eq!(system.asked.borrow().len(), 1, "shown once it is in front");
        assert_eq!(dialogs.update(&ctx, |_| false), (None, None));
        assert_eq!(system.asked.borrow().len(), 1, "and not again");
    }
}
