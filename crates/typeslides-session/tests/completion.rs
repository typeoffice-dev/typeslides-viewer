//! The rest of a first build opened with a slide first ([`Completion`]): it has not started until a
//! step ran, a slide wanted drops it and starts the rest again, and what it ends with is the deck
//! built at once.

use typecore_session::Session;
use typeslides_doc::{DeckModel, ENTRY, build};
use typeslides_session::SlidesSession;

use std::collections::BTreeSet;
use std::sync::Arc;

use typecore_doc::Files;
use typecore_font::{AppFonts, DirectorySource};
use typeslides_doc::read_folder;

/// The canvas's test deck, which has more slides than the session's.
fn deck_files() -> Files {
    read_folder(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck"),
    )
    .unwrap()
}

fn fonts() -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS
        .get()
        .expect("TYPECORE_FONTS names the app fonts");
    Arc::new(AppFonts::checked(DirectorySource::new(dir)).expect("the app fonts read a face"))
}

/// The preview of the slide at `start` and the rest that follows it.
fn opened(start: usize) -> (Session, typecore_session::Completion) {
    let (session, completion) = typeslides_doc::steps::block_on(Session::view_files_preview(
        deck_files(),
        ENTRY,
        Some(fonts()),
        None,
        start,
    ));
    (
        session,
        completion.expect("a preview that builds has a rest"),
    )
}

#[test]
fn the_rest_has_not_started_until_a_step_ran_and_starts_again_after_a_slide_is_wanted() {
    let (mut session, mut completion) = opened(0);
    assert!(!completion.has_started());
    // Steps run until the rest ends or a slide is wanted: it has started once one ran.
    assert!(completion.step().is_none() || completion.has_started());
    assert!(completion.has_started());
    let last = DeckModel::of(session.built().expect("a preview"))
        .deck
        .slides
        .len()
        - 1;
    let again = session
        .jump(completion, &[0, last])
        .expect("the rest starts again after a jump");
    assert!(
        !again.has_started(),
        "the rest begins again from its first step"
    );
    // The slides wanted are built whole in what the session shows now.
    let whole = build(&deck_files(), ENTRY, Some(&fonts())).unwrap();
    let shown = session.built().expect("the preview of the slides wanted");
    assert!(last >= 2, "the deck has {} slides", last + 1);
    let shown_model = DeckModel::of(shown);
    let whole_model = DeckModel::of(&whole);
    assert!(shown_model.deck.slides[last].slide == whole_model.deck.slides[last].slide);
    assert!(shown_model.deck.slides[1].slide != whole_model.deck.slides[1].slide);
    // The rest then ends in the deck built at once.
    let mut rest = again;
    let done = loop {
        if let Some(done) = rest.step() {
            break done;
        }
    };
    session.finish(done);
    assert!(session.built().expect("the whole deck") == &whole);
}

/// The session that shows a preview answers who imports a module while the build of the rest
/// holds its memo: the answer is the one it gives once the rest ended.
#[test]
fn the_importers_are_answered_while_the_rest_is_built() {
    let (mut session, mut completion) = opened(0);
    let modules: Vec<String> = session.files().modules().keys().cloned().collect();
    let importers = |session: &mut Session| -> Vec<BTreeSet<String>> {
        modules.iter().map(|m| session.importers(m)).collect()
    };
    let previewed = importers(&mut session);
    assert!(previewed.iter().any(|by| by.contains(ENTRY)));
    let done = loop {
        if let Some(done) = completion.step() {
            break done;
        }
    };
    session.finish(done);
    assert_eq!(importers(&mut session), previewed);
}
