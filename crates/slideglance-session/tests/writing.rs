//! A deck folder opened to write it on the session's thread ([`Opening::Write`]): refused with
//! the holder named while another session writes it, and once open, edited through jobs whose
//! builds are the only ones the thread sends, its own writes never read back as a change from
//! outside, while a change made from outside enters the same history.

mod common;

use slideglance_session::SlidesSession;
use slideglance_session::SlidesSnapshotOf;
use slideglance_session::SlidesThread;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use common::deck_copy;
use slideglance_registry::kinds::SLIDE;
use slideglance_session::Opening;
use typecore_doc::DocError;
use typecore_session::SessionError;
use typecore_session::{Event, Job, OpenError, QUIET, Session, SessionThread, Snapshot};
use typecore_session::{Origin, SourcePatch};

/// How long the tests wait for an event before they call it lost.
const PATIENCE: Duration = Duration::from_secs(30);

fn describe(error: &DocError) -> String {
    error.to_string()
}

fn write(root: &Path) -> SessionThread<String> {
    SessionThread::start(Opening::Write(root.to_path_buf()), None, describe).unwrap()
}

fn opened(thread: &SessionThread<String>) -> Snapshot<String> {
    match thread.wait_event(PATIENCE) {
        Some(Event::Opened(Ok(snapshot))) => snapshot,
        Some(Event::Opened(Err(e))) => panic!("the deck did not open: {e:?}"),
        _ => panic!("the deck did not open"),
    }
}

/// The events within `span`, waiting all of it.
fn events_within(thread: &SessionThread<String>, span: Duration) -> Vec<Event<String>> {
    let end = Instant::now() + span;
    let mut out = Vec::new();
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if let Some(event) = thread.wait_event(left) {
            out.push(event);
        }
    }
    out
}

/// A job retitling slide two as one edit of its source.
fn retitle_job(title: &'static str) -> Job {
    Box::new(move |session| {
        let file = "slides/two.tsx";
        let text = String::from_utf8(session.files().read(file).unwrap().to_vec()).unwrap();
        let start = text.find("<Title>").unwrap() + "<Title>".len();
        let end = start + text[start..].find("</Title>").unwrap();
        session.edit(&[SourcePatch {
            file: file.to_owned(),
            range: start..end,
            text: title.to_owned(),
        }])
    })
}

#[test]
fn a_deck_another_session_writes_is_refused_with_the_holder_named() {
    let root = deck_copy("writing-refused");
    let editor = Session::open(&root, None).unwrap();
    let thread = write(&root);
    match thread.wait_event(PATIENCE) {
        Some(Event::Opened(Err(OpenError::Session(SessionError::Locked { holder: Some(h) })))) => {
            assert_eq!(h.pid, std::process::id());
        }
        Some(Event::Opened(Err(e))) => panic!("refused for another reason: {e:?}"),
        Some(Event::Opened(Ok(_))) => panic!("a second writer opened the deck"),
        _ => panic!("the open was not answered"),
    }
    drop(thread);
    drop(editor);
    let again = write(&root);
    assert!(
        opened(&again).deck().is_some(),
        "the lock let go, the deck opens"
    );
}

#[test]
fn the_thread_holds_the_write_lock_while_it_writes() {
    let root = deck_copy("writing-holds");
    let thread = write(&root);
    opened(&thread);
    assert!(matches!(
        Session::open(&root, None),
        Err(SessionError::Locked { holder: Some(_) })
    ));
    // The window lets the thread go without waiting for it; the lock goes when it ends.
    drop(thread);
    let deadline = Instant::now() + PATIENCE;
    while Session::open(&root, None).is_err() {
        assert!(
            Instant::now() < deadline,
            "the lock stayed after the thread"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn one_edit_is_answered_then_built_once_and_its_own_write_is_no_outside_change() {
    let root = deck_copy("writing-one-edit");
    let thread = write(&root);
    opened(&thread);
    thread.run(1, retitle_job("Edited"));
    match thread.wait_event(PATIENCE) {
        Some(Event::Done { id: 1, result }) => assert!(result.is_ok(), "{result:?}"),
        _ => panic!("the job was not answered first"),
    }
    match thread.wait_event(PATIENCE) {
        Some(Event::Built(snapshot)) => {
            assert!(!snapshot.drawn_changes.all);
            assert_eq!(
                snapshot.drawn_changes.keys(SLIDE).collect::<Vec<_>>(),
                ["two"],
                "the edit redraws its slide alone"
            );
            assert_eq!(snapshot.changes.keys(SLIDE).collect::<Vec<_>>(), ["two"]);
        }
        _ => panic!("the job's build did not follow"),
    }
    let text = std::fs::read_to_string(root.join("slides/two.tsx")).unwrap();
    assert!(
        text.contains("<Title>Edited</Title>"),
        "written to the folder"
    );
    let more = events_within(&thread, QUIET * 3);
    assert!(
        more.is_empty(),
        "the session's own write is not read back as a change: {} events",
        more.len()
    );
    let (sent, history) = mpsc::channel();
    thread.run(
        2,
        Box::new(move |session| {
            let origins: Vec<Origin> = session
                .history()
                .entries()
                .iter()
                .map(|e| e.origin.clone())
                .collect();
            sent.send(origins).map_err(|_| SessionError::Unbuilt)
        }),
    );
    assert!(matches!(
        thread.wait_event(PATIENCE),
        Some(Event::Done { id: 2, .. })
    ));
    assert_eq!(
        history.recv().unwrap(),
        [Origin::Edit],
        "one step, the edit"
    );
}

#[test]
fn a_change_from_outside_enters_the_writing_sessions_history() {
    let root = deck_copy("writing-outside");
    let thread = write(&root);
    opened(&thread);
    let file = root.join("slides/two.tsx");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("지역별 현황", "Outside")).unwrap();
    match thread.wait_event(PATIENCE) {
        Some(Event::Built(snapshot)) => assert_eq!(
            snapshot.drawn_changes.keys(SLIDE).collect::<Vec<_>>(),
            ["two"]
        ),
        _ => panic!("the outside change was not built"),
    }
    let (sent, history) = mpsc::channel();
    thread.run(
        1,
        Box::new(move |session| {
            let origins: Vec<Origin> = session
                .history()
                .entries()
                .iter()
                .map(|e| e.origin.clone())
                .collect();
            sent.send(origins).map_err(|_| SessionError::Unbuilt)
        }),
    );
    assert!(matches!(
        thread.wait_event(PATIENCE),
        Some(Event::Done { id: 1, .. })
    ));
    assert_eq!(history.recv().unwrap(), [Origin::External]);
}

/// Opening the deck to write it and letting the thread go K times leaves the lock free each
/// time: nothing of a writing thread outlives it.
#[test]
fn k_writing_threads_opened_and_let_go_leave_the_lock_free() {
    let root = deck_copy("writing-k-times");
    for k in 0..5 {
        let thread = write(&root);
        opened(&thread);
        drop(thread);
        let deadline = Instant::now() + PATIENCE;
        loop {
            match Session::open(&root, None) {
                Ok(session) => {
                    drop(session);
                    break;
                }
                Err(_) => {
                    assert!(
                        Instant::now() < deadline,
                        "the lock stayed after thread {k}"
                    );
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }
}
