//! A session on its own thread: it opens the deck off the caller's thread, builds a burst of
//! writes once the deck is quiet, takes a write made while it builds with exactly one more
//! build on the files as they are then, keeps the last build when the files stop building and
//! tries nothing again, and holds changes until they are applied.

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::deck_copy;
use slideglance_doc::{Axis, CONFIG, DocError, VariantSelection};
use slideglance_session::{Event, Opening, QUIET, SessionThread, Snapshot};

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
        Some(Event::Hidden { .. }) => panic!("no slide was asked to be hidden"),
        Some(Event::Variant(_)) => panic!("no variant was picked"),
        Some(Event::Ink { .. }) => panic!("no ink was asked to change"),
        Some(Event::InkUnsaved { .. }) => panic!("no ink was written"),
        Some(Event::InkSignatureDropped) => panic!("no ink was written"),
        Some(Event::Unverified { .. }) => panic!("no package was viewed"),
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
        .files
        .modules()
        .get("slides/two.tsx")
        .is_some_and(|bytes| String::from_utf8_lossy(bytes).contains(title))
}

#[test]
fn a_burst_of_writes_is_built_once_on_the_last_one() {
    let root = deck_copy("background-burst");
    let (thread, opened) = start(&root);
    assert!(opened.deck.is_some(), "the deck opened built");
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
    let slides = opened.deck.as_ref().unwrap().slides.len();
    std::fs::write(root.join("slides/two.tsx"), "export default (\n").unwrap();
    let built = next_built(&thread);
    assert!(built.problem.is_some(), "the problem is said");
    let deck = built.deck.as_ref().expect("the last deck that built stays");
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
    std::fs::create_dir_all(root.join(".slideglance")).unwrap();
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
    let size = |s: &Snapshot<String>| s.deck.as_ref().unwrap().presentation.sld_sz.clone();
    assert_ne!(size(&built), size(&opened));
    assert!(
        events_within(&thread, QUIET * 3).is_empty(),
        "the pick wrote nothing for the watch to take"
    );
}
