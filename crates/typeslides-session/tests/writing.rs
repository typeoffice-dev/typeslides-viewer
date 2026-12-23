//! A deck folder opened to write it on the session's thread ([`Opening::Write`]): refused with
//! the holder named while another session writes it, and once open, edited through jobs whose
//! builds are the only ones the thread sends, its own writes never read back as a change from
//! outside, while a change made from outside enters the same history.
//!
//! Each job is answered with what the session holds after it, read by the thread: whether the
//! session built (a job that failed after it built is followed by the snapshot of that build,
//! a job that only read by none) and the history, which a job may change without building.

use crate::common;

#[cfg(unix)]
use std::fs::{self, Permissions};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use common::deck_copy;
use typecore_doc::DocError;
use typecore_session::SessionError;
use typecore_session::{
    After, Event, Job, OpenError, QUIET, Ran, Session, SessionThread, Snapshot,
};
use typecore_session::{Change, Origin, SourcePatch};
use typeslides_registry::kinds::SLIDE;
use typeslides_session::Opening;
use typeslides_session::SlidesSession;
use typeslides_session::SlidesSnapshotOf;
use typeslides_session::SlidesThread;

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
        Some(Event::Done { id: 1, result, .. }) => assert!(result.is_ok(), "{result:?}"),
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

/// The answer of the next job, which must be the next event.
fn done(thread: &SessionThread<String>) -> (u64, Result<(), SessionError>, After) {
    match thread.wait_event(PATIENCE) {
        Some(Event::Done { id, result, after }) => (id, result, after),
        _ => panic!("the job was not answered first"),
    }
}

/// The snapshot that follows a job the session built in, which must be the next event.
fn built(thread: &SessionThread<String>) -> Snapshot<String> {
    match thread.wait_event(PATIENCE) {
        Some(Event::Built(snapshot)) => snapshot,
        _ => panic!("no build followed the job"),
    }
}

/// A job that only reads is answered and followed by no build: the session holds the build it
/// held, and the answer says so.
#[test]
fn a_job_that_only_reads_is_answered_with_nothing_built_and_followed_by_no_build() {
    let root = deck_copy("writing-read-job");
    let thread = write(&root);
    let first = opened(&thread);
    let (sent, read) = mpsc::channel();
    thread.run(
        1,
        Box::new(move |session| {
            sent.send(session.build_number())
                .map_err(|_| SessionError::Unbuilt)
        }),
    );
    let (id, result, after) = done(&thread);
    assert_eq!(id, 1);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(after.ran, Ran::Nothing);
    assert_eq!(read.try_recv().unwrap(), first.build_number);
    assert!(
        events_within(&thread, QUIET * 2).is_empty(),
        "a job that built nothing is followed by no snapshot"
    );
}

/// A job that fails after the session built is answered with its error and followed by the
/// snapshot of that build: the thread reads what the job left, the job does not say it.
#[test]
fn a_job_that_fails_after_it_built_is_answered_with_its_error_and_followed_by_the_build() {
    let root = deck_copy("writing-failed-after-build");
    let thread = write(&root);
    let first = opened(&thread);
    let retitle = retitle_job("Edited");
    thread.run(
        1,
        Box::new(move |session| {
            retitle(session)?;
            Err(SessionError::Unbuilt)
        }),
    );
    let (_, result, after) = done(&thread);
    assert!(matches!(result, Err(SessionError::Unbuilt)), "{result:?}");
    assert_eq!(after.ran, Ran::Built);
    assert_eq!(after.history.undo, 1, "the edit is a step of the history");
    let snapshot = built(&thread);
    assert!(snapshot.build_number > first.build_number);
    assert_eq!(snapshot.history, after.history);
    assert_eq!(snapshot.changes.keys(SLIDE).collect::<Vec<_>>(), ["two"]);
}

/// A job whose edit leaves the deck not building is followed by the snapshot of that build too:
/// a build that fails is a build the window must be shown, with its problem, and it has a number
/// of its own.
#[test]
fn a_job_whose_edit_does_not_build_is_followed_by_the_snapshot_of_the_failed_build() {
    let root = deck_copy("writing-failed-build");
    let thread = write(&root);
    let first = opened(&thread);
    assert!(first.problem.is_none());
    thread.run(
        1,
        Box::new(|session| {
            let file = "slides/two.tsx";
            let text = String::from_utf8(session.files().read(file).unwrap().to_vec()).unwrap();
            let start = text.find("<Title>").unwrap();
            // An opening tag cut short: the module no longer parses.
            session.edit(&[SourcePatch {
                file: file.to_owned(),
                range: start..start + "<Title>".len(),
                text: "<Title".to_owned(),
            }])
        }),
    );
    let (_, result, after) = done(&thread);
    assert!(result.is_ok(), "the edit is kept: {result:?}");
    assert_eq!(after.ran, Ran::Built);
    let snapshot = built(&thread);
    assert_eq!(snapshot.build_number, first.build_number + 1);
    assert!(snapshot.problem.is_some(), "the build failed and says why");
    assert!(
        snapshot.deck().is_some(),
        "the last build that succeeded stays shown"
    );
}

/// A job that builds twice is followed by one snapshot, of its last build, whose change lists
/// name what both builds changed: the lists are taken once.
#[test]
fn a_job_that_builds_twice_is_followed_by_one_snapshot_of_both_changes() {
    let root = deck_copy("writing-two-builds");
    let thread = write(&root);
    let first = opened(&thread);
    thread.run(
        1,
        Box::new(|session| {
            for (file, title) in [("slides/one.tsx", "First"), ("slides/two.tsx", "Second")] {
                let text = String::from_utf8(session.files().read(file).unwrap().to_vec()).unwrap();
                let start = text.find("<Title>").unwrap() + "<Title>".len();
                let end = start + text[start..].find("</Title>").unwrap();
                session.edit(&[SourcePatch {
                    file: file.to_owned(),
                    range: start..end,
                    text: title.to_owned(),
                }])?;
            }
            Ok(())
        }),
    );
    let (_, result, after) = done(&thread);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(after.ran, Ran::Built);
    let snapshot = built(&thread);
    assert_eq!(
        snapshot.build_number,
        first.build_number + 2,
        "the snapshot is of the second build"
    );
    let mut changed: Vec<_> = snapshot.changes.keys(SLIDE).collect();
    changed.sort_unstable();
    assert_eq!(changed, ["one", "two"], "both builds' changes are in it");
    assert!(
        events_within(&thread, QUIET * 2).is_empty(),
        "one snapshot follows the job"
    );
}

/// The patch a drag of a value makes: slide two's title written anew.
fn retitle_change(session: &Session, title: &str) -> Change {
    let file = "slides/two.tsx";
    let text = String::from_utf8(session.files().read(file).unwrap().to_vec()).unwrap();
    let start = text.find("<Title>").unwrap() + "<Title>".len();
    let end = start + text[start..].find("</Title>").unwrap();
    Change::Patch(SourcePatch {
        file: file.to_owned(),
        range: start..end,
        text: title.to_owned(),
    })
}

/// A draft kept and a typed run ended change the history and build nothing: the answer carries
/// the history as it stands after the job, and no snapshot follows.
#[test]
fn a_draft_kept_and_a_run_ended_are_answered_with_the_history_and_no_build() {
    let root = deck_copy("writing-marks");
    let thread = write(&root);
    opened(&thread);
    // The drag: one draft, built and shown.
    thread.run(
        1,
        Box::new(|session| {
            let change = retitle_change(session, "Dragged");
            session.draft(&[change])
        }),
    );
    let (_, result, after) = done(&thread);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!((after.ran, after.history.undo), (Ran::Built, 0));
    let drafted = built(&thread);
    assert_eq!(drafted.history.undo, 0, "a draft is no step while it moves");
    // Let go: one step, nothing built.
    thread.run(2, Box::new(|session| session.keep_draft().map(|_| ())));
    let (_, result, after) = done(&thread);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(after.ran, Ran::Nothing);
    assert_eq!(after.history.undo, 1, "the draft kept is one step");
    // A typed letter opens a run; ending the run builds nothing and closes it.
    thread.run(
        3,
        Box::new(|session| {
            let Change::Patch(patch) = retitle_change(session, "Typed") else {
                return Err(SessionError::Unbuilt);
            };
            session.type_text(&patch, "two/title", Duration::ZERO)
        }),
    );
    let (_, result, after) = done(&thread);
    assert!(result.is_ok(), "{result:?}");
    assert!(after.history.typing, "a typed run is open");
    let typed = built(&thread);
    assert!(typed.history.typing);
    thread.run(
        4,
        Box::new(|session| {
            session.break_typing();
            Ok(())
        }),
    );
    let (_, result, after) = done(&thread);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(after.ran, Ran::Nothing);
    assert!(!after.history.typing, "the run is ended");
    assert!(
        events_within(&thread, QUIET * 2).is_empty(),
        "neither is followed by a snapshot"
    );
}

/// Makes the folder of `file` unwritable, so the file beside which a write is made cannot be
/// created, and puts it back when dropped.
#[cfg(unix)]
struct Unwritable(PathBuf);

#[cfg(unix)]
impl Unwritable {
    fn new(file: &Path) -> Self {
        let dir = file.parent().unwrap().to_path_buf();
        fs::set_permissions(&dir, Permissions::from_mode(0o555)).unwrap();
        Unwritable(dir)
    }
}

#[cfg(unix)]
impl Drop for Unwritable {
    fn drop(&mut self) {
        // A folder the test could not make writable again is left for the system to clear.
        let _ = fs::set_permissions(&self.0, Permissions::from_mode(0o755));
    }
}

/// A draft kept whose file cannot be written is answered with the error, and the session, which
/// dropped the draft and built again, is followed by the snapshot of that build: the window
/// that showed the draft is handed the build put back.
#[cfg(unix)]
#[test]
fn a_draft_kept_whose_write_fails_is_answered_with_the_error_and_the_build_put_back() {
    let root = deck_copy("writing-keep-fails");
    let thread = write(&root);
    let first = opened(&thread);
    thread.run(
        1,
        Box::new(|session| {
            let change = retitle_change(session, "Dragged");
            session.draft(&[change])
        }),
    );
    let (_, result, _) = done(&thread);
    assert!(result.is_ok(), "{result:?}");
    let drafted = built(&thread);
    let unwritable = Unwritable::new(&root.join("slides/two.tsx"));
    thread.run(2, Box::new(|session| session.keep_draft().map(|_| ())));
    let (_, result, after) = done(&thread);
    assert!(
        matches!(result, Err(SessionError::Io { .. })),
        "the write is refused: {result:?}"
    );
    assert_eq!(
        after.ran,
        Ran::Built,
        "the session built the files put back"
    );
    assert_eq!(after.history.undo, 0, "no step was recorded");
    let back = built(&thread);
    assert!(back.build_number > drafted.build_number);
    assert_eq!(
        back.deck().map(|d| d.slides.len()),
        first.deck().map(|d| d.slides.len())
    );
    drop(unwritable);
}
