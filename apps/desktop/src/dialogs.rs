//! The system's file dialogs: the open dialog 「열기」 asks for ([`Viewer::take_open_request`])
//! and the save dialog the PDF export's 「위치」 asks for ([`Viewer::take_location_request`]).
//! Both go through one host, [`FileDialogs`]: it takes a request after the viewer's frame,
//! never inside it, and shows the dialog without waiting for it, so the window keeps drawing
//! and answering screen readers while the dialog is up. On macOS the dialog is a sheet on the
//! window, which takes the keyboard as it opens. The user's answer is handed to the viewer on
//! the first frame after it arrives: the path to open, or the file to save to
//! ([`Viewer::answer_location`]). One dialog is shown at a time; a request made meanwhile
//! waits for it to close.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context as TaskContext, Poll, Wake, Waker};

use eframe::Frame;
use eframe::egui::{Context, ViewportCommand};
use rfd::AsyncFileDialog;
use slideglance_viewer::keys::{VIEWER_OPEN_DIALOG_FILTER, VIEWER_OPEN_DIALOG_TITLE};
use slideglance_viewer::{LocationRequest, Viewer};

/// The answer of a dialog shown: the path the user chose, or `None` when they cancelled.
pub type Answer = Pin<Box<dyn Future<Output = Option<PathBuf>>>>;

/// What the system shows: each call starts a dialog over the window `parent` and returns at
/// once, with the answer to come.
pub trait System {
    /// The open dialog titled `title`, its files named `filter`: a presentation folder or a
    /// PPTX file.
    fn open(&self, title: &str, filter: &str, parent: &Frame) -> Answer;

    /// The save dialog `request` describes.
    fn save(&self, request: &LocationRequest, parent: &Frame) -> Answer;
}

/// The system's dialogs as `rfd` shows them.
pub struct Rfd;

impl System for Rfd {
    /// macOS picks a folder or a file in one dialog. The other desktops' dialogs pick a file
    /// or a folder, not both, so they pick a file: a PPTX file, or a folder's deck module,
    /// which opens its folder ([`Viewer::open_path`]).
    fn open(&self, title: &str, filter: &str, parent: &Frame) -> Answer {
        let dialog = AsyncFileDialog::new().set_title(title).set_parent(parent);
        #[cfg(target_os = "macos")]
        let picked = dialog.add_filter(filter, &["pptx"]).pick_file_or_folder();
        #[cfg(not(target_os = "macos"))]
        let picked = dialog.add_filter(filter, &["pptx", "tsx"]).pick_file();
        Box::pin(async move { picked.await.map(PathBuf::from) })
    }

    fn save(&self, request: &LocationRequest, parent: &Frame) -> Answer {
        let dialog = AsyncFileDialog::new()
            .set_title(&request.title)
            .set_file_name(&request.file_name)
            .add_filter("PDF", &["pdf"])
            .set_parent(parent);
        let dialog = match &request.folder {
            Some(folder) => dialog.set_directory(folder),
            None => dialog,
        };
        let chosen = dialog.save_file();
        Box::pin(async move { chosen.await.map(PathBuf::from) })
    }
}

/// Which request a dialog shown answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Open,
    Location,
}

/// The one host of the system's file dialogs. Bound: one dialog shown.
pub struct FileDialogs<S> {
    system: S,
    shown: Option<(Asked, Answer)>,
}

impl<S: System> FileDialogs<S> {
    /// The host showing `system`'s dialogs.
    pub fn new(system: S) -> Self {
        FileDialogs {
            system,
            shown: None,
        }
    }

    /// Runs once a frame, outside the viewer's frame: shows the dialog `viewer` asked for when
    /// none is shown, over the window `parent`, and hands `viewer` the answer of the one shown
    /// once the user gave it. The answer arriving asks `ctx` for a frame, which hands it over.
    pub fn update(&mut self, ctx: &Context, parent: &Frame, viewer: &mut Viewer) {
        if self.shown.is_none() {
            let open = viewer.take_open_request();
            let location = match open {
                true => None,
                false => viewer.take_location_request(),
            };
            // The dialog takes the keyboard only from a window that has it: a request given
            // through accessibility (an AXPress while another app is in front) leaves the
            // window without it, and the keys would reach the app in front or the window
            // behind the sheet.
            if open || location.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            if open {
                let l10n = viewer.localizer();
                let answer = self.system.open(
                    l10n.text(VIEWER_OPEN_DIALOG_TITLE).as_str(),
                    l10n.text(VIEWER_OPEN_DIALOG_FILTER).as_str(),
                    parent,
                );
                self.shown = Some((Asked::Open, answer));
            } else if let Some(request) = location {
                self.shown = Some((Asked::Location, self.system.save(&request, parent)));
            }
        }
        let Some((asked, answer)) = &mut self.shown else {
            return;
        };
        let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
        let Poll::Ready(chosen) = answer.as_mut().poll(&mut TaskContext::from_waker(&waker)) else {
            return;
        };
        let asked = *asked;
        self.shown = None;
        match asked {
            Asked::Open => {
                if let Some(path) = chosen {
                    viewer.open_path(&path);
                }
            }
            Asked::Location => viewer.answer_location(chosen),
        }
    }
}

/// Wakes the window when a dialog answers: a frame, which hands the answer over.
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

    use eframe::egui::RawInput;
    use slideglance_viewer::commands::Command;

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
        fn open(&self, title: &str, _: &str, _: &Frame) -> Answer {
            self.asked.borrow_mut().push(format!("open {title}"));
            Box::pin(self.answer.clone())
        }

        fn save(&self, request: &LocationRequest, _: &Frame) -> Answer {
            self.asked
                .borrow_mut()
                .push(format!("save {}", request.file_name));
            Box::pin(self.answer.clone())
        }
    }

    /// 「열기」 is shown after the frame that gave it and the window goes on drawing while it is
    /// up; the path chosen is opened on the first frame after the answer, and the next
    /// 「열기」 shows the dialog again.
    #[test]
    fn the_open_dialog_is_shown_after_the_frame_and_answered_without_holding_the_window() {
        let ctx = Context::default();
        let frame = Frame::_new_kittest();
        let system = Rc::new(Recording::default());
        let mut dialogs = FileDialogs::new(Rc::clone(&system));
        let mut viewer = Viewer::default();
        viewer.answer_open();
        assert!(viewer.run(&ctx, Command::Open));
        assert!(
            system.asked.borrow().is_empty(),
            "nothing shown inside the frame"
        );

        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            dialogs.update(ui.ctx(), &frame, &mut viewer);
        });
        // No screen takes the font atlas the pass made.
        out.textures_delta.clear();
        assert_eq!(system.asked.borrow().len(), 1);
        assert!(dialogs.shown.is_some());
        let commands: Vec<ViewportCommand> = out
            .viewport_output
            .values()
            .flat_map(|v| v.commands.iter().cloned())
            .collect();
        assert!(
            commands.contains(&ViewportCommand::Focus),
            "the window takes the keyboard for the dialog: {commands:?}"
        );
        // Frames go on while the dialog is up, and show it once.
        for _ in 0..3 {
            dialogs.update(&ctx, &frame, &mut viewer);
        }
        assert_eq!(system.asked.borrow().len(), 1);
        assert!(viewer.open_refusal().is_none());

        let missing = std::env::temp_dir().join("slideglance-dialogs-test-missing");
        *system.answer.0.borrow_mut() = Some(Some(missing));
        dialogs.update(&ctx, &frame, &mut viewer);
        assert!(!dialogs.shown.is_some());
        assert!(
            viewer.open_refusal().is_some(),
            "the path chosen was opened, and refused as it does not exist"
        );

        assert!(viewer.run(&ctx, Command::Open));
        dialogs.update(&ctx, &frame, &mut viewer);
        assert_eq!(system.asked.borrow().len(), 2);
    }

    /// A cancelled dialog opens nothing.
    #[test]
    fn a_cancelled_open_dialog_opens_nothing() {
        let ctx = Context::default();
        let frame = Frame::_new_kittest();
        let system = Rc::new(Recording::default());
        let mut dialogs = FileDialogs::new(Rc::clone(&system));
        let mut viewer = Viewer::default();
        viewer.answer_open();
        viewer.run(&ctx, Command::Open);
        dialogs.update(&ctx, &frame, &mut viewer);
        *system.answer.0.borrow_mut() = Some(None);
        dialogs.update(&ctx, &frame, &mut viewer);
        assert!(!dialogs.shown.is_some());
        assert!(viewer.open_refusal().is_none());
        assert!(viewer.session().is_none());
    }
}
