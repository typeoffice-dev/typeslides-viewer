//! A build of the session's files with some of them replaced, for reading only: a batch row
//! previewed with the row's values in the variables module ([`Session::preview_row`]), the deck
//! as a version of it had it ([`Session::preview_files`]). It equals a full build of the same
//! files, builds the slides the files replaced reach alone, does nothing for an edit of the
//! session until it is shown again, and leaves the session's files, history and build as they
//! stand.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_doc::{Built, DocError, Files, Work};
use typecore_registry::part::PartChanges;
use typecore_registry::steps::block_on;
use typecore_session::{PreviewBuild, Session, SourcePatch};
use typeslides_doc::{Axis, CONFIG, DeckModel, ENTRY, VariantSelection, build_variant};
use typeslides_registry::kinds::SLIDE;
use typeslides_session::SlidesSession;

use crate::common::{
    self, Rng, blue_png, corrected_deck, deck_copy, deck_files, deck_of, next_step,
};

/// The module a row's values are written in.
const ROW: &str = "row.ts";

/// The stack an app gives the worker that builds a deck, in bytes.
const WORKER_STACK: usize = 8 * 1024 * 1024;

fn row(client: &str) -> Vec<u8> {
    format!("export const client = \"{client}\";\n").into_bytes()
}

/// A deck of `n` slides, a container laying out the note of each, the slides `reading` titled
/// by the module [`ROW`].
fn deck(n: usize, reading: &[usize]) -> Files {
    let mut files = deck_of(n);
    files.insert(ROW.into(), row("Document"));
    for i in 0..n {
        let file = format!("slides/s{i}.tsx");
        let mut source = String::from_utf8(files[&file].clone())
            .unwrap()
            .replace("import { P,", "import { Box, P,")
            .replace(
                "<TextBox key=\"note\" frame={{ x: \"2cm\", y: \"5cm\", width: \"20cm\", height: \"4cm\" }}>",
                "<Box display=\"flex\" padding=\"1cm\"><TextBox key=\"note\" flexGrow={1}>",
            )
            .replace("</TextBox>", "</TextBox></Box>");
        assert!(source.contains("import { Box,") && source.contains("flexGrow={1}"));
        if reading.contains(&i) {
            source = format!("import {{ client }} from \"../row\";\n{source}")
                .replace(&format!("Slide {i}</Title>"), "{client}</Title>");
            assert!(source.contains("{client}"));
        }
        files.insert(file, source.into_bytes());
    }
    files
}

fn plain() -> VariantSelection {
    VariantSelection::default()
}

/// The full build of the files `s` holds with `text` in the module at `path`, in `variant`.
fn full(s: &Session, path: &str, text: &[u8], variant: &VariantSelection) -> Built {
    let mut files = s.files().to_files().expect("the files read");
    files.insert(path.into(), text.to_vec());
    build_variant(&files, ENTRY, None, variant).expect("the files build")
}

fn preview(s: &Session, path: &str, text: &[u8]) -> PreviewBuild {
    s.preview_row(path, text.to_vec(), plain())
        .unwrap_or_else(|e| panic!("the preview builds: {e}"))
}

fn assert_full(p: &PreviewBuild, s: &Session, text: &[u8], what: &str) {
    let expected = full(s, p.path(), text, p.session().variant());
    assert!(
        p.session().built() == Some(&expected),
        "{what}: the preview is the full build"
    );
}

fn describe(e: &DocError) -> String {
    e.to_string()
}

/// The patch retitling the slide `slides/s<i>.tsx`, which reads no module of its own.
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

fn slides(changes: &PartChanges) -> Vec<&str> {
    assert!(!changes.all, "the slides alone");
    changes.keys(SLIDE).collect()
}

/// What a build did of the slides: built, laid out, hashed.
fn slide_work(before: &Work, after: &Work) -> (u64, u64, u64) {
    (
        after.parts.parts_built - before.parts.parts_built,
        after.parts.parts_laid_out - before.parts.parts_laid_out,
        after.parts.parts_hashed - before.parts.parts_hashed,
    )
}

#[test]
fn a_row_builds_the_slides_that_read_it_and_the_next_row_does_the_same() {
    for n in [20, 80] {
        let s = Session::from_files(deck(n, &[3, 17]), ENTRY, None);
        let mut p = preview(&s, ROW, &row("Hanbit"));
        assert_full(&p, &s, &row("Hanbit"), "the first row");
        let first = p.work();
        assert_eq!(
            slide_work(&Work::default(), &first),
            (2, 2, 2),
            "{n} slides"
        );
        assert_eq!(first.transforms, 1, "{n} slides: the module replaced alone");
        let shown = p.snapshot(describe);
        assert_eq!(slides(&shown.drawn_changes), ["s17", "s3"]);
        assert!(shown.viewing && shown.problem.is_none());

        p.show(&s, row("Mirae")).expect("builds");
        assert_full(&p, &s, &row("Mirae"), "the next row");
        let next = p.work();
        assert_eq!(slide_work(&first, &next), (2, 2, 2), "{n} slides");
        assert_eq!(next.evaluations, first.evaluations + 1);
        assert_eq!(
            next.full_evaluations, first.full_evaluations,
            "{n} slides: the engine is kept"
        );
        assert_eq!(slides(&p.snapshot(describe).drawn_changes), ["s17", "s3"]);

        // The same row again builds nothing.
        p.show(&s, row("Mirae")).expect("builds");
        assert_eq!(p.work(), next);
        assert!(slides(&p.snapshot(describe).drawn_changes).is_empty());
    }
}

#[test]
fn a_live_edit_with_a_preview_open_does_no_preview_work() {
    let files = deck(40, &[3, 17]);
    let mut s = Session::from_files(files.clone(), ENTRY, None);
    let mut alone = Session::from_files(files, ENTRY, None);
    let mut p = preview(&s, ROW, &row("Hanbit"));
    let shown = p.work();
    for title in ["One", "Two", "Three"] {
        let edit = retitle(&s, 8, title);
        s.edit(std::slice::from_ref(&edit)).unwrap();
        alone.edit(&[edit]).unwrap();
        assert_eq!(p.work(), shown, "an edit builds nothing of the preview");
        assert!(p.is_stale(&s));
        assert_eq!(s.work(), alone.work(), "nor anything more of the session");
    }
    assert!(s.built() == alone.built());
    // Shown again: one build takes the edited slide, the row's values kept.
    p.show(&s, row("Hanbit")).expect("builds");
    assert!(!p.is_stale(&s));
    assert_full(&p, &s, &row("Hanbit"), "after the edits");
    let after = p.work();
    assert_eq!(slide_work(&shown, &after), (1, 1, 1));
    assert_eq!(after.evaluations, shown.evaluations + 1);
    assert_eq!(
        slides(&p.snapshot(describe).drawn_changes),
        ["s17", "s3", "s8"]
    );
}

#[test]
fn the_session_previewed_is_left_as_it_stands() {
    let files = deck(6, &[1]);
    let mut s = Session::from_files(files.clone(), ENTRY, None);
    s.edit(&[retitle(&s, 4, "Edited")]).unwrap();
    s.take_changes();
    s.take_drawn_changes();
    let live = s.built().expect("builds").clone();
    let (work, mark, depth, builds) = (
        s.work(),
        s.files_mark(),
        s.history().depth(),
        s.build_number(),
    );
    let mut p = preview(&s, ROW, &row("Hanbit"));
    p.show(&s, row("Mirae")).expect("builds");
    drop(p);
    assert!(s.built() == Some(&live));
    assert_eq!(s.work(), work);
    assert_eq!(s.files_mark(), mark);
    assert_eq!((s.history().depth(), s.build_number()), (depth, builds));
    assert!(slides(&s.take_drawn_changes()).is_empty() && slides(&s.take_changes()).is_empty());
    assert_eq!(s.files().read(ROW).unwrap().to_vec(), files[ROW]);
    // The next edit is still one slide's.
    s.edit(&[retitle(&s, 4, "Again")]).unwrap();
    assert_eq!(slide_work(&work, &s.work()), (1, 1, 1));
}

/// Through every change of the session, those of the module replaced among them, the preview
/// shown again is the full build of the session's files with its own text in that module.
#[test]
fn the_preview_equals_the_full_build_through_every_change_of_the_session() {
    const TWO: &str = "slides/two.tsx";
    let own = |title: &str| {
        String::from_utf8(deck_files()[TWO].clone())
            .unwrap()
            .replace("지역별 현황", title)
            .into_bytes()
    };
    for seed in [5, 29] {
        let mut s = common::session();
        let mut rng = Rng::new(seed);
        let mut p = preview(&s, TWO, &own("Row 0"));
        for i in 1..=30 {
            let step = next_step(&s.files().to_files().unwrap(), &mut rng, true);
            step.run(&mut s);
            // Every third change waits for the one after it.
            if i % 3 == 0 {
                continue;
            }
            let text = own(&format!("Row {}", i / 4));
            p.show(&s, text.clone())
                .unwrap_or_else(|e| panic!("seed {seed} step {i} {step:?}: {e}"));
            assert_full(&p, &s, &text, &format!("seed {seed} step {i} {step:?}"));
            // What the two share is the session's as it was: its own build is the full one too.
            let files = s.files().to_files().expect("the files read");
            let own = build_variant(&files, ENTRY, None, s.variant()).expect("the files build");
            assert!(
                s.built() == Some(&own),
                "seed {seed} step {i} {step:?}: the session's build"
            );
        }
    }
}

#[test]
fn a_preview_builds_in_the_variant_asked_for() {
    let mut files = deck(6, &[1]);
    files.insert(
        CONFIG.into(),
        br#"{ "variants": { "size": [
          { "id": "a4", "label": "A4", "width": "21cm", "height": "29.7cm" } ] } }"#
            .to_vec(),
    );
    let s = Session::from_files(files, ENTRY, None);
    let mut a4 = plain();
    a4.set(Axis::Size, Some("a4".into()));
    let mut p = s
        .preview_row(ROW, row("Hanbit"), a4.clone())
        .unwrap_or_else(|e| panic!("builds: {e}"));
    assert_eq!(p.session().variant(), &a4);
    assert!(s.variant().is_default(), "the session's stays");
    assert_full(&p, &s, &row("Hanbit"), "A4");
    p.show(&s, row("Mirae")).expect("builds");
    assert_full(&p, &s, &row("Mirae"), "A4, the next row");
}

#[test]
fn a_text_that_does_not_build_keeps_the_build_before() {
    let s = Session::from_files(deck(6, &[1]), ENTRY, None);
    assert!(
        s.preview_row(ROW, b"export const other = 1;\n".to_vec(), plain())
            .is_err()
    );
    let mut p = preview(&s, ROW, &row("Hanbit"));
    assert!(p.show(&s, b"export const other = 1;\n".to_vec()).is_err());
    let failed = p.snapshot(describe);
    assert!(failed.problem.is_some() && failed.sites.is_some());
    assert_full(&p, &s, &row("Hanbit"), "the row before");
    p.show(&s, row("Mirae")).expect("builds again");
    assert_full(&p, &s, &row("Mirae"), "the next row");
}

/// A preview of a change that writes more files than the module holds each of them, one the
/// document has not as well, and gives back those the next change does not write.
#[test]
fn a_preview_holds_every_file_a_change_writes_and_gives_back_those_of_the_one_before() {
    const TITLED: &str = "slides/s4.tsx";
    const ADDED: &str = "added.ts";
    let mut s = Session::from_files(deck(8, &[1, 3]), ENTRY, None);
    let titled = String::from_utf8(s.files().read(TITLED).unwrap().to_vec()).unwrap();
    assert!(titled.contains("Slide 4</Title>"));
    let titled = titled
        .replace("Slide 4</Title>", "{added}</Title>")
        .replacen("import ", "import { added } from \"../added\";\nimport ", 1);
    let others = BTreeMap::from([
        (TITLED.to_owned(), titled.into_bytes()),
        (
            ADDED.to_owned(),
            b"export const added = \"Added\";\n".to_vec(),
        ),
    ]);
    let with = |s: &Session, others: &BTreeMap<String, Vec<u8>>, text: &[u8]| {
        let mut files = s.files().to_files().expect("the files read");
        files.extend(others.clone());
        files.insert(ROW.into(), text.to_vec());
        build_variant(&files, ENTRY, None, &plain()).expect("the files build")
    };
    let live = s.built().cloned();

    let mut p = s.preview_row_unbuilt(ROW, row("Hanbit"), plain());
    p.set_with(&s, row("Hanbit"), others.clone());
    block_on(p.build()).expect("builds");
    let expected = with(&s, &others, &row("Hanbit"));
    assert!(p.session().built() == Some(&expected), "every file is held");
    assert!(s.built() == live.as_ref(), "the document keeps its build");
    assert!(!s.files().contains_key(ADDED));

    // An edit of the document under a file replaced shows when the file is given back.
    s.edit(&[retitle(&s, 4, "Edited"), retitle(&s, 5, "Too")])
        .unwrap();
    p.set_with(&s, row("Mirae"), others.clone());
    block_on(p.build()).expect("builds");
    let expected = with(&s, &others, &row("Mirae"));
    assert!(p.session().built() == Some(&expected), "over the edit");
    let before = p.work();
    p.set(&s, row("Mirae"));
    block_on(p.build()).expect("builds");
    assert_full(&p, &s, &row("Mirae"), "the others are given back");
    assert_eq!(slide_work(&before, &p.work()), (1, 1, 1), "the one slide");
    assert!(!p.session().files().contains_key(ADDED));
}

/// A preview is made in steps between a window's frames, and holds what the session has not
/// built yet.
#[test]
fn a_preview_built_in_steps_holds_the_change_the_session_put_off() {
    let mut s = Session::from_files(deck(6, &[1]), ENTRY, None);
    s.put_off_builds(true);
    s.edit(&[retitle(&s, 4, "Put off")]).unwrap();
    assert!(s.build_waits());
    let p = block_on(s.preview_row_unbuilt(ROW, row("Hanbit"), plain()).built())
        .unwrap_or_else(|e| panic!("builds: {e}"));
    assert_full(&p, &s, &row("Hanbit"), "the change put off is in it");
    assert!(s.build_waits(), "the session's build still waits");
}

/// Runs `build` on a thread of its own with an app worker's stack.
fn apart<T: Send + 'static>(build: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(WORKER_STACK)
        .spawn(build)
        .unwrap()
        .join()
        .unwrap()
}

/// Each row of a preview is built on a thread of its own, the engine and the memo kept from the
/// one before.
#[test]
fn each_row_of_a_preview_builds_on_a_thread_of_its_own() {
    let mut s = Session::from_files(deck(6, &[1]), ENTRY, None);
    let unbuilt = s.preview_row_unbuilt(ROW, row("Hanbit"), plain());
    let mut p = apart(move || block_on(unbuilt.built()).unwrap_or_else(|e| panic!("builds: {e}")));
    assert_full(&p, &s, &row("Hanbit"), "the first row, built apart");
    let first = p.work();
    for (i, client) in ["Mirae", "Donghae", "Seohae"].iter().enumerate() {
        s.edit(&[retitle(&s, 4, &format!("Edited {i}"))]).unwrap();
        p.set(&s, row(client));
        p = apart(move || {
            block_on(p.build()).unwrap_or_else(|e| panic!("builds: {e}"));
            p
        });
        assert_full(&p, &s, &row(client), "another row, built apart");
    }
    assert_eq!(
        p.work().full_evaluations,
        first.full_evaluations,
        "the engine is kept from thread to thread"
    );
}

/// Previews opened and closed, and rows shown one after another, leave held what one holds.
#[test]
fn k_previews_and_k_rows_leave_nothing_held() {
    let s = Session::from_files(deck(12, &[1]), ENTRY, None);
    let live = s.built().expect("builds");
    let held = || {
        let deck = &DeckModel::of(live).deck;
        (
            Arc::strong_count(&live.model),
            Arc::strong_count(deck),
            Arc::strong_count(&deck.slides[5]),
            Arc::strong_count(&live.sites),
        )
    };
    let before = held();
    let mut open = Vec::new();
    for k in 0..5 {
        let mut p = preview(&s, ROW, &row(&format!("Row {k}")));
        let first = Arc::downgrade(&p.session().built().unwrap().model);
        open.push(held());
        for next in 0..4 {
            p.show(&s, row(&format!("Row {k}.{next}"))).expect("builds");
        }
        assert!(first.upgrade().is_none(), "the first row's build is let go");
        assert!(held().2 <= open[0].2, "the rows share a slide they leave");
    }
    assert!(open.iter().all(|o| *o == open[0]), "{open:?}");
    assert_eq!(held(), before);
}

/// A corrected picture the session puts off is its provisional one in the preview too, with
/// nothing computed for it; once the session has computed it, the same row shown again has it.
#[test]
fn a_preview_computes_no_picture_the_session_puts_off() {
    let mut files = corrected_deck("20%", None);
    files.insert(ROW.into(), row("Document"));
    let two = String::from_utf8(files["slides/two.tsx"].clone())
        .unwrap()
        .replace("지역별 현황", "{client}");
    files.insert(
        "slides/two.tsx".into(),
        format!("import {{ client }} from \"../row\";\n{two}").into_bytes(),
    );
    let mut s = Session::from_files(files, ENTRY, None);
    assert_eq!(s.work().pictures_previewed, 1);
    let mut p = preview(&s, ROW, &row("Hanbit"));
    let work = p.work();
    assert_eq!((work.pictures_corrected, work.pictures_previewed), (0, 0));
    assert!(p.session().bakes_idle(), "and nothing started");
    let mark = s.files_mark();
    assert!(common::landed(&mut s), "the session computes it");
    assert_eq!(s.files_mark(), mark, "with no file changed");
    assert!(p.is_stale(&s), "the build of it is told all the same");
    p.show(&s, row("Hanbit")).expect("builds");
    assert!(!p.is_stale(&s));
    assert_eq!(p.work().pictures_corrected, 0);
    assert_full(&p, &s, &row("Hanbit"), "with the picture computed");
    let shown = p.work();
    p.show(&s, row("Hanbit")).expect("builds");
    assert_eq!(p.work(), shown, "and nothing more until the next one");
}

/// The files a deck of `then` has otherwise than one of `now`, with no bytes for those it has
/// not.
fn otherwise(then: &Files, now: &Files) -> BTreeMap<String, Option<Vec<u8>>> {
    let paths: BTreeSet<&String> = then.keys().chain(now.keys()).collect();
    let differs = |path: &&String| then.get(*path) != now.get(*path);
    let file = |path: &String| (path.clone(), then.get(path).cloned());
    paths.into_iter().filter(differs).map(file).collect()
}

/// The deck as a version had it, beside the deck of the session: a slide written otherwise, one
/// taken out since with its file, and a module another slide reads. Those slides alone are built
/// and laid out; where a picture was made since as well, every slide is laid out again.
#[test]
fn a_version_builds_beside_the_session_as_it_does_alone() {
    for (n, picture) in [(20, true), (80, true), (20, false), (80, false)] {
        let then = deck(n + 1, &[3]);
        let mut now = deck(n, &[3]);
        let s4 = String::from_utf8(now["slides/s4.tsx"].clone()).unwrap();
        let written = |s4: &str| s4.replace("Slide 4<", "Retitled<").into_bytes();
        now.insert("slides/s4.tsx".into(), written(&s4));
        now.insert(ROW.into(), row("Hanbit"));
        if picture {
            now.insert("img/new.png".into(), blue_png());
        }
        let files = otherwise(&then, &now);
        assert_eq!(
            files.len(),
            if picture { 5 } else { 4 },
            "{:?}",
            files.keys()
        );
        assert_eq!(files.get("img/new.png"), picture.then_some(&None));
        let expected = build_variant(&then, ENTRY, None, &plain()).expect("the version builds");

        let s = Session::from_files(now.clone(), ENTRY, None);
        let (work, mark) = (s.work(), s.files_mark());
        let mut p = s.preview_files(files.clone(), plain());
        assert_eq!(
            p.work(),
            Work::default(),
            "{n} slides: nothing is built yet"
        );
        block_on(p.build()).unwrap_or_else(|e| panic!("{n} slides: {e}"));
        assert!(p.session().built() == Some(&expected), "{n} slides");
        assert_eq!(p.session().files().to_files().unwrap(), then);
        let laid_out = if picture { n as u64 + 1 } else { 3 };
        assert_eq!(
            slide_work(&Work::default(), &p.work()),
            (3, laid_out, laid_out),
            "{n} slides, a picture made since: {picture}"
        );
        let drawn = p.snapshot(describe).drawn_changes;
        assert!(
            ["s3", "s4"]
                .iter()
                .all(|slide| slides(&drawn).contains(slide))
        );
        assert_eq!(
            (s.work(), s.files_mark()),
            (work, mark),
            "nothing of the session"
        );

        // A deck that does not build now has versions that did.
        now.insert("slides/s4.tsx".into(), written(&s4.replace("</Title>", "")));
        let s = Session::from_files(now, ENTRY, None);
        assert!(s.problem().is_some());
        let mut p = s.preview_files(files, plain());
        block_on(p.build()).unwrap_or_else(|e| panic!("{n} slides: {e}"));
        assert!(p.session().built() == Some(&expected), "{n} slides");
    }
}

/// A build of replaced files kept while the session is edited takes the edit and the files given
/// anew in one build of the slides they reach; a file no longer replaced is the session's again,
/// one it changed under the other among them. Where a picture the session has not was replaced
/// too, every slide is laid out again.
#[test]
fn replaced_files_are_given_anew_over_an_edited_session() {
    for (n, picture) in [(20, true), (80, true), (20, false), (80, false)] {
        let mut s = Session::from_files(deck(n, &[3]), ENTRY, None);
        let source = |s: &Session, i: usize| {
            let bytes = s
                .files()
                .read(&format!("slides/s{i}.tsx"))
                .expect("the slide");
            String::from_utf8(bytes.to_vec()).unwrap()
        };
        let titled = |s: &Session, i: usize, title: &str| {
            let written = source(s, i).replace(&format!("Slide {i}<"), &format!("{title}<"));
            (format!("slides/s{i}.tsx"), Some(written.into_bytes()))
        };
        let equals_full =
            |p: &PreviewBuild, s: &Session, files: &BTreeMap<String, Option<Vec<u8>>>| {
                let mut all = s.files().to_files().expect("the files read");
                for (path, bytes) in files {
                    match bytes {
                        Some(bytes) => all.insert(path.clone(), bytes.clone()),
                        None => all.remove(path),
                    };
                }
                let expected = build_variant(&all, ENTRY, None, &plain()).expect("the files build");
                assert!(p.session().built() == Some(&expected), "{n} slides");
                assert_eq!(p.session().files().to_files().unwrap(), all, "{n} slides");
            };

        let mut first = BTreeMap::from([titled(&s, 4, "Offered 4"), titled(&s, 5, "Offered 5")]);
        if picture {
            first.insert("img/offered.png".into(), Some(blue_png()));
        }
        let mut p = s.preview_files(first.clone(), plain());
        block_on(p.build()).unwrap_or_else(|e| panic!("{n} slides: {e}"));
        equals_full(&p, &s, &first);
        p.snapshot(describe);

        // The session edits a slide of its own, and one the preview has otherwise.
        for i in [5, 7] {
            let patch = retitle(&s, i, "Edited");
            s.edit(&[patch]).expect("the edit is made");
        }
        let second = BTreeMap::from([titled(&s, 4, "Offered again")]);
        let before = p.work();
        p.set_files(&s, second.clone());
        block_on(p.build()).unwrap_or_else(|e| panic!("{n} slides: {e}"));
        equals_full(&p, &s, &second);
        let laid_out = if picture { n as u64 } else { 3 };
        assert_eq!(
            slide_work(&before, &p.work()),
            (3, laid_out, laid_out),
            "{n} slides, a picture taken away: {picture}"
        );
        assert_eq!(
            slides(&p.snapshot(describe).drawn_changes),
            ["s4", "s5", "s7"]
        );

        // The same files once more, with nothing changed since, build nothing.
        let before = p.work();
        p.set_files(&s, second);
        block_on(p.build()).unwrap_or_else(|e| panic!("{n} slides: {e}"));
        assert_eq!(p.work(), before, "{n} slides");
    }
}

/// A copy is edited, undone and told of outside changes as a deck is, each edit building the
/// slide it is of alone; the deck beside it changes in nothing.
#[test]
fn a_copy_is_edited_apart_from_its_deck() {
    let mut files = deck(20, &[]);
    let s = Session::from_files(files.clone(), ENTRY, None);
    let (work, mark) = (s.work(), s.files_mark());
    let path = "slides/s4.tsx";
    let was = String::from_utf8(files[path].clone()).unwrap();
    let given = was.replace("Slide 4<", "Proposed<");
    let mut copy = s.copy_apart([(path.to_owned(), Some(given.clone().into_bytes()))].into());
    assert!(copy.build_waits() && !copy.is_viewing());
    block_on(copy.build_put_off());
    let built_as = |copy: &Session, files: &BTreeMap<String, Vec<u8>>| {
        let expected = build_variant(files, ENTRY, None, &plain()).expect("the copy builds");
        assert!(copy.built() == Some(&expected));
        assert_eq!(&copy.files().to_files().unwrap(), files);
    };
    files.insert(path.into(), given.clone().into_bytes());
    built_as(&copy, &files);

    let before = copy.work();
    let at = given.find("Proposed").unwrap();
    copy.edit(&[SourcePatch {
        file: path.into(),
        range: at..at + "Proposed".len(),
        text: "Edited".into(),
    }])
    .unwrap();
    assert_eq!(slide_work(&before, &copy.work()), (1, 1, 1));
    let edited = given.replace("Proposed", "Edited").into_bytes();
    files.insert(path.into(), edited.clone());
    built_as(&copy, &files);
    assert!(copy.undo().unwrap());
    files.insert(path.into(), given.into_bytes());
    built_as(&copy, &files);
    assert!(!copy.undo().unwrap(), "what it was made with is no step");
    assert!(
        copy.take_outside([(path.to_owned(), Some(edited.clone()))].into())
            .unwrap()
    );
    files.insert(path.into(), edited);
    built_as(&copy, &files);
    assert_eq!(
        (s.work(), s.files_mark()),
        (work, mark),
        "nothing of the deck"
    );
}

/// A picture the version has otherwise is the version's own however little of the deck's files
/// is held: at its path the folder holds the deck's.
#[test]
fn a_picture_of_a_version_is_not_read_from_the_folder() {
    const PICTURE: &str = "img/a.png";
    let root = deck_copy("version-picture");
    let mut s = Session::open(&root, None).unwrap();
    let original = std::fs::read(root.join(PICTURE)).unwrap();
    let mut p = s.preview_files(
        BTreeMap::from([(PICTURE.into(), Some(blue_png()))]),
        plain(),
    );
    block_on(p.build()).unwrap_or_else(|e| panic!("{e}"));
    s.set_asset_budget(0);
    let assets = |s: &Session| {
        DeckModel::of(s.built().expect("builds"))
            .deck
            .assets
            .clone()
    };
    assert_eq!(assets(&s).get(PICTURE), None, "the session's is released");
    assert_eq!(
        assets(p.session()).load(PICTURE).map(|b| b.to_vec()),
        Ok(blue_png())
    );
    assert_eq!(assets(&s).load(PICTURE).map(|b| b.to_vec()), Ok(original));
}
