//! One edit's work in the session does not grow with the deck: the session reads the changes
//! of a build from the slides the build made fresh, so the same edit on a deck of 20 slides and
//! on a deck of 200 reads one slide, shares the slide key index and the font files, and reports
//! one changed slide. What it reads equals what comparing every slide finds, at every step.

mod common;

use std::sync::Arc;

use common::{Rng, Step, next_step};
use slideglance_doc::{DeckModel, ENTRY, changes_between, drawn_changes_between};
use slideglance_registry::kinds::SLIDE;
use slideglance_session::SlidesSession;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_session::Session;
use typecore_session::SourcePatch;

/// The patch retitling the slide `slides/s<i>.tsx` of a generated deck.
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

#[test]
fn one_edit_reads_one_slide_in_a_deck_of_20_and_of_200() {
    for n in [20, 200] {
        let mut s = Session::from_files(common::deck_of(n), ENTRY, None);
        assert_eq!(DeckModel::of(s.built().unwrap()).deck.slides.len(), n);
        s.edit(&[retitle(&s, n / 2, "warm")]).unwrap();
        s.take_changes();
        s.take_drawn_changes();
        let (work, keys, fonts) = (
            s.change_work(),
            Arc::clone(s.slide_keys()),
            Arc::clone(s.font_files()),
        );
        s.edit(&[retitle(&s, n / 2, "Edited")]).unwrap();
        let after = s.change_work();
        assert_eq!(after.slides_read - work.slides_read, 1, "{n} slides");
        assert!(
            after.slides_compared - work.slides_compared <= 1,
            "{n} slides"
        );
        assert_eq!(after.whole_walks, work.whole_walks, "{n} slides");
        let edited = [format!("s{}", n / 2)];
        let drawn = s.take_drawn_changes();
        assert!(!drawn.all);
        assert_eq!(
            drawn.keys(SLIDE).collect::<Vec<_>>(),
            edited.iter().collect::<Vec<_>>()
        );
        assert_eq!(
            s.take_changes().keys(SLIDE).collect::<Vec<_>>(),
            edited.iter().collect::<Vec<_>>()
        );
        assert!(
            Arc::ptr_eq(&keys, s.slide_keys()),
            "{n} slides: the index is kept"
        );
        assert!(
            Arc::ptr_eq(&fonts, s.font_files()),
            "{n} slides: the font files are kept"
        );
    }
}

/// Runs `step`, and checks that the changes the session reports for its build are those a
/// comparison of every slide finds.
fn agrees(s: &mut Session, step: impl FnOnce(&mut Session), what: &str) {
    s.take_changes();
    s.take_drawn_changes();
    let old: Option<Built> = s.built().cloned();
    step(s);
    let (Some(old), Some(new)) = (old, s.built().cloned()) else {
        return;
    };
    let applied = changes_between(&old, &new);
    let drawn = drawn_changes_between(&old, &new, &applied);
    let (got_applied, got_drawn) = (s.take_changes(), s.take_drawn_changes());
    assert_eq!(got_applied, applied, "{what}: applied");
    assert_eq!(got_drawn, drawn, "{what}: drawn");
}

#[test]
fn the_fresh_slides_read_what_every_slide_compared_finds_at_every_step() {
    let mut s = common::session();
    let mut rng = Rng::new(17);
    for i in 0..120 {
        let files: Files = s
            .files()
            .paths()
            .iter()
            .map(|p| (p.to_string(), s.files().read(p).unwrap().to_vec()))
            .collect();
        let step: Step = next_step(&files, &mut rng, true);
        agrees(&mut s, |s| step.run(s), &format!("step {i}: {step:?}"));
    }
    assert!(
        s.change_work().whole_walks <= 1,
        "the first build alone may walk"
    );
}

/// The source of the generated deck's entry with its slides `order` in place of 0, 1, 2, ...
fn entry_of(order: &[usize]) -> String {
    let mut imports = String::new();
    let mut uses = String::new();
    for &i in order {
        imports.push_str(&format!("import S{i} from \"./slides/s{i}\";\n"));
        uses.push_str(&format!("    <S{i} />\n"));
    }
    format!(
        "import {{ Presentation }} from \"@slideglance/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    \
         <CorporateMaster />\n{uses}  </Presentation>\n);\n"
    )
}

#[test]
fn reorders_additions_removals_a_failed_build_and_a_font_file_read_what_every_slide_compared_finds()
{
    let mut s = Session::from_files(common::deck_of(6), ENTRY, None);
    let set = |order: Vec<usize>| {
        move |s: &mut Session| {
            s.set_file(ENTRY, Some(entry_of(&order).into_bytes()))
                .unwrap()
        }
    };
    agrees(&mut s, set(vec![0, 1, 3, 2, 4, 5]), "two slides swapped");
    let keys = Arc::clone(s.slide_keys());
    agrees(&mut s, set(vec![0, 1, 3, 2, 4]), "the last slide removed");
    assert!(!Arc::ptr_eq(&keys, s.slide_keys()), "the count changed");
    agrees(&mut s, set(vec![5, 0, 1, 3, 2, 4]), "a slide put first");
    agrees(&mut s, set(vec![0, 1, 2, 3, 4, 5]), "the order back");
    agrees(
        &mut s,
        |s| {
            let source = String::from_utf8(s.files().read("slides/s4.tsx").unwrap().to_vec())
                .unwrap()
                .replace("key=\"s4\"", "key=\"s3\"");
            s.set_file("slides/s4.tsx", Some(source.into_bytes()))
                .unwrap();
        },
        "two slides on one key",
    );
    // Two slides on one key do not build: the last build and its index stay.
    assert!(s.problem().is_some());
    assert!(!s.slide_keys().has_shared_keys());
    agrees(
        &mut s,
        |s| {
            let source = String::from_utf8(s.files().read("slides/s4.tsx").unwrap().to_vec())
                .unwrap()
                .replace("key=\"s3\"", "key=\"s4\"");
            s.set_file("slides/s4.tsx", Some(source.into_bytes()))
                .unwrap();
        },
        "the keys told apart again",
    );
    let builds = s.work().builds;
    agrees(
        &mut s,
        |s| s.set_file("fonts/extra.ttf", Some(vec![1, 2, 3])).unwrap(),
        "a font file arrives",
    );
    assert!(
        s.work().builds > builds,
        "a font file arriving builds the deck again"
    );
    agrees(
        &mut s,
        |s| {
            let source =
                String::from_utf8(s.files().read("masters/corporate.tsx").unwrap().to_vec())
                    .unwrap()
                    .replace("height: \"3.18cm\"", "height: \"3.5cm\"");
            s.set_file("masters/corporate.tsx", Some(source.into_bytes()))
                .unwrap();
        },
        "the master edited",
    );
    agrees(
        &mut s,
        |s| s.edit(&[retitle(s, 2, "After")]).unwrap(),
        "one edit after",
    );
}

/// Reordering the deck K times leaves the session holding the index of the last order alone:
/// each earlier index is let go once no snapshot holds it.
#[test]
fn k_reorders_hold_one_slide_key_index() {
    let mut s = Session::from_files(common::deck_of(6), ENTRY, None);
    let mut earlier = Vec::new();
    for k in 0..12 {
        let order: Vec<usize> = (0..6).map(|i| (i + k) % 6).collect();
        s.set_file(ENTRY, Some(entry_of(&order).into_bytes()))
            .unwrap();
        earlier.push(Arc::downgrade(s.slide_keys()));
    }
    let held = earlier.iter().filter(|w| w.upgrade().is_some()).count();
    assert_eq!(held, 1, "only the last index is held");
    assert_eq!(s.slide_keys().len(), 6);
}
