//! Editing a slide's effects through the session: every edit kind is one patch of the slide's
//! source, the fast path builds the same deck the full path builds from the same files, the
//! slide's effect rows are what the edit says, and undo and redo return through each step.

mod common;

use common::session;
use slideglance_author::edit::{
    EffectValue, add_effect, add_effect_for_shape, move_effect, remove_effect, set_effect_prop,
};
use slideglance_doc::{DeckModel, ENTRY};
use slideglance_model::effects::{EffectClass, EffectStart, effect_rows};
use slideglance_session::Session;
use typecore_author::edit::Patch;
use typecore_author::position;
use typecore_doc::Built;
use typecore_registry::Source;
use typecore_session::SourcePatch;

const FILE: &str = "slides/one.tsx";

fn text(s: &Session) -> String {
    String::from_utf8(s.files().read(FILE).unwrap().to_vec()).unwrap()
}

fn slide_source(s: &Session) -> Source {
    let source = text(s);
    let (line, column) = position(&source, source.find("<Slide").unwrap());
    Source {
        file: FILE.into(),
        line,
        column,
        end_line: line,
        end_column: column,
    }
}

fn apply(s: &mut Session, patches: Vec<Patch>) {
    let patches: Vec<SourcePatch> = patches
        .into_iter()
        .map(|p| SourcePatch {
            file: p.file,
            range: p.range,
            text: p.text,
        })
        .collect();
    s.edit(&patches).unwrap();
    assert!(
        s.problem().is_none(),
        "{:?}",
        s.problem().map(ToString::to_string)
    );
}

fn rows(s: &Session) -> Vec<(String, EffectStart, EffectClass)> {
    let built: &Built = s.built().unwrap();
    let deck_model = DeckModel::of(built);
    deck_model.deck.slides[0]
        .slide
        .timing
        .as_deref()
        .map(effect_rows)
        .unwrap_or_default()
        .into_iter()
        .map(|r| (r.spid, r.start, r.class))
        .collect()
}

fn same_as_full(s: &Session) {
    let full = slideglance_doc::build(s.files(), ENTRY, None).unwrap();
    assert!(
        s.built() == Some(&full),
        "the fast path differs from the full path"
    );
}

#[test]
fn every_effect_edit_equals_the_full_path_and_undoes() {
    let mut s = session();
    assert!(rows(&s).is_empty());
    let mut texts = vec![text(&s)];
    let mut counts = vec![0usize];
    let mut step = |s: &mut Session, f: &dyn Fn(&str, &Source) -> Vec<Patch>, count: usize| {
        let patches = f(&text(s), &slide_source(s));
        assert!(!patches.is_empty());
        apply(s, patches);
        same_as_full(s);
        assert_eq!(rows(s).len(), count);
        texts.push(text(s));
        counts.push(count);
    };
    step(
        &mut s,
        &|t, at| add_effect(FILE, t, at, None, "Fade", "note", None).unwrap(),
        1,
    );
    step(
        &mut s,
        &|t, at| add_effect(FILE, t, at, None, "FlyIn", "logo", Some("left")).unwrap(),
        2,
    );
    step(
        &mut s,
        &|t, at| {
            let v = EffectValue::Text("withPrevious".into());
            set_effect_prop(FILE, t, at, 1, "start", Some(&v)).unwrap()
        },
        2,
    );
    assert_eq!(rows(&s)[1].1, EffectStart::With);
    step(
        &mut s,
        &|t, at| {
            let v = EffectValue::Number(2.0);
            set_effect_prop(FILE, t, at, 0, "duration", Some(&v)).unwrap()
        },
        2,
    );
    step(&mut s, &|t, at| move_effect(FILE, t, at, 1, 0).unwrap(), 2);
    // The moved effect is first and keeps starting with the previous one: it starts with the slide.
    assert_eq!(rows(&s)[0].1, EffectStart::With);
    step(&mut s, &|t, at| remove_effect(FILE, t, at, 0).unwrap(), 1);
    step(&mut s, &|t, at| remove_effect(FILE, t, at, 0).unwrap(), 0);
    for i in (0..texts.len() - 1).rev() {
        assert!(s.undo().unwrap());
        same_as_full(&s);
        assert_eq!(text(&s), texts[i]);
        assert_eq!(rows(&s).len(), counts[i]);
    }
    for i in 1..texts.len() {
        assert!(s.redo().unwrap());
        same_as_full(&s);
        assert_eq!(text(&s), texts[i]);
        assert_eq!(rows(&s).len(), counts[i]);
    }
}

#[test]
fn one_effect_edit_builds_the_one_slide_again() {
    let mut s = session();
    let before = s.work();
    let patches = add_effect(
        FILE,
        &text(&s),
        &slide_source(&s),
        None,
        "Fade",
        "note",
        None,
    )
    .unwrap();
    assert_eq!(patches.len(), 1);
    apply(&mut s, patches);
    let after = s.work();
    assert_eq!(
        after.parts.parts_built,
        before.parts.parts_built + 1,
        "{before:?} {after:?}"
    );
    assert_eq!(
        after.transforms,
        before.transforms + 1,
        "{before:?} {after:?}"
    );
    assert_eq!(
        after.full_evaluations, before.full_evaluations,
        "{before:?} {after:?}"
    );
    assert!(
        after.parts.parts_reused > before.parts.parts_reused,
        "{before:?} {after:?}"
    );
}

#[test]
fn a_first_effect_that_starts_with_the_previous_one_starts_with_the_slide() {
    let mut s = session();
    let add = add_effect(
        FILE,
        &text(&s),
        &slide_source(&s),
        None,
        "Fade",
        "note",
        None,
    )
    .unwrap();
    apply(&mut s, add);
    let v = EffectValue::Text("withPrevious".into());
    let set = set_effect_prop(FILE, &text(&s), &slide_source(&s), 0, "start", Some(&v)).unwrap();
    apply(&mut s, set);
    same_as_full(&s);
    let timing = DeckModel::of(s.built().unwrap()).deck.slides[0]
        .slide
        .timing
        .clone()
        .unwrap();
    assert_eq!(
        effect_rows(&timing)[0].step,
        0,
        "the effect starts with the slide"
    );
    assert!(
        format!("{timing:?}").contains("OnBegin"),
        "the first step begins with the main sequence as PowerPoint writes it"
    );
    assert_eq!(rows(&s)[0].1, EffectStart::With);
}

fn source_at(s: &Session, needle: &str) -> Source {
    let source = text(s);
    let (line, column) = position(&source, source.find(needle).unwrap());
    Source {
        file: FILE.into(),
        line,
        column,
        end_line: line,
        end_column: column,
    }
}

#[test]
fn an_effect_for_a_shape_without_a_key_gives_it_a_key_in_one_undo_step() {
    let mut s = session();
    // The shape loses the key the deck gave it.
    let source = text(&s);
    let at = source.find(" key=\"note\"").unwrap();
    s.edit(&[SourcePatch {
        file: FILE.into(),
        range: at..at + " key=\"note\"".len(),
        text: String::new(),
    }])
    .unwrap();
    assert!(s.problem().is_none());
    let before = s.work();
    let depth = s.history().depth().0;
    let patches = add_effect_for_shape(
        FILE,
        &text(&s),
        &slide_source(&s),
        &source_at(&s, "<TextBox"),
        None,
        "Fade",
        None,
    )
    .unwrap();
    assert_eq!(patches.len(), 1, "one patch of the slide's source");
    let keyed_text = {
        apply(&mut s, patches);
        text(&s)
    };
    assert!(keyed_text.contains("<TextBox key=\""), "{keyed_text}");
    assert_eq!(s.history().depth().0, depth + 1, "one step of the history");
    same_as_full(&s);
    assert_eq!(rows(&s).len(), 1);
    let after = s.work();
    assert_eq!(
        after.parts.parts_built,
        before.parts.parts_built + 1,
        "{before:?} {after:?}"
    );
    assert_eq!(
        after.transforms,
        before.transforms + 1,
        "{before:?} {after:?}"
    );
    assert_eq!(
        after.full_evaluations, before.full_evaluations,
        "{before:?} {after:?}"
    );
    // Undo takes the key and the effect together, redo brings them back.
    assert!(s.undo().unwrap());
    same_as_full(&s);
    assert!(rows(&s).is_empty());
    assert!(!text(&s).contains("<TextBox key=\""));
    assert!(s.redo().unwrap());
    same_as_full(&s);
    assert_eq!(text(&s), keyed_text);
    assert_eq!(rows(&s).len(), 1);
}
