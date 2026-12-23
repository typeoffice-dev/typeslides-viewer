//! The value chip query read through the session: the session brings its index to each tree it
//! installs, in the same step, so the index's answer is the answer of
//! `typecore_lang::value_source` on the session's tree after any sequence of edits (a word
//! inserted, a component's line moved, an import retargeted, undo and redo, a build that fails
//! and its fix), while one edit and one query read the same at 20 slides and at 200, and edits
//! made again and again keep what the index holds flat. A document variant other than the
//! default is refused.
//!
//! An element is looked up by its path through the same index, with no chip asked (what typing
//! does): after any such edit the node found is the one the tree holds, and an edit and a
//! lookup on its slide cost the index the same at 20 slides and at 2000, before a chip was
//! asked for and after one was.
//!
//! The importers of a module are answered from the sources the session holds, whatever became
//! of the engine that evaluated them.

use crate::common;

use std::collections::BTreeSet;
use std::ptr;

use common::deck_files;
use typecore_doc::Files;
use typecore_lang::{SourceIndexWork, value_source};
use typecore_registry::{Child, Node};
use typecore_session::SourcePatch;
use typecore_session::{Session, ValueSourceError};
use typeslides_doc::{Axis, CONFIG, ENTRY, VariantSelection};
use typeslides_lang::SLIDES_LANG;
use typeslides_session::SlidesSession;

const KPI: &str = r##"import { TextBox } from "@typeslides/components";

export function Kpi({ label, value = "0", x }: { label: string; value?: string; x: string }) {
  return (
    <TextBox key={label} name={label} fill="#F1F5F9" frame={{ x, y: "5cm", width: "6cm", height: "3cm" }}>
      {value}
    </TextBox>
  );
}
"##;

const BRAND: &str = "export const brand = \"#1F4E79\";\nexport const accent = \"#C00000\";\n";

/// The module of slide `i`: a title, a shape filled with the shared `brand`, one filled with a
/// local binding, two runs of `Kpi`, one of them in a `map`.
fn slide(i: usize) -> String {
    format!(
        r##"import {{ Shape, Slide, Title }} from "@typeslides/components";
import {{ Kpi }} from "../parts/kpi";
import {{ brand }} from "../parts/brand";

const ITEMS = [{{ label: "a{i}", value: "1" }}, {{ label: "b{i}", value: "2" }}];

export default function S{i}() {{
  const tone = "#334455";
  return (
    <Slide layout="title-content" key="s{i}">
      <Title>Slide {i}: first</Title>
      <Shape key="badge" fill={{brand}} geometry="rect" frame={{{{ x: "1cm", y: "12cm", width: "2cm", height: "1cm" }}}} />
      <Shape key="toned" fill={{tone}} geometry="rect" frame={{{{ x: "4cm", y: "12cm", width: "2cm", height: "1cm" }}}} />
      <Kpi label="single{i}" x="1cm" />
      {{ITEMS.map((it, n) => (
        <Kpi key={{it.label}} label={{it.label}} value={{it.value}} x={{`${{8 + n * 7}}cm`}} />
      ))}}
    </Slide>
  );
}}
"##
    )
}

/// The test deck's master with `count` slides of [`slide`].
fn deck(count: usize) -> Files {
    let mut files: Files = deck_files()
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    files.insert("parts/kpi.tsx".into(), KPI.as_bytes().to_vec());
    files.insert("parts/brand.ts".into(), BRAND.as_bytes().to_vec());
    let mut imports = String::new();
    let mut uses = String::new();
    for i in 0..count {
        imports.push_str(&format!("import S{i} from \"./slides/s{i}\";\n"));
        uses.push_str(&format!("    <S{i} />\n"));
        files.insert(format!("slides/s{i}.tsx"), slide(i).into_bytes());
    }
    let entry = format!(
        "import {{ Presentation }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    \
         <CorporateMaster />\n{uses}  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), entry.into_bytes());
    files
}

/// The patch replacing the first `from` in `file` with `to`.
fn replace(s: &Session, file: &str, from: &str, to: &str) -> SourcePatch {
    let text = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let start = text
        .find(from)
        .unwrap_or_else(|| panic!("{file} has no {from:?}"));
    SourcePatch {
        file: file.to_owned(),
        range: start..start + from.len(),
        text: to.to_owned(),
    }
}

fn nodes<'t>(node: &'t Node, out: &mut Vec<&'t Node>) {
    out.push(node);
    for c in &node.children {
        if let Child::Node(n) = c {
            nodes(n, out);
        }
    }
}

/// Every value path of `node`: each prop's name and each text child as `children.<i>`.
fn value_paths(node: &Node) -> Vec<Vec<String>> {
    let props = node.props.keys().map(|name| vec![name.clone()]);
    let texts = node
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, Child::Text(_)))
        .map(|(i, _)| vec!["children".to_string(), i.to_string()]);
    props.chain(texts).collect()
}

/// Asks the session for every value of every node its tree holds and checks each answer
/// against `value_source` on the same tree; answers how many values were asked.
fn agrees(s: &mut Session, what: &str) -> usize {
    let tree = s
        .evaluated()
        .unwrap_or_else(|| panic!("{what}: no tree stands"))
        .root
        .clone();
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    let mut asked = 0;
    for node in all {
        let element = node.path.to_string();
        for path in value_paths(node) {
            let free = value_source(&SLIDES_LANG, s.files(), &tree, &element, &path).ok();
            let held = s.value_source(&element, &path).ok();
            assert_eq!(held, free, "{what}: {element} {path:?}");
            asked += 1;
        }
    }
    asked
}

/// The element path of the node of slide `s<i>` that `pick` names.
fn element(s: &Session, i: usize, pick: impl Fn(&Node) -> bool) -> String {
    let tree = &s.evaluated().expect("a tree stands").root;
    let mut all = Vec::new();
    nodes(tree, &mut all);
    all.iter()
        .find(|n| n.path.to_string().contains(&format!("\"s{i}\"")) && pick(n))
        .map(|n| n.path.to_string())
        .expect("the slide holds the node")
}

/// An edit made through the session.
type Step = dyn Fn(&mut Session);

#[test]
fn the_index_answers_as_the_free_query_after_every_kind_of_edit() {
    let mut s = Session::from_files(deck(6), ENTRY, None);
    assert!(s.problem().is_none(), "{:?}", s.problem());
    // Filled before the edits, so each answer after them comes through an update.
    assert!(agrees(&mut s, "fresh") > 0);
    let steps: Vec<(&str, Box<Step>)> = vec![
        (
            "a word inserted in a slide's title",
            Box::new(|s: &mut Session| {
                let p = replace(
                    s,
                    "slides/s2.tsx",
                    "first</Title>",
                    "first and more</Title>",
                );
                s.edit(&[p]).unwrap();
            }),
        ),
        (
            "a line inserted above the component in its own module",
            Box::new(|s: &mut Session| {
                let p = replace(
                    s,
                    "parts/kpi.tsx",
                    "export function Kpi",
                    "// the tile\n\nexport function Kpi",
                );
                s.edit(&[p]).unwrap();
            }),
        ),
        (
            "a component line moved above another",
            Box::new(|s: &mut Session| {
                let text =
                    String::from_utf8(s.files().read("slides/s1.tsx").unwrap().to_vec()).unwrap();
                let line = "      <Kpi label=\"single1\" x=\"1cm\" />\n";
                let at = text.find(line).unwrap();
                let badge = text.find("      <Shape key=\"badge\"").unwrap();
                // The tile's line goes above the badge: removed where it stands, put back
                // above, as one step.
                s.edit(&[
                    SourcePatch {
                        file: "slides/s1.tsx".into(),
                        range: at..at + line.len(),
                        text: String::new(),
                    },
                    SourcePatch {
                        file: "slides/s1.tsx".into(),
                        range: badge..badge,
                        text: line.into(),
                    },
                ])
                .unwrap();
            }),
        ),
        (
            "an import retargeted in a caller",
            Box::new(|s: &mut Session| {
                let p = replace(
                    s,
                    "slides/s3.tsx",
                    "import { brand } from \"../parts/brand\";",
                    "import { accent as brand } from \"../parts/brand\";",
                );
                s.edit(&[p]).unwrap();
            }),
        ),
        (
            "undo",
            Box::new(|s: &mut Session| {
                s.undo().unwrap();
            }),
        ),
        (
            "redo",
            Box::new(|s: &mut Session| {
                s.redo().unwrap();
            }),
        ),
        (
            "a build that fails before it evaluates, then its fix in another file",
            Box::new(|s: &mut Session| {
                // One step retargets an import and breaks the tile's module; the fix repairs
                // the module only, so the import's change reaches the index through the files
                // gathered while no tree stood.
                let retarget = replace(
                    s,
                    "slides/s4.tsx",
                    "import { brand } from \"../parts/brand\";",
                    "import { accent as brand } from \"../parts/brand\";",
                );
                let broken = replace(
                    s,
                    "parts/kpi.tsx",
                    "export function Kpi",
                    "export function = Kpi",
                );
                s.edit(&[retarget, broken]).unwrap();
                assert!(s.problem().is_some(), "the module does not transform");
                assert!(matches!(
                    s.value_source("x", &["fill".into()]),
                    Err(ValueSourceError::Unevaluated)
                ));
                let fixed = replace(
                    s,
                    "parts/kpi.tsx",
                    "export function = Kpi",
                    "export function Kpi",
                );
                s.edit(&[fixed]).unwrap();
                assert!(s.problem().is_none(), "{:?}", s.problem());
            }),
        ),
    ];
    for (what, step) in steps {
        step(&mut s);
        agrees(&mut s, what);
    }
}

/// What one slide edit, the index's update in its build and one query cost the index, with
/// the chips the query answered for the shared binding and the tile.
fn one_edit(count: usize) -> (SourceIndexWork, String) {
    let mut s = Session::from_files(deck(count), ENTRY, None);
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let middle = count / 2;
    let badge = element(&s, middle, |n| n.key.as_deref() == Some("badge"));
    let tile = element(&s, middle, |n| {
        n.props
            .get("name")
            .is_some_and(|p| format!("{p:?}").contains(&format!("single{middle}")))
    });
    let text = ["children".to_string(), "0".to_string()];
    // Warm: the parts filled by a query before the edit.
    s.value_source(&badge, &["fill".into()]).unwrap();
    s.value_source(&tile, &text).unwrap();
    let before = s.source_index_work();
    let p = replace(
        &s,
        &format!("slides/s{middle}.tsx"),
        "first</Title>",
        "second</Title>",
    );
    s.edit(&[p]).unwrap();
    let fill = s.value_source(&badge, &["fill".into()]).unwrap();
    let words = s.value_source(&tile, &text).unwrap();
    let after = s.source_index_work();
    let work = work_between(before, after);
    let tree = &s.evaluated().unwrap().root;
    assert_eq!(
        Some(&fill),
        value_source(&SLIDES_LANG, s.files(), tree, &badge, &["fill".into()])
            .ok()
            .as_ref()
    );
    (work, format!("{:?} {:?}", fill.chip, words.chip))
}

#[test]
fn one_edit_and_one_query_read_the_same_at_20_slides_and_at_200() {
    let (small, small_chips) = one_edit(20);
    let (large, large_chips) = one_edit(200);
    eprintln!("one edit and one query: 20 slides {small:?}, 200 slides {large:?}");
    assert_eq!(small, large, "{small_chips}\n{large_chips}");
    // The answers count the deck: the binding is read on every slide.
    assert_ne!(small_chips, large_chips);
}

#[test]
fn edits_made_k_times_keep_what_the_index_holds_flat() {
    let mut s = Session::from_files(deck(8), ENTRY, None);
    let badge = element(&s, 4, |n| n.key.as_deref() == Some("badge"));
    let mut held = Vec::new();
    for k in 0..12 {
        let p = replace(&s, "slides/s4.tsx", "</Title>", &format!(" {k}</Title>"));
        s.edit(&[p]).unwrap();
        s.value_source(&badge, &["fill".into()]).unwrap();
        held.push(format!("{:?}", s.source_index_held()));
    }
    assert!(held.windows(2).skip(1).all(|w| w[0] == w[1]), "{held:#?}");
}

#[test]
fn a_document_variant_other_than_the_default_is_refused() {
    let mut files = deck(3);
    files.insert(
        CONFIG.into(),
        br#"{ "variants": { "size": [ { "id": "a4", "label": "A4", "width": "21cm", "height": "29.7cm" } ] } }"#
            .to_vec(),
    );
    let mut s = Session::from_files(files, ENTRY, None);
    let badge = element(&s, 1, |n| n.key.as_deref() == Some("badge"));
    assert!(s.value_source(&badge, &["fill".into()]).is_ok());
    let mut a4 = VariantSelection::default();
    a4.set(Axis::Size, Some("a4".into()));
    s.set_variant(a4);
    assert!(matches!(
        s.value_source(&badge, &["fill".into()]),
        Err(ValueSourceError::Variant)
    ));
    s.set_variant(VariantSelection::default());
    agrees(&mut s, "back in the default variant");
}

/// Looks up every element of the tree the session holds, the last first, and checks that each
/// is the node the tree holds there, and that a path of `before` it no longer has names no
/// node; answers its paths. No chip is asked, so the index counts nothing over the slides.
fn finds(s: &mut Session, before: &[String], what: &str) -> Vec<String> {
    let tree = s
        .evaluated()
        .unwrap_or_else(|| panic!("{what}: no tree stands"))
        .root
        .clone();
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    let paths: Vec<String> = all.iter().map(|n| n.path.to_string()).collect();
    for (node, path) in all.iter().zip(&paths).rev() {
        let found = s
            .evaluated_node(path)
            .unwrap_or_else(|| panic!("{what}: {path} names no node"));
        // The root is answered as a copy, every other node as the one the tree holds.
        let same = match path == &paths[0] {
            true => *found == **node,
            false => ptr::eq(found.as_ptr(), *node),
        };
        assert!(same, "{what}: {path} is not the node the tree holds");
    }
    for gone in before.iter().filter(|p| !paths.contains(p)) {
        assert!(s.evaluated_node(gone).is_none(), "{what}: {gone} is gone");
    }
    paths
}

#[test]
fn a_node_is_found_where_the_tree_holds_it_after_every_kind_of_edit() {
    let mut s = Session::from_files(deck(6), ENTRY, None);
    assert!(s.problem().is_none(), "{:?}", s.problem());
    // Filled before the edits, so each lookup after them reaches pieces an update left.
    let mut paths = finds(&mut s, &[], "fresh");
    let write = |file: &'static str, from: &'static str, to: &'static str| -> Box<Step> {
        Box::new(move |s: &mut Session| {
            let p = replace(s, file, from, to);
            s.edit(&[p]).unwrap();
        })
    };
    let steps: Vec<(&str, Box<Step>)> = vec![
        (
            "a word typed on one slide",
            write("slides/s2.tsx", "first</Title>", "first and more</Title>"),
        ),
        (
            "words typed on two slides before a lookup",
            Box::new(|s: &mut Session| {
                for file in ["slides/s1.tsx", "slides/s3.tsx"] {
                    let p = replace(s, file, "first</Title>", "next</Title>");
                    s.edit(&[p]).unwrap();
                }
            }),
        ),
        (
            "an element added before the others of a slide",
            write(
                "slides/s4.tsx",
                "      <Title>",
                "      <Shape geometry=\"rect\" frame={{ x: \"1cm\", y: \"15cm\", width: \"2cm\", height: \"1cm\" }} />\n      <Title>",
            ),
        ),
        (
            "an element taken off a slide",
            write(
                "slides/s1.tsx",
                "      <Shape key=\"toned\" fill={tone} geometry=\"rect\" frame={{ x: \"4cm\", y: \"12cm\", width: \"2cm\", height: \"1cm\" }} />\n",
                "",
            ),
        ),
        (
            "two slides in each other's places",
            write(
                ENTRY,
                "    <S1 />\n    <S2 />\n",
                "    <S2 />\n    <S1 />\n",
            ),
        ),
        (
            "undo",
            Box::new(|s: &mut Session| {
                s.undo().unwrap();
            }),
        ),
        (
            "redo",
            Box::new(|s: &mut Session| {
                s.redo().unwrap();
            }),
        ),
        (
            "a slide with another key",
            write("slides/s3.tsx", "key=\"s3\"", "key=\"third\""),
        ),
        ("a slide taken out", write(ENTRY, "    <S5 />\n", "")),
        (
            "a build that fails before it evaluates, then its fix",
            Box::new(|s: &mut Session| {
                let broken = replace(s, "slides/s0.tsx", "export default", "export default =");
                s.edit(&[broken]).unwrap();
                assert!(s.problem().is_some(), "the module does not transform");
                assert!(s.evaluated_node("x").is_none(), "no tree stands");
                let fixed = replace(s, "slides/s0.tsx", "export default =", "export default");
                s.edit(&[fixed]).unwrap();
                assert!(s.problem().is_none(), "{:?}", s.problem());
            }),
        ),
    ];
    for (what, step) in steps {
        step(&mut s);
        paths = finds(&mut s, &paths, what);
    }
}

/// The index's work for the second lookup on a slide whose key an edit changed, the middle
/// slide of a deck of `count`: the first lookup meets the slide's new path.
fn second_lookup_at_a_new_path(count: usize) -> SourceIndexWork {
    let mut s = Session::from_files(deck(count), ENTRY, None);
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let middle = count / 2;
    let badge = element(&s, middle, |n| n.key.as_deref() == Some("badge"));
    // Warm: the pieces filled by a lookup before the edit.
    s.evaluated_node(&badge).expect("the badge");
    let p = replace(
        &s,
        &format!("slides/s{middle}.tsx"),
        &format!("key=\"s{middle}\""),
        "key=\"renamed\"",
    );
    s.edit(&[p]).unwrap();
    let badge = badge.replace(&format!("\"s{middle}\""), "\"renamed\"");
    s.evaluated_node(&badge).expect("the badge at its new path");
    let before = s.source_index_work();
    s.evaluated_node(&badge).expect("the badge once more");
    work_between(before, s.source_index_work())
}

#[test]
fn a_slide_whose_path_changed_is_looked_up_at_the_cost_of_its_piece() {
    let small = second_lookup_at_a_new_path(20);
    let large = second_lookup_at_a_new_path(200);
    eprintln!("a lookup at a new path: 20 slides {small:?}, 200 slides {large:?}");
    assert_eq!(small, large);
}

/// The index's work between `before` and `after`.
fn work_between(before: SourceIndexWork, after: SourceIndexWork) -> SourceIndexWork {
    SourceIndexWork {
        modules_read: after.modules_read - before.modules_read,
        calls_resolved: after.calls_resolved - before.calls_resolved,
        pieces_made: after.pieces_made - before.pieces_made,
        nodes_walked: after.nodes_walked - before.nodes_walked,
    }
}

/// The node the index finds for an element after an edit, and the index's work for it, on the
/// last slide of a deck of `count`.
fn node_after_an_edit(count: usize) -> (SourceIndexWork, bool) {
    let mut s = Session::from_files(deck(count), ENTRY, None);
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let last = count - 1;
    let badge = element(&s, last, |n| n.key.as_deref() == Some("badge"));
    // Warm: the parts filled by a lookup before the edit.
    s.evaluated_node(&badge).expect("the badge");
    let p = replace(
        &s,
        &format!("slides/s{last}.tsx"),
        "first</Title>",
        "second</Title>",
    );
    s.edit(&[p]).unwrap();
    let before = s.source_index_work();
    let node = s.evaluated_node(&badge).expect("the badge after the edit");
    let after = s.source_index_work();
    let work = work_between(before, after);
    let tree = &s.evaluated().unwrap().root;
    let mut all = Vec::new();
    nodes(tree, &mut all);
    let same = all
        .iter()
        .find(|n| n.path.to_string() == badge)
        .is_some_and(|n| **n == *node);
    (work, same)
}

#[test]
fn a_node_is_found_through_the_index_at_the_cost_of_its_piece() {
    let (small, small_same) = node_after_an_edit(20);
    let (large, large_same) = node_after_an_edit(200);
    let (larger, larger_same) = node_after_an_edit(400);
    assert!(
        small_same && large_same && larger_same,
        "the node the tree holds"
    );
    assert_eq!(small, large, "the index's work at 20 slides and at 200");
    assert_eq!(small, larger, "the index's work at 20 slides and at 400");
    // The lookup is the index's: it walks the element's piece, and makes the pieces of the
    // slide edited alone.
    assert!(small.nodes_walked > 0, "{small:?}");
}

/// What a lookup of an element of the slide edited costs the index, the edit's update in its
/// build included, on the middle slide of a deck of `count`: before a chip was asked for, and
/// once one was.
fn edit_and_lookup(count: usize) -> [SourceIndexWork; 2] {
    let mut s = Session::from_files(deck(count), ENTRY, None);
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let middle = count / 2;
    let badge = element(&s, middle, |n| n.key.as_deref() == Some("badge"));
    // Warm: the pieces filled by a lookup before the edit.
    s.evaluated_node(&badge).expect("the badge");
    let unasked = edit_and_lookup_work(&mut s, middle, &badge, "first", "second");
    // The chip fills the runs and the copies, which count over every slide.
    let text = ["children".to_string(), "0".to_string()];
    let tile = element(&s, middle, |n| {
        n.props
            .get("name")
            .is_some_and(|p| format!("{p:?}").contains(&format!("single{middle}")))
    });
    s.value_source(&badge, &["fill".into()]).unwrap();
    s.value_source(&tile, &text).unwrap();
    let asked = edit_and_lookup_work(&mut s, middle, &badge, "second", "third");
    [unasked, asked]
}

/// The index's work for `from` made `to` in the title of slide `i` and a lookup of the slide's
/// element at `badge` after it.
fn edit_and_lookup_work(
    s: &mut Session,
    i: usize,
    badge: &str,
    from: &str,
    to: &str,
) -> SourceIndexWork {
    let before = s.source_index_work();
    let p = replace(
        s,
        &format!("slides/s{i}.tsx"),
        &format!("{from}</Title>"),
        &format!("{to}</Title>"),
    );
    s.edit(&[p]).unwrap();
    let node = s.evaluated_node(badge).expect("the badge after the edit");
    let after = s.source_index_work();
    let tree = &s.evaluated().unwrap().root;
    let mut all = Vec::new();
    nodes(tree, &mut all);
    assert!(
        all.iter()
            .any(|n| n.path.to_string() == badge && **n == *node),
        "the node the tree holds"
    );
    work_between(before, after)
}

/// A typed letter's build brings the index to its tree, and the canvas then looks up the
/// element typed in: the index's work for both is the same at 20 slides and at 2000, whether
/// or not a chip was asked for before.
#[test]
fn an_edit_and_a_lookup_on_its_slide_cost_the_index_the_same_at_20_slides_and_at_2000() {
    let small = edit_and_lookup(20);
    let large = edit_and_lookup(2000);
    eprintln!("an edit and a lookup: 20 slides {small:?}, 2000 slides {large:?}");
    assert_eq!(small, large);
}

const BRAND_IMPORT: &str = "import { brand } from \"../parts/brand\";\n";

/// The importers of the shared binding's module are the slides `slides`.
fn read_by(s: &mut Session, slides: &[usize], what: &str) {
    let want: BTreeSet<String> = slides.iter().map(|i| format!("slides/s{i}.tsx")).collect();
    assert_eq!(s.importers("parts/brand.ts"), want, "{what}");
}

/// The importers follow the sources through an edit whose build fails before it evaluates.
#[test]
fn the_importers_are_answered_while_no_tree_stands() {
    let mut s = Session::from_files(deck(3), ENTRY, None);
    read_by(&mut s, &[0, 1, 2], "opened");
    // One step takes an import out and breaks another module.
    let unread = replace(
        &s,
        "slides/s1.tsx",
        BRAND_IMPORT,
        "const brand = \"#000000\";\n",
    );
    let broken = replace(
        &s,
        "parts/kpi.tsx",
        "export function Kpi",
        "export function = Kpi",
    );
    s.edit(&[unread, broken]).unwrap();
    assert!(s.problem().is_some(), "the module does not transform");
    read_by(&mut s, &[0, 2], "no tree stands");
    let fixed = replace(
        &s,
        "parts/kpi.tsx",
        "export function = Kpi",
        "export function Kpi",
    );
    s.edit(&[fixed]).unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
    read_by(&mut s, &[0, 2], "the build evaluates again");
    s.undo().unwrap();
    s.undo().unwrap();
    read_by(&mut s, &[0, 1, 2], "undone");
}

/// A deck with a module that keeps state is evaluated anew at each build and no engine is kept
/// over it: its importers are answered as in any other deck.
#[test]
fn the_importers_are_answered_in_a_deck_no_engine_is_kept_for() {
    let mut files = deck(3);
    files.insert(
        "parts/count.ts".into(),
        b"let n = 0;\nexport function next(): number { n += 1; return n; }\n".to_vec(),
    );
    let mut s = Session::from_files(files, ENTRY, None);
    assert!(s.problem().is_none(), "{:?}", s.problem());
    read_by(&mut s, &[0, 1, 2], "opened");
    let evaluated = s.work().full_evaluations;
    let unread = replace(
        &s,
        "slides/s1.tsx",
        BRAND_IMPORT,
        "const brand = \"#000000\";\n",
    );
    s.edit(&[unread]).unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
    assert_eq!(s.work().full_evaluations, evaluated + 1, "evaluated anew");
    read_by(&mut s, &[0, 2], "an import taken out");
}
