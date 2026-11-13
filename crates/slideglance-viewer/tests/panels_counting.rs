//! One edit's work through the shared panels does not grow with the deck (viewer.md 「공용
//! 패널」 한 번의 편집 비용, 시험): the same edit on a deck of 20 slides and on a deck of 200 hands
//! the panels one changed slide, the canvas drops that slide alone, the find draws it again once
//! and keeps every other slide's hits, and the font files, the slide key index, the section runs
//! and the deck's parsed faces are kept. The session's own reading of the build is counted too
//! (its `ChangeWork`): one slide read and no walk over every slide.
//!
//! These drive a session, so they stand in the viewer's tests: the panels' sources never name it.

use std::path::PathBuf;
use std::sync::Arc;

use slideglance_doc::{ENTRY, Files, face_parses};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_panels::{DeckView, Shown};
use slideglance_render::UiLanguage;
use slideglance_session::{Session, Snapshot, SourcePatch};
use slideglance_viewer::reason::doc_error;

/// The app font set the slides are measured and drawn in (`SLIDEGLANCE_FONTS`).
fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set")
}

/// A deck of `n` slides, `slides/s<i>.tsx` each a title and a text box, all under one section
/// named 「Part」, with a font file of its own under `fonts/` the deck's faces are parsed from.
fn deck_of(n: usize) -> Files {
    let deck = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../slideglance-session/tests/deck");
    let mut files = slideglance_doc::read_folder(&deck).expect("the session's test deck reads");
    let font = std::fs::read(font_dir().join("Caladea-Regular.ttf")).expect("a font file reads");
    files.insert("fonts/Caladea-Regular.ttf".to_owned(), font);
    let mut imports = String::new();
    let mut uses = String::new();
    for i in 0..n {
        let source = format!(
            "import {{ P, Slide, TextBox, Title }} from \"@slideglance/components\";\n\n\
             export default function S{i}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{i}\">\n      \
             <Title>Slide {i}</Title>\n      \
             <TextBox key=\"note\" frame={{{{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"4cm\" }}}}>\n        \
             <P>Note {i}</P>\n      </TextBox>\n    </Slide>\n  );\n}}\n"
        );
        files.insert(format!("slides/s{i}.tsx"), source.into_bytes());
        imports.push_str(&format!("import S{i} from \"./slides/s{i}\";\n"));
        uses.push_str(&format!("    <S{i} />\n"));
    }
    let deck = format!(
        "import {{ Presentation, Section }} from \"@slideglance/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    \
         <CorporateMaster />\n    <Section name=\"Part\">\n{uses}    </Section>\n  </Presentation>\n);\n"
    );
    files.insert("deck.tsx".to_owned(), deck.into_bytes());
    files
}

/// The patch retitling the slide `slides/s<i>.tsx`.
fn retitle(s: &Session, i: usize, title: &str) -> SourcePatch {
    let file = format!("slides/s{i}.tsx");
    let source = String::from_utf8(s.files().read(&file).unwrap().to_vec()).unwrap();
    let from = source.find("<Title>").unwrap() + "<Title>".len();
    let to = source.find("</Title>").unwrap();
    SourcePatch {
        file,
        range: from..to,
        text: title.to_owned(),
    }
}

/// Edits the slide `i` to `title` and hands the build to the panels as an app does: the snapshot
/// into `shown`, then the view state's build hook, which has the find search the changed slides.
/// The keys of the slides the canvas was told to drop.
fn edit(
    s: &mut Session,
    shown: &mut Shown,
    view: &mut DeckView,
    i: usize,
    title: &str,
) -> (bool, Vec<String>) {
    s.edit(&[retitle(s, i, title)]).expect("the edit applies");
    shown.update(Snapshot::take(s, doc_error));
    let changes = shown.take_drawn_changes();
    let rebuilt = view.rebuilt(shown, &changes);
    assert!(rebuilt.failures.is_empty(), "every slide searched draws");
    (changes.all, changes.slides.into_iter().collect())
}

#[test]
fn one_edit_redraws_one_slide_through_the_panels_in_a_deck_of_20_and_of_200() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    for n in [20, 200] {
        let mut s = Session::from_files(deck_of(n), ENTRY, Some(Arc::clone(&fonts)));
        assert_eq!(s.built().expect("the deck builds").deck.slides.len(), n);
        let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
        let mut view = DeckView::default();
        let changes = shown.take_drawn_changes();
        view.rebuilt(&shown, &changes);
        // The find draws every slide and every slide's notes once.
        assert!(view.search(Some(&shown), "Slide").is_empty());
        assert_eq!(view.find.hits().len(), n, "{n} slides: a hit on each");
        // A first edit settles what the first build after opening makes once.
        edit(&mut s, &mut shown, &mut view, n / 2, "Slide warm");
        let (runs, generation, parses) = (shown.runs_made(), shown.generation(), face_parses());
        let (files, keys) = (
            Arc::clone(shown.font_files()),
            Arc::clone(shown.slide_keys()),
        );
        let (drawn, notes) = (view.canvas.cache().work().drawn, view.canvas.notes.work());
        let work = s.change_work();

        let (all, dropped) = edit(&mut s, &mut shown, &mut view, n / 2, "Slide edited");

        assert!(!all, "{n} slides: one slide changed, not every one");
        assert_eq!(
            dropped,
            vec![format!("s{}", n / 2)],
            "{n} slides: the canvas drops one"
        );
        assert_eq!(
            view.canvas.cache().work().drawn - drawn,
            1,
            "{n} slides: the find draws the edited slide again, and no other"
        );
        assert_eq!(
            view.canvas.notes.work() - notes,
            1,
            "{n} slides: the edited slide's notes are drawn again, and no other's"
        );
        assert_eq!(
            view.find.hits().len(),
            n,
            "{n} slides: the other hits are kept"
        );
        assert_eq!(shown.generation(), generation + 1, "{n} slides");
        assert_eq!(
            shown.runs_made(),
            runs,
            "{n} slides: the section runs are kept"
        );
        assert!(
            Arc::ptr_eq(&files, shown.font_files()),
            "{n} slides: font files kept"
        );
        assert!(
            Arc::ptr_eq(&keys, shown.slide_keys()),
            "{n} slides: key index kept"
        );
        assert_eq!(face_parses(), parses, "{n} slides: no face parsed again");
        let after = s.change_work();
        eprintln!(
            "{n} slides: session read {} slides, compared {}, walked the deck {} times",
            after.slides_read - work.slides_read,
            after.slides_compared - work.slides_compared,
            after.whole_walks - work.whole_walks
        );
        assert_eq!(after.slides_read - work.slides_read, 1, "{n} slides");
        assert!(
            after.slides_compared - work.slides_compared <= 1,
            "{n} slides"
        );
        assert_eq!(after.whole_walks, work.whole_walks, "{n} slides");
    }
}

/// A section renamed keeps every slide and its key, so the slide key index stays; the section
/// runs are made again from the build's sections, and the slide list's header reads the new name.
#[test]
fn a_renamed_section_makes_the_runs_again_while_the_keys_stay() {
    let fonts = Arc::new(
        AppFonts::new(DirectorySource::new(font_dir())).expect("the app font set's lock reads"),
    );
    let mut s = Session::from_files(deck_of(20), ENTRY, Some(fonts));
    let mut shown = Shown::new(Snapshot::take(&mut s, doc_error), UiLanguage::default());
    let mut view = DeckView::default();
    let changes = shown.take_drawn_changes();
    view.rebuilt(&shown, &changes);
    edit(&mut s, &mut shown, &mut view, 3, "Slide warm");
    let names = |shown: &Shown| -> Vec<Option<String>> {
        shown.runs().iter().map(|run| run.name.clone()).collect()
    };
    assert_eq!(names(&shown), [Some("Part".to_owned())]);
    let (runs, keys) = (shown.runs_made(), Arc::clone(shown.slide_keys()));
    let source = String::from_utf8(s.files().read("deck.tsx").unwrap().to_vec()).unwrap();
    let from = source.find("name=\"Part\"").unwrap() + "name=\"".len();
    s.edit(&[SourcePatch {
        file: "deck.tsx".to_owned(),
        range: from..from + "Part".len(),
        text: "Results".to_owned(),
    }])
    .expect("the edit applies");
    shown.update(Snapshot::take(&mut s, doc_error));
    let changes = shown.take_drawn_changes();
    view.rebuilt(&shown, &changes);
    assert!(
        Arc::ptr_eq(&keys, shown.slide_keys()),
        "the key index is kept"
    );
    assert_eq!(shown.runs_made(), runs + 1, "the runs are made again");
    assert_eq!(names(&shown), [Some("Results".to_owned())]);
}
