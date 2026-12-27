//! A session on its own thread: it opens the deck off the caller's thread, builds a burst of
//! writes once the deck is quiet, takes a write made while it builds with exactly one more
//! build on the files as they are then, keeps the last build when the files stop building and
//! tries nothing again, and holds changes until they are applied.

use crate::common;

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use common::deck_copy;
use typecore_doc::DocError;
use typecore_model::assets::DocumentFiles;
use typecore_session::{Event, QUIET, Ran, SessionThread, Snapshot};
use typecore_session::{SessionError, SourceState};
use typeslides_doc::{Axis, CONFIG, DeckModel, VariantSelection};
use typeslides_registry::kinds::SLIDE;
use typeslides_session::SlidesSnapshotOf;
use typeslides_session::SlidesThread;
use typeslides_session::{Opening, SlidesEvent};

/// How long the tests wait for an event before they call it lost.
const PATIENCE: Duration = Duration::from_secs(30);

fn describe(error: &DocError) -> String {
    error.to_string()
}

fn start(root: &Path) -> (SessionThread<String>, Snapshot<String>) {
    let thread = SessionThread::start(Opening::Folder(root.to_path_buf()), None, describe).unwrap();
    match thread.wait_event(PATIENCE) {
        Some(Event::Opened(Ok(snapshot))) => (thread, snapshot),
        _ => panic!("the deck did not open"),
    }
}

/// The next built snapshot, skipping nothing else: any other event fails the test.
fn next_built(thread: &SessionThread<String>) -> Snapshot<String> {
    match thread.wait_event(PATIENCE) {
        Some(Event::Built(snapshot)) => snapshot,
        Some(Event::Waiting) => panic!("a change was held"),
        Some(Event::Failed(e)) => panic!("the watch failed: {e}"),
        Some(Event::Opened(_)) => panic!("opened twice"),
        Some(Event::Variant(_)) => panic!("no variant was picked"),
        Some(Event::Product(product)) => {
            panic!(
                "no slide, ink or package was asked: {:?}",
                SlidesEvent::of(product)
            )
        }
        Some(Event::Done { .. }) => panic!("no job was run"),
        None => panic!("no build came"),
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

fn retitle(root: &Path, title: &str) {
    let file = root.join("slides/two.tsx");
    let text = std::fs::read_to_string(&file).unwrap();
    let start = text.find("<Title>").unwrap() + "<Title>".len();
    let end = start + text[start..].find("</Title>").unwrap();
    std::fs::write(&file, format!("{}{title}{}", &text[..start], &text[end..])).unwrap();
}

fn holds_title(snapshot: &Snapshot<String>, title: &str) -> bool {
    snapshot
        .deck()
        .is_some_and(|deck| format!("{deck:?}").contains(title))
}

/// While nothing waits for it, the thread frees what an edit replaced: the window that shows the
/// build after it lets go of the build before and frees none of its slides.
#[test]
fn the_thread_frees_the_slide_an_edit_replaced_while_nothing_waits() {
    let root = deck_copy("background-freeing");
    let (thread, opened) = start(&root);
    retitle(&root, "Replaced");
    let built = next_built(&thread);
    let (was, is) = (opened.deck().unwrap(), built.deck().unwrap());
    let replaced: Vec<_> = was
        .slides
        .iter()
        .zip(&is.slides)
        .filter(|(was, is)| !Arc::ptr_eq(was, is))
        .map(|(was, _)| Arc::downgrade(was))
        .collect();
    assert_eq!(replaced.len(), 1, "one slide was edited");
    drop(opened);
    let end = Instant::now() + PATIENCE;
    while replaced[0].strong_count() > 0 {
        assert!(Instant::now() < end, "the slide before the edit is held");
        std::thread::sleep(QUIET / 10);
    }
}

#[test]
fn a_burst_of_writes_is_built_once_on_the_last_one() {
    let root = deck_copy("background-burst");
    let (thread, opened) = start(&root);
    assert!(opened.deck().is_some(), "the deck opened built");
    for round in 0..5 {
        retitle(&root, &format!("Burst {round}"));
        std::thread::sleep(QUIET / 5);
    }
    let built = next_built(&thread);
    assert!(holds_title(&built, "Burst 4"), "the last write is built");
    assert!(built.problem.is_none());
    let more = events_within(&thread, QUIET * 3);
    assert!(
        more.is_empty(),
        "one build for the burst, {} more",
        more.len()
    );
}

#[test]
fn a_write_while_a_build_runs_is_taken_by_exactly_one_more_build() {
    let root = deck_copy("background-latest");
    let (thread, _) = start(&root);
    retitle(&root, "First");
    // The deck goes quiet, the build starts; the second write lands while it runs or right
    // after, and is built once more on the files as they are then.
    std::thread::sleep(QUIET + Duration::from_millis(20));
    retitle(&root, "Second");
    let mut builds = Vec::new();
    for event in events_within(&thread, QUIET * 6) {
        if let Event::Built(snapshot) = event {
            builds.push(snapshot);
        }
    }
    assert!(
        (1..=2).contains(&builds.len()),
        "at most one build after the one running: {}",
        builds.len()
    );
    assert!(
        holds_title(builds.last().unwrap(), "Second"),
        "the latest wins"
    );
}

#[test]
fn a_build_that_fails_keeps_the_last_deck_and_is_not_tried_again() {
    let root = deck_copy("background-broken");
    let (thread, opened) = start(&root);
    let slides = opened.deck().unwrap().slides.len();
    std::fs::write(root.join("slides/two.tsx"), "export default (\n").unwrap();
    let built = next_built(&thread);
    assert!(built.problem.is_some(), "the problem is said");
    let deck = built.deck().expect("the last deck that built stays");
    assert_eq!(deck.slides.len(), slides);
    let more = events_within(&thread, QUIET * 4);
    assert!(
        more.is_empty(),
        "nothing is tried again: {} events",
        more.len()
    );
}

#[test]
fn held_changes_wait_until_they_are_applied() {
    let root = deck_copy("background-held");
    let (thread, _) = start(&root);
    thread.hold(true);
    retitle(&root, "Held");
    let events = events_within(&thread, QUIET * 3);
    assert_eq!(events.len(), 1, "one notice, no build");
    assert!(matches!(events[0], Event::Waiting));
    thread.apply();
    let built = next_built(&thread);
    assert!(holds_title(&built, "Held"));
}

/// A window that holds the changes from outside and takes them in a job of its own (after what
/// it writes before them) is told of the next change too: the job that drained the watch
/// leaves nothing waiting.
#[test]
fn a_change_held_and_taken_by_a_job_leaves_the_next_one_told() {
    let root = deck_copy("background-held-job");
    let (thread, _) = start(&root);
    thread.hold(true);
    retitle(&root, "First");
    let events = events_within(&thread, QUIET * 3);
    assert!(matches!(events.as_slice(), [Event::Waiting]), "one notice");
    thread.run(
        1,
        Box::new(|session| {
            session.poll()?;
            Ok(())
        }),
    );
    let events = events_within(&thread, QUIET * 2);
    assert!(
        matches!(
            events.as_slice(),
            [Event::Done { id: 1, after, .. }, Event::Built(built)]
                if after.ran == Ran::Built && holds_title(built, "First")
        ),
        "the job took the change and built it"
    );
    retitle(&root, "Second");
    let events = events_within(&thread, QUIET * 3);
    assert!(
        matches!(events.as_slice(), [Event::Waiting]),
        "the next change is told: {} events",
        events.len()
    );
}

/// Adds `count` slides of text to the deck at `root`, so that building it costs far more than
/// the call that starts the thread may.
fn enlarge(root: &Path, count: usize) {
    let file = root.join("deck.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    let mut slides = String::new();
    for i in 0..count {
        slides.push_str(&format!(
            "    <Slide layout=\"title-content\" key=\"many-{i}\">\n      <Title>Slide {i}</Title>\n      <TextBox key=\"body\" frame={{{{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"8cm\" }}}}>\n        <P>Sales grew in every region this quarter, led by the north, and costs held in slide {i}.</P>\n        <P>The second paragraph wraps over more than one line so that every slide is laid out.</P>\n      </TextBox>\n    </Slide>\n"
        ));
    }
    let source = source
        .replace(
            "import { Presentation }",
            "import { P, Presentation, Slide, TextBox, Title }",
        )
        .replace("    <Two />\n", &format!("    <Two />\n{slides}"));
    std::fs::write(file, source).unwrap();
}

/// Tells the name of the thread it is dropped on.
struct DroppedOn(Sender<Option<String>>);

impl Drop for DroppedOn {
    fn drop(&mut self) {
        let _ = self.0.send(thread::current().name().map(str::to_owned));
    }
}

#[test]
fn what_the_window_lets_go_is_dropped_on_the_session_s_thread() {
    let root = deck_copy("background-let-go");
    let (thread, _) = start(&root);
    let (tell, told) = mpsc::channel();
    thread.let_go(DroppedOn(tell));
    let on = told.recv_timeout(PATIENCE).expect("it is dropped");
    assert_eq!(on.as_deref(), Some("document-session"));
    // Nothing is told of it, and the thread follows the folder as before.
    retitle(&root, "Later");
    next_built(&thread);
}

#[test]
fn opening_runs_off_the_callers_thread() {
    let root = deck_copy("background-open");
    enlarge(&root, 120);
    let asked = cpu_time::ThreadTime::now();
    let thread = SessionThread::start(Opening::Folder(root.clone()), None, describe).unwrap();
    // The call returns before the deck is built: the work it does itself is small, whatever else
    // the machine runs.
    assert!(
        asked.elapsed() < Duration::from_millis(100),
        "{:?}",
        asked.elapsed()
    );
    assert!(matches!(
        thread.wait_event(PATIENCE),
        Some(Event::Opened(Ok(_)))
    ));
    let missing = SessionThread::start(Opening::Folder(root.join("none")), None, describe).unwrap();
    assert!(matches!(
        missing.wait_event(PATIENCE),
        Some(Event::Opened(Err(_)))
    ));
}

#[test]
fn a_variant_picked_is_answered_then_built_and_writes_nothing() {
    let root = deck_copy("thread-variant");
    std::fs::create_dir_all(root.join(".typeslides")).unwrap();
    let config = r#"{"variants": {"size": [{"id": "a4", "label": "A4", "width": "21cm", "height": "29.7cm"}]}}"#;
    std::fs::write(root.join(CONFIG), config).unwrap();
    let (thread, opened) = start(&root);
    assert_eq!(opened.variants.options(Axis::Size), [("a4", "A4")]);
    assert!(opened.variant.is_default());
    let mut a4 = VariantSelection::default();
    a4.set(Axis::Size, Some("a4".into()));
    thread.set_variant(a4.clone());
    match thread.wait_event(PATIENCE) {
        Some(Event::Variant(selection)) => assert_eq!(selection, a4),
        _ => panic!("the pick was not answered first"),
    }
    let built = next_built(&thread);
    assert_eq!(built.variant, a4);
    let size = |s: &Snapshot<String>| s.deck().unwrap().presentation.sld_sz.clone();
    assert_ne!(size(&built), size(&opened));
    assert!(
        events_within(&thread, QUIET * 3).is_empty(),
        "the pick wrote nothing for the watch to take"
    );
}

#[test]
fn a_snapshot_shares_the_font_files_until_a_build_reads_a_changed_one() {
    let mut s = common::session();
    let first = Snapshot::<String>::take(&mut s, describe);
    s.set_file("slides/one.tsx", Some(retitled_one(&s, "Edited")))
        .unwrap();
    let second = Snapshot::<String>::take(&mut s, describe);
    assert!(
        Arc::ptr_eq(&first.font_files, &second.font_files),
        "no font file changed, so the files are not read again"
    );
    s.set_file("fonts/extra.ttf", Some(vec![1, 2, 3])).unwrap();
    let third = Snapshot::<String>::take(&mut s, describe);
    assert!(
        !Arc::ptr_eq(&second.font_files, &third.font_files),
        "a font file arrived, so the files are read again"
    );
    assert!(third.font_files.contains("fonts/extra.ttf"));
    s.set_file("img/extra.png", Some(common::blue_png()))
        .unwrap();
    let fourth = Snapshot::<String>::take(&mut s, describe);
    assert!(
        Arc::ptr_eq(&third.font_files, &fourth.font_files),
        "a picture is not a font file"
    );
}

/// The source of `slides/one.tsx` with its title replaced by `title`.
fn retitled_one(s: &typecore_session::Session, title: &str) -> Vec<u8> {
    let source = String::from_utf8(s.files().read("slides/one.tsx").unwrap().to_vec()).unwrap();
    source.replace("분기 보고", title).into_bytes()
}

#[test]
fn a_snapshot_takes_the_changes_of_the_builds_since_the_one_before() {
    let mut s = common::session();
    let _ = Snapshot::<String>::take(&mut s, describe);
    s.set_file("slides/one.tsx", Some(retitled_one(&s, "Edited")))
        .unwrap();
    let edited = Snapshot::<String>::take(&mut s, describe);
    assert_eq!(edited.changes.keys(SLIDE).collect::<Vec<_>>(), ["one"]);
    assert_eq!(
        edited.drawn_changes.keys(SLIDE).collect::<Vec<_>>(),
        ["one"]
    );
    assert!(!edited.changes.all && !edited.drawn_changes.all);
    let again = Snapshot::<String>::take(&mut s, describe);
    assert!(
        again.changes.is_empty() && again.drawn_changes.is_empty(),
        "each build's changes are taken once"
    );
}

/// A snapshot names its build and carries what a screen reads of the session beside the deck:
/// the history's mark, where the files stood, and the build's model, shared with the build.
#[test]
fn a_snapshot_names_its_build_and_carries_the_history_the_files_mark_and_the_model() {
    let mut s = common::session();
    let first = Snapshot::<String>::take(&mut s, describe);
    let again = Snapshot::<String>::take(&mut s, describe);
    assert_eq!(
        first.build_number, again.build_number,
        "one build, one number"
    );
    assert_eq!(first.build_number, s.build_number());
    assert_eq!((first.history.undo, first.history.redo), (0, 0));
    assert!(!first.history.typing);
    assert_eq!(first.viewing, s.is_viewing());
    s.set_file("slides/one.tsx", Some(retitled_one(&s, "Edited")))
        .unwrap();
    let edited = Snapshot::<String>::take(&mut s, describe);
    assert_eq!(
        edited.build_number,
        first.build_number + 1,
        "one build more"
    );
    let (undo, redo) = s.history().depth();
    assert_eq!((edited.history.undo, edited.history.redo), (undo, redo));
    let since: Vec<&str> = s
        .files_changed_since(first.files)
        .expect("the mark is this session's")
        .into_iter()
        .collect();
    assert_eq!(since, ["slides/one.tsx"]);
    assert!(s.files_changed_since(edited.files).unwrap().is_empty());
    let model = edited.model().expect("the build's model");
    let built = s.built().expect("the files build");
    assert!(
        std::ptr::eq(model, DeckModel::of(built)),
        "the model is the build's own, shared"
    );
    assert!(Arc::ptr_eq(&model.deck, edited.deck().unwrap()));
}

/// Changing a font file K times leaves the session holding the font files of the last change
/// alone: each earlier set is let go once no snapshot holds it.
#[test]
fn font_files_read_again_k_times_let_the_earlier_ones_go() {
    let mut s = common::session();
    let mut earlier = Vec::new();
    for k in 0..20u8 {
        s.set_file("fonts/extra.ttf", Some(vec![k, 1, 2, 3]))
            .unwrap();
        let snapshot = Snapshot::<String>::take(&mut s, describe);
        earlier.push(Arc::downgrade(&snapshot.font_files));
    }
    let held = earlier.iter().filter(|w| w.upgrade().is_some()).count();
    assert_eq!(held, 1, "only the last font files are held");
    assert_eq!(Arc::strong_count(s.font_files()), 1, "by the session alone");
}

#[test]
fn a_job_the_viewing_session_cannot_take_answers_its_reason_and_builds_nothing() {
    let root = deck_copy("background-job-refused");
    let (thread, _) = start(&root);
    thread.run(7, Box::new(|session| session.edit(&[])));
    match thread.wait_event(PATIENCE) {
        Some(Event::Done { id, result, after }) => {
            assert_eq!(id, 7);
            assert!(
                matches!(result, Err(SessionError::Viewing)),
                "a deck opened for viewing takes no edit: {result:?}"
            );
            assert_eq!(after.ran, Ran::Nothing);
        }
        _ => panic!("the job was not answered"),
    }
    let more = events_within(&thread, QUIET * 2);
    assert!(more.is_empty(), "a refused job builds nothing");
}

/// Jobs that only read the session are answered in the order given, each with nothing built,
/// and no snapshot follows any of them.
#[test]
fn jobs_run_in_the_order_given_and_one_that_only_reads_is_followed_by_no_build() {
    let root = deck_copy("background-job-order");
    let (thread, _) = start(&root);
    let (sent, values) = std::sync::mpsc::channel();
    for id in 1..=3 {
        let sent = sent.clone();
        thread.run(
            id,
            Box::new(move |session| {
                let slides = session
                    .built()
                    .map_or(0, |b| DeckModel::of(b).deck.slides.len());
                sent.send((id, slides)).map_err(|_| SessionError::Unbuilt)
            }),
        );
    }
    let mut answered = Vec::new();
    while answered.len() < 3 {
        match thread.wait_event(PATIENCE) {
            Some(Event::Done { id, result, after }) => {
                assert!(result.is_ok());
                assert_eq!(after.ran, Ran::Nothing, "job {id} built nothing");
                answered.push(id);
            }
            _ => panic!("a job was not answered: {answered:?}"),
        }
    }
    assert_eq!(answered, [1, 2, 3]);
    assert!(
        events_within(&thread, QUIET * 2).is_empty(),
        "a job that only reads is followed by no snapshot"
    );
    let read: Vec<(u64, usize)> = values.try_iter().collect();
    assert_eq!(read, [(1, 2), (2, 2), (3, 2)], "each job read the session");
}

/// A folder that comes back while the window holds the changes is a change held like any
/// other: the thread tells it and reads nothing, and the window's job takes it after what it
/// writes first.
#[test]
fn a_folder_back_while_changes_are_held_waits_for_the_window() {
    let root = deck_copy("background-held-back");
    let (thread, _) = start(&root);
    thread.hold(true);
    let away = root.with_extension("away");
    if away.exists() {
        fs::remove_dir_all(&away).unwrap();
    }
    fs::rename(&root, &away).unwrap();
    // The removal is told as a change held, and the folder marked gone at once.
    let events = events_within(&thread, QUIET * 4);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Built(b) if b.source == SourceState::Gone)),
        "the folder is marked gone"
    );
    fs::rename(&away, &root).unwrap();
    let events = events_within(&thread, QUIET * 4);
    assert!(
        matches!(events.as_slice(), [Event::Waiting]),
        "one notice, nothing read: {} events",
        events.len()
    );
    thread.run(
        1,
        Box::new(|session| {
            session.poll()?;
            Ok(())
        }),
    );
    let events = events_within(&thread, QUIET * 2);
    assert!(
        matches!(events.first(), Some(Event::Done { id: 1, .. })),
        "the job read the folder back"
    );
    // The folder is followed again: the next change is told.
    retitle(&root, "Back");
    let events = events_within(&thread, QUIET * 3);
    assert!(
        matches!(events.as_slice(), [Event::Waiting]),
        "the next change is told: {} events",
        events.len()
    );
}
