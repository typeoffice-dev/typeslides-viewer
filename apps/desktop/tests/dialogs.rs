//! The app's one host of the system's file dialogs, driven by the viewer's windows: a dialog is
//! handed over after the frame that asked for it, shown one at a time, and its answer goes back
//! to the window that asked.

use std::cell::RefCell;
use std::rc::Rc;

use typecore_app::dispatch::DispatchCore;
use typecore_commands::CoreCommand;
use typeslides_viewer::commands::Command;

use std::future::{Future, ready};
use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context as TaskContext, Poll};

use eframe::egui::Context;
use typecore_app::export::LocationRequest;
use typecore_apphost::print::{PrintDocument, Printed};
use typecore_desktop::dialogs::{
    Answer, Answered, Ask, FileDialogs, PrintAnswer, System, take_ask,
};
use typeslides_viewer::{VIEWER, Viewer};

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

/// The recording system as the dialogs' host holds it.
#[derive(Clone)]
struct Recorder(Rc<Recording>);

impl System for Recorder {
    fn open(&self, title: &str, _: &str) -> Answer {
        self.0.asked.borrow_mut().push(format!("open {title}"));
        Box::pin(self.0.answer.clone())
    }

    fn save(&self, request: &LocationRequest) -> Answer {
        self.0
            .asked
            .borrow_mut()
            .push(format!("save {}", request.file_name));
        Box::pin(self.0.answer.clone())
    }

    fn print(&self, document: &PrintDocument) -> PrintAnswer {
        self.0
            .asked
            .borrow_mut()
            .push(format!("print {}", document.file_name));
        Box::pin(ready(Printed::Shown))
    }
}

/// 「열기」 is handed over after the frame that gave it and shown once, naming the window to
/// bring forward; frames go on while it is up, and the path chosen goes back to the window
/// that asked.
#[test]
fn the_open_dialog_is_shown_once_and_answers_the_window_that_asked() {
    let ctx = Context::default();
    let system = Rc::new(Recording::default());
    let mut dialogs = FileDialogs::new(Recorder(Rc::clone(&system)));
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

    let chosen = std::env::temp_dir().join("typeslides-dialogs-test");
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
    let mut dialogs = FileDialogs::new(Recorder(Rc::clone(&system)));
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
    let mut dialogs = FileDialogs::new(Recorder(Rc::clone(&system)));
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

/// The print window waits for the file dialog that is up, and what became of the document goes
/// back to the window that printed it.
#[test]
fn a_print_window_waits_for_the_dialog_that_is_up() {
    let ctx = Context::default();
    let system = Rc::new(Recording::default());
    let mut dialogs = FileDialogs::new(Recorder(Rc::clone(&system)));
    dialogs.ask(
        1,
        Ask::Open {
            title: "열기".to_owned(),
            filter: "프레젠테이션".to_owned(),
        },
    );
    let document = PrintDocument::new(&VIEWER, "보고서".to_owned(), b"%PDF".to_vec());
    dialogs.ask(2, Ask::Print(document));
    assert_eq!(dialogs.update(&ctx, |_| true), (Some(1), None));
    assert_eq!(dialogs.update(&ctx, |_| true), (None, None));
    assert_eq!(*system.asked.borrow(), ["open 열기"]);
    *system.answer.0.borrow_mut() = Some(None);
    assert_eq!(
        dialogs.update(&ctx, |_| true),
        (None, Some((1, Answered::Open(None))))
    );
    assert_eq!(
        dialogs.update(&ctx, |_| true),
        (Some(2), Some((2, Answered::Print(Printed::Shown))))
    );
    assert_eq!(*system.asked.borrow(), ["open 열기", "print 보고서.pdf"]);
}
