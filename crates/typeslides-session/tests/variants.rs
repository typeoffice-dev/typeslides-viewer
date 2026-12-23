//! Document variants (viewer.md 「문서 변형」): the session builds in the variant a window views,
//! once in full when it changes, and every edit after it through the fast path in that variant,
//! equal to the full build of the same files in the same variant.

use crate::common;

use common::{Rng, deck_files, next_step};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_session::Session;
use typecore_session::SourcePatch;
use typeslides_doc::build_variant;
use typeslides_doc::{Axis, CONFIG, DeckModel, ENTRY, VariantSelection};
use typeslides_session::SlidesSession;

const CONFIG_TEXT: &str = r#"{
  "variants": {
    "size": [
      { "id": "a4", "label": "A4 handout", "width": "21cm", "height": "29.7cm" },
      { "id": "square", "label": "Square", "width": "20cm", "height": "20cm", "fit": "cover" }
    ]
  }
}
"#;

fn files() -> Files {
    let mut files = deck_files();
    files.insert(CONFIG.into(), CONFIG_TEXT.as_bytes().to_vec());
    files
}

fn size(id: &str) -> VariantSelection {
    let mut selection = VariantSelection::default();
    selection.set(Axis::Size, Some(id.into()));
    selection
}

fn full(session: &Session) -> Built {
    build_variant(session.files(), ENTRY, None, session.variant()).unwrap()
}

#[test]
fn the_session_lists_the_variants_and_builds_in_the_one_chosen() {
    let mut s = Session::from_files(files(), ENTRY, None);
    let options: Vec<_> = s
        .variants()
        .options(Axis::Size)
        .into_iter()
        .map(|(id, label)| (id.to_string(), label.to_string()))
        .collect();
    assert_eq!(
        options,
        [
            ("a4".into(), "A4 handout".into()),
            ("square".into(), "Square".into())
        ]
    );
    assert!(s.variant().is_default());
    let default = DeckModel::of(s.built().unwrap())
        .deck
        .presentation
        .sld_sz
        .clone();

    s.set_variant(size("a4"));
    assert_eq!(s.variant(), &size("a4"));
    let built = s.built().unwrap();
    let deck_model = DeckModel::of(built);
    assert_ne!(
        deck_model.deck.presentation.sld_sz.clone(),
        default,
        "the A4 size is built"
    );
    assert_eq!(built, &full(&s));

    s.set_variant(VariantSelection::default());
    assert_eq!(
        DeckModel::of(s.built().unwrap())
            .deck
            .presentation
            .sld_sz
            .clone(),
        default
    );
}

#[test]
fn an_option_the_deck_does_not_have_is_its_axis_default() {
    let mut s = Session::from_files(files(), ENTRY, None);
    s.set_variant(size("letter"));
    assert!(s.variant().is_default());

    let mut plain = Session::from_files(deck_files(), ENTRY, None);
    assert!(plain.variants().options(Axis::Size).is_empty());
    plain.set_variant(size("a4"));
    assert!(plain.variant().is_default());
}

#[test]
fn a_config_that_drops_the_viewed_option_returns_its_axis_to_the_default() {
    let mut s = Session::from_files(files(), ENTRY, None);
    s.set_variant(size("square"));
    let start = CONFIG_TEXT.find("      { \"id\": \"square\"").unwrap();
    let end = CONFIG_TEXT[start..].find('\n').unwrap() + start + 1;
    let a4_comma = CONFIG_TEXT.find("\"29.7cm\" },").unwrap() + "\"29.7cm\" }".len();
    // Drop the trailing comma of the A4 option first, then the square option's line.
    s.edit(&[SourcePatch {
        file: CONFIG.into(),
        range: start..end,
        text: String::new(),
    }])
    .unwrap();
    s.edit(&[SourcePatch {
        file: CONFIG.into(),
        range: a4_comma..a4_comma + 1,
        text: String::new(),
    }])
    .unwrap();
    assert!(
        s.problem().is_none(),
        "{:?}",
        s.problem().map(ToString::to_string)
    );
    assert!(s.variant().is_default());
    assert_eq!(s.variants().options(Axis::Size).len(), 1);
    assert_eq!(s.built().unwrap(), &full(&s));
}

const STEPS: usize = 30;

#[test]
fn the_fast_path_equals_the_full_path_on_every_edit_in_a_variant() {
    let mut mismatches = Vec::new();
    for (seed, id) in [(3, "a4"), (11, "square")] {
        let mut s = Session::from_files(files(), ENTRY, None);
        s.set_variant(size(id));
        let mut rng = Rng::new(seed);
        for i in 0..STEPS {
            let step = next_step(&s.files().to_files().unwrap(), &mut rng, true);
            step.run(&mut s);
            let expected = build_variant(s.files(), ENTRY, None, &size(id));
            let same = match (&expected, s.built(), s.problem()) {
                (Ok(full), Some(fast), None) => full == fast,
                (Err(full), _, Some(fast)) => full.to_string() == fast.to_string(),
                _ => false,
            };
            if !same {
                mismatches.push(format!("seed {seed} step {i} {step:?}"));
            }
        }
        assert_eq!(s.variant(), &size(id), "the edits keep the variant viewed");
    }
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}
