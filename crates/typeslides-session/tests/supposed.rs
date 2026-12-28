//! Changes the session builds with before anyone makes them (`Session::suppose`): they are built
//! as an edit is and written nowhere; the first edit made over them, of any kind, writes them too
//! and one undo takes both back; an undo, a redo and a change from outside are made on the
//! document as it was made, in one build; a recorder is told of them with that first edit; and what
//! the watch reports of the session's own writes leaves them as they are.

use crate::common;
use crate::recorder::{Kept, replays, told};

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{compare, deck_copy, session};
use typecore_doc::Files;
use typecore_session::{
    Change, ComposedText, ComposedWords, Origin, Session, SessionError, SourcePatch, Typing,
};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_session::SlidesSession;

pub(crate) const MODULE: &str = "slides/more.tsx";
const ONE: &str = "slides/one.tsx";

const MORE: &str = r#"import { P, Slide, TextBox, Title } from "@typeslides/components";

export default function More() {
  return (
    <Slide layout="title-content" key="more">
      <Title>More</Title>
      <TextBox key="note" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "4cm" }}>
        <P>note</P>
      </TextBox>
    </Slide>
  );
}
"#;

fn text(s: &Session, file: &str) -> String {
    String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap()
}

fn files(s: &Session) -> Files {
    s.files().to_files().unwrap()
}

/// The patch that writes `to` over the first `from` of `file` as it stands.
fn patch(s: &Session, file: &str, from: &str, to: &str) -> SourcePatch {
    let start = text(s, file).find(from).unwrap();
    SourcePatch {
        file: file.into(),
        range: start..start + from.len(),
        text: to.into(),
    }
}

/// The changes that write a third slide: its module, and its import and element in the entry.
pub(crate) fn a_slide(s: &Session) -> Vec<Change> {
    let import = "import Two from \"./slides/two\";\n";
    vec![
        Change::Write {
            file: MODULE.into(),
            bytes: Some(MORE.as_bytes().to_vec()),
        },
        Change::Patch(patch(
            s,
            ENTRY,
            "    <Two />\n",
            "    <Two />\n    <More />\n",
        )),
        Change::Patch(patch(
            s,
            ENTRY,
            import,
            &format!("{import}import More from \"./slides/more\";\n"),
        )),
    ]
}

pub(crate) fn slides(s: &Session) -> usize {
    DeckModel::of(s.built().unwrap()).deck.slides.len()
}

/// The deck's files on disk, by path.
fn on_disk(root: &Path) -> Files {
    let mut out = typeslides_doc::read_folder(root).unwrap();
    out.retain(|path, _| !path.starts_with('.'));
    out
}

#[test]
fn supposed_changes_are_built_and_written_nowhere() {
    let root = deck_copy("supposed-nowhere");
    let mut s = Session::open(&root, None).unwrap();
    let (made, disk) = (files(&s), on_disk(&root));
    let before = s.built().cloned();
    let builds = s.work().builds;
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    assert!(s.supposes());
    assert_eq!(s.work().builds, builds + 1, "one build");
    assert_eq!(slides(&s), 3);
    compare(&s).unwrap();
    assert_eq!(on_disk(&root), disk, "nothing is written");
    assert_eq!(s.history().depth(), (0, 0), "and no step recorded");
    assert_eq!(s.made_files().unwrap(), made, "what leaves the session");

    assert!(s.forget_supposed().unwrap());
    assert!(!s.supposes());
    assert_eq!(s.work().builds, builds + 2);
    assert_eq!(files(&s), made);
    assert_eq!(s.built().cloned(), before, "the build is the one before");
    assert!(
        !s.forget_supposed().unwrap(),
        "nothing is supposed any more"
    );
    assert_eq!(s.work().builds, builds + 2, "and nothing built");
}

#[test]
fn a_draft_stays_open_where_nothing_is_supposed_to_forget() {
    let mut s = session();
    s.draft(&[Change::Patch(patch(&s, MODULE, ">More<", ">Less<"))])
        .unwrap();
    let builds = s.work().builds;
    assert!(!s.forget_supposed().unwrap());
    assert!(s.has_draft());
    assert_eq!(s.work().builds, builds);
    assert_eq!(s.history().depth(), (0, 0));
}

/// The first edit made over supposed changes, by the way it reaches the session, and the steps of
/// the history it makes.
type FirstEdit = (&'static str, usize, fn(&mut Session));

const FIRST_EDITS: &[FirstEdit] = &[
    ("a typed letter", 1, |s| {
        let mut letter = patch(s, MODULE, "note</P>", "s");
        letter.range = letter.range.start + 4..letter.range.start + 4;
        s.type_text(&letter, "more/note", Duration::ZERO).unwrap();
    }),
    ("typed patches", 1, |s| {
        let break_ = patch(s, MODULE, "note</P>", "no</P><P>te</P>");
        let caret = break_.range.start + "no</P><P>".len();
        let typing = Typing {
            node: "more/note",
            file: MODULE,
            from: break_.range.start + 2,
            caret,
            deletes: false,
            at: Duration::ZERO,
        };
        s.type_patches(&[break_], &typing).unwrap();
    }),
    ("a composition", 3, |s| {
        compose(s, 0, &["ㅎ", "하", "한"], false)
    }),
    ("a composition that leaves the words", 1, |s| {
        compose(s, 0, &[""], false);
    }),
    ("an edit", 1, |s| {
        s.edit(&[patch(s, MODULE, ">More<", ">Less<")]).unwrap();
    }),
    ("an edit of another module", 1, |s| {
        s.edit(&[patch(s, ONE, "매출 증가", "매출 감소")]).unwrap();
    }),
    ("a file written", 1, |s| {
        let less = MORE.replace(">More<", ">Less<").into_bytes();
        s.set_file(MODULE, Some(less)).unwrap();
    }),
    ("a value let go", 1, |s| {
        for to in [">a<", ">ab<", ">abc<"] {
            let was = text(s, MODULE);
            let from = was.find("<Title>").unwrap() + "<Title".len();
            let end = from + was[from..].find("</Title>").unwrap() + 1;
            let was = was[from..end].to_owned();
            s.draft(&[Change::Patch(patch(s, MODULE, &was, to))])
                .unwrap();
        }
        assert!(s.keep_draft().unwrap());
    }),
    ("an agent's edit", 1, |s| {
        let change = Change::Patch(patch(s, MODULE, ">More<", ">Less<"));
        let refused = s
            .agent_changes("Claude", vec![change], Vec::new(), |_| None::<()>)
            .unwrap();
        assert!(refused.is_none());
    }),
];

/// Commits the composition that showed `texts` at the character `offset` of the note's words,
/// begun by the key that ended the composition before it when it `joins` that.
fn compose(s: &mut Session, offset: usize, texts: &[&str], joins: bool) {
    let source = text(s, MODULE);
    let words = source.find("<P>").unwrap() + "<P>".len();
    let at = words
        + source[words..]
            .char_indices()
            .nth(offset)
            .map(|(at, _)| at)
            .unwrap();
    let texts: Vec<ComposedText> = texts
        .iter()
        .map(|t| ComposedText {
            patch: SourcePatch {
                file: MODULE.into(),
                range: at..at,
                text: (*t).to_owned(),
            },
            chars: t.chars().count(),
        })
        .collect();
    s.type_composed(&ComposedWords {
        key: "more/note",
        cell: None,
        node: "more/note",
        at: Duration::ZERO,
        paragraph: 0,
        offset,
        replaced: 0,
        texts: &texts,
        joins,
        splits: false,
    })
    .unwrap();
}

#[test]
fn the_first_edit_of_any_kind_takes_them_in() {
    for (i, (name, steps, edit)) in FIRST_EDITS.iter().enumerate() {
        let root = deck_copy(&format!("supposed-first-{i}"));
        let mut s = Session::open(&root, None).unwrap();
        let (made, disk) = (files(&s), on_disk(&root));
        let changes = a_slide(&s);
        s.suppose(&changes).unwrap();
        edit(&mut s);
        assert!(!s.supposes(), "{name}: they are the document's now");
        compare(&s).unwrap();
        assert_eq!(s.history().depth(), (*steps, 0), "{name}");
        let edited = files(&s);
        assert!(edited.contains_key(MODULE), "{name}");
        assert_eq!(on_disk(&root), edited, "{name}: every file is written");

        for _ in 0..*steps {
            assert!(files(&s).contains_key(MODULE), "{name}: until the first");
            assert!(s.undo().unwrap(), "{name}");
            compare(&s).unwrap();
        }
        assert_eq!(s.history().depth(), (0, *steps), "{name}");
        assert_eq!(files(&s), made, "{name}: one undo takes both back");
        assert_eq!(on_disk(&root), disk, "{name}: on disk too");

        while s.redo().unwrap() {}
        assert_eq!(files(&s), edited, "{name}: and a redo makes both again");
        assert_eq!(on_disk(&root), edited, "{name}");
        compare(&s).unwrap();
    }
}

/// A recorder hears nothing of changes that are only supposed, and of the edit that takes them in
/// as one change of the document as it was made, then of each step taken back and made again.
#[test]
fn a_recorder_is_told_of_them_with_the_edit_that_takes_them_in() {
    for (name, steps, edit) in FIRST_EDITS {
        let mut s = session();
        let made = files(&s);
        s.set_recorder(Box::new(Kept::default())).unwrap();
        s.suppose(&a_slide(&s)).unwrap();
        let (_, lent) = s.recorder_mut::<Kept>().unwrap();
        let lent = lent.sources().to_files().unwrap();
        assert_eq!(lent, made, "{name}: the files lent are those made");
        assert!(told(&s).is_empty(), "{name}: nobody made them yet");
        edit(&mut s);
        let step = match *name {
            "an agent's edit" => "Made(Agent { name: \"Claude\" })",
            _ => "Made(Edit)",
        };
        let heard: Vec<&str> = told(&s).iter().map(|t| t.step.as_str()).collect();
        assert_eq!(heard, [step], "{name}");
        replays(&s, &made);
        while s.undo().unwrap() {}
        assert_eq!(files(&s), made, "{name}");
        replays(&s, &made);
        while s.redo().unwrap() {}
        assert_eq!(told(&s).len(), 1 + 2 * steps, "{name}");
        replays(&s, &made);
    }
}

#[test]
fn the_step_after_the_first_edit_is_a_step_like_any_other() {
    let mut s = session();
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    s.edit(&[patch(&s, MODULE, ">More<", ">Less<")]).unwrap();
    let first = files(&s);
    s.edit(&[patch(&s, ONE, "매출 증가", "매출 감소")]).unwrap();
    assert!(s.undo().unwrap());
    assert_eq!(files(&s), first, "the module stays");
    compare(&s).unwrap();
}

/// The note's words, and where the step taken last stands in them.
type Seen = (String, Option<(usize, usize, usize)>);

/// Composes `texts` one after another in a module that is supposed or written, and takes every
/// step back: what each undo leaves.
fn undone(supposed: bool, texts: &[&[&str]]) -> Vec<Seen> {
    let mut s = session();
    let changes = a_slide(&s);
    match supposed {
        true => s.suppose(&changes).unwrap(),
        false => s.edit_changes(&changes).unwrap(),
    }
    let mut offset = 0;
    for shown in texts {
        compose(&mut s, offset, shown, offset > 0);
        offset += shown.last().unwrap().chars().count();
    }
    let steps: usize = texts.iter().map(|shown| shown.len()).sum();
    let mut seen = Vec::new();
    for _ in 0..steps {
        assert!(s.undo().unwrap());
        compare(&s).unwrap();
        let taken = s.history().taken();
        let mark = taken.map(|t| (t.mark.offset, t.mark.before, t.mark.after));
        let words = match s.files().contains_key(MODULE) {
            true => {
                let source = text(&s, MODULE);
                let from = source.find("<P>").unwrap() + "<P>".len();
                let to = from + source[from..].find("</P>").unwrap();
                source[from..to].to_owned()
            }
            // Taken back with the first step: the words as they were supposed.
            false => "note".to_owned(),
        };
        seen.push((words, mark));
    }
    assert_eq!(s.files().contains_key(MODULE), !supposed);
    seen
}

/// Text composed over supposed changes makes the steps it makes in a module that stands, and the
/// app selects the same words after each undo.
#[test]
fn composed_text_over_them_undoes_as_it_does_in_a_module_that_stands() {
    let typed: [&[&[&str]]; 3] = [
        // A syllable in three keys, then the first two of the next.
        &[&["ㅎ", "하", "한"], &["ㄱ", "그"]],
        // Two syllables committed at once, whose step the next composition begins after.
        &[&["한글"], &["ㄱ", "그"]],
        &[&["한"], &["글"], &["ㅇ"]],
    ];
    for texts in typed {
        assert_eq!(undone(true, texts), undone(false, texts), "{texts:?}");
    }
}

#[test]
fn a_draft_over_them_that_is_dropped_leaves_them_supposed() {
    let mut s = session();
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    let supposed = files(&s);
    s.draft(&[Change::Patch(patch(&s, MODULE, ">More<", ">Less<"))])
        .unwrap();
    assert!(s.supposes());
    assert!(s.drop_draft().unwrap());
    assert!(s.supposes());
    assert_eq!(files(&s), supposed);
    compare(&s).unwrap();
}

#[test]
fn a_draft_over_them_is_a_step_before_an_agents_edit_of_another_file() {
    let mut s = session();
    let made = files(&s);
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    s.draft(&[Change::Patch(patch(&s, MODULE, ">More<", ">Less<"))])
        .unwrap();
    let change = Change::Patch(patch(&s, ONE, "매출 증가", "매출 감소"));
    let refused = s
        .agent_changes("Claude", vec![change], Vec::new(), |_| None::<()>)
        .unwrap();
    assert!(refused.is_none());
    assert!(!s.has_draft() && !s.supposes());
    assert_eq!(
        s.history().depth(),
        (2, 0),
        "the draft's step, then the agent's"
    );
    compare(&s).unwrap();
    s.undo().unwrap();
    assert!(text(&s, MODULE).contains(">Less<"));
    assert!(text(&s, ONE).contains("매출 증가"));
    s.undo().unwrap();
    assert_eq!(files(&s), made);
    compare(&s).unwrap();
}

#[test]
fn an_agents_edit_refused_over_them_leaves_them_supposed() {
    let mut s = session();
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    let supposed = files(&s);
    let change = Change::Patch(patch(&s, MODULE, ">More<", ">Less<"));
    let refused = s
        .agent_changes("Claude", vec![change], Vec::new(), |_| Some(()))
        .unwrap();
    assert!(refused.is_some());
    assert!(s.supposes());
    assert_eq!(files(&s), supposed);
    assert_eq!(s.history().depth(), (0, 0));
    compare(&s).unwrap();
}

#[test]
fn an_undo_and_a_redo_are_made_on_the_document_as_it_was_made_in_one_build() {
    let root = deck_copy("supposed-undo");
    let mut s = Session::open(&root, None).unwrap();
    let made = files(&s);
    s.edit(&[patch(&s, ONE, "매출 증가", "매출 감소")]).unwrap();
    let edited = files(&s);
    for (undone, after) in [(true, &made), (false, &edited)] {
        let changes = a_slide(&s);
        s.suppose(&changes).unwrap();
        let builds = s.work().builds;
        assert!(match undone {
            true => s.undo().unwrap(),
            false => s.redo().unwrap(),
        });
        assert!(!s.supposes());
        assert_eq!(s.work().builds, builds + 1);
        assert_eq!(&files(&s), after);
        assert_eq!(&on_disk(&root), after);
        compare(&s).unwrap();
    }
    // Nothing to take again: they stand, and nothing is built.
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    let builds = s.work().builds;
    assert!(!s.redo().unwrap());
    assert!(s.supposes());
    assert_eq!(s.work().builds, builds);
}

#[test]
fn a_change_from_outside_is_made_on_the_document_as_it_was_made() {
    let mut s = session();
    let made = files(&s);
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    let builds = s.work().builds;

    // What the folder holds already, the entry as it was among it: no change.
    let same: BTreeMap<String, Option<Vec<u8>>> = [ENTRY, ONE]
        .map(|path| (path.to_owned(), made.get(path).cloned()))
        .into();
    assert!(!s.take_outside(same).unwrap());
    let gone = BTreeMap::from([(MODULE.to_owned(), None)]);
    assert!(!s.take_outside(gone).unwrap());
    assert!(s.supposes());
    assert_eq!(s.work().builds, builds, "nothing built");

    let entry = String::from_utf8(made[ENTRY].clone()).unwrap();
    let entry = entry.replace("19.05cm", "20cm").into_bytes();
    let outside = BTreeMap::from([(ENTRY.to_owned(), Some(entry.clone()))]);
    assert!(s.take_outside(outside).unwrap());
    assert!(!s.supposes());
    assert_eq!(s.work().builds, builds + 1);
    assert_eq!(files(&s)[ENTRY], entry);
    assert!(!files(&s).contains_key(MODULE));
    let origins: Vec<&Origin> = s.history().entries().iter().map(|e| &e.origin).collect();
    assert_eq!(origins, [&Origin::External]);
    compare(&s).unwrap();
    assert!(s.undo().unwrap());
    assert_eq!(files(&s), made);
}

/// A look for changes from outside, and whether it found one.
type Look = fn(&mut Session) -> Result<bool, SessionError>;

/// What the watch reports of the session's own writes builds nothing while changes are supposed.
#[test]
fn the_sessions_own_writes_leave_them_supposed() {
    let root = deck_copy("supposed-own-writes");
    let mut s = Session::open(&root, None).unwrap();
    // A window that takes the changes, and one that waits for a change before it takes them.
    let looks: [Look; 2] = [Session::poll, Session::outside_change];
    for (look, (from, to)) in looks
        .into_iter()
        .zip([("19.05cm", "20cm"), ("20cm", "21cm")])
    {
        // The entry itself written, which the supposed changes patch.
        s.edit(&[patch(&s, ENTRY, from, to)]).unwrap();
        let changes = a_slide(&s);
        s.suppose(&changes).unwrap();
        let builds = s.work().builds;
        let deadline = Instant::now() + Duration::from_secs(10);
        while !s.needs_drain() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(s.needs_drain(), "the watch reported the write");
        while s.needs_drain() {
            assert!(!look(&mut s).unwrap(), "no change from outside");
        }
        assert!(s.supposes());
        assert_eq!(s.work().builds, builds, "nothing built");
        assert!(s.forget_supposed().unwrap());
    }
}

/// One edit of a session.
type Edit = fn(&mut Session) -> Result<(), SessionError>;

#[test]
fn an_edit_over_them_whose_files_cannot_be_written_leaves_nothing_behind() {
    let root = deck_copy("supposed-unwritable");
    let mut s = Session::open(&root, None).unwrap();
    let (made, disk) = (files(&s), on_disk(&root));
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    // A folder stands where the module would be written.
    std::fs::create_dir(root.join(MODULE)).unwrap();
    let edits: [Edit; 2] = [
        |s| s.edit(&[patch(s, MODULE, ">More<", ">Less<")]),
        |s| {
            let letter = SourcePatch {
                range: 0..0,
                ..patch(s, MODULE, "note</P>", " ")
            };
            s.type_text(&letter, "more/note", Duration::ZERO)
        },
    ];
    for edit in edits {
        assert!(matches!(edit(&mut s), Err(SessionError::Io { .. })));
        assert!(!s.supposes());
        assert_eq!(s.history().depth(), (0, 0));
        assert_eq!(files(&s), made);
        assert_eq!(on_disk(&root), disk);
        compare(&s).unwrap();
        s.suppose(&changes).unwrap();
    }
}

#[test]
fn changes_supposed_again_take_the_place_of_those_before() {
    let mut s = session();
    let made = files(&s);
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    let less = MORE.replace(">More<", ">Less<").into_bytes();
    let mut others = changes.clone();
    others[0] = Change::Write {
        file: MODULE.into(),
        bytes: Some(less.clone()),
    };
    s.suppose(&others).unwrap();
    assert_eq!(files(&s)[MODULE], less);
    assert_eq!(slides(&s), 3);
    compare(&s).unwrap();
    s.suppose(&[]).unwrap();
    assert!(!s.supposes());
    assert_eq!(files(&s), made);
    compare(&s).unwrap();
}

#[test]
fn a_change_that_does_not_apply_supposes_nothing() {
    let mut s = session();
    let made = files(&s);
    let mut changes = a_slide(&s);
    changes.push(Change::Patch(SourcePatch {
        file: "slides/none.tsx".into(),
        range: 0..0,
        text: "x".into(),
    }));
    assert!(s.suppose(&changes).is_err());
    assert!(!s.supposes());
    assert_eq!(files(&s), made);
    compare(&s).unwrap();
}

#[test]
fn a_viewing_session_supposes_and_stays_refused_every_edit() {
    let mut s = Session::view_files(common::deck_files(), ENTRY, None);
    let made = files(&s);
    let changes = a_slide(&s);
    s.suppose(&changes).unwrap();
    assert!(s.supposes());
    assert_eq!(slides(&s), 3);
    assert_eq!(s.made_files().unwrap(), made);
    compare(&s).unwrap();

    let typed = patch(&s, MODULE, "note</P>", "words</P>");
    assert!(matches!(s.edit(&[typed]), Err(SessionError::Viewing)));
    assert!(s.supposes(), "a refused edit takes nothing in");
    assert_eq!(slides(&s), 3);

    assert!(s.forget_supposed().unwrap());
    assert_eq!(files(&s), made);
    assert_eq!(slides(&s), 2);
    compare(&s).unwrap();
}
