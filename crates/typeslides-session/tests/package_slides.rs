//! A PPTX whose section list leaves slides out, names them twice or gives them another order,
//! viewed: every slide is shown, and hiding one, showing it again or drawing on it changes that
//! slide's own part of the package and no other slide's, wherever the slide stands.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::deck_files;
use typecore_model::ink::{InkBrush, InkPoint, InkTrace};
use typecore_package::ReadLimits;
use typecore_package::deferred::{PackageBytes, PackageOrigin};
use typecore_session::{Session, SessionError};
use typeslides_doc::{DeckModel, ENTRY, InkEdit, export_pptx};
use typeslides_session::SlidesSession;

const PRESENTATION: &str = "ppt/presentation.xml";
/// The slides of the deck, each titled with its number.
const SLIDES: usize = 6;

type Parts = BTreeMap<String, Vec<u8>>;

/// A deck of [`SLIDES`] slides.
fn package() -> Vec<u8> {
    let mut files = deck_files();
    let mut imports = String::new();
    let mut slides = String::new();
    for n in 1..=SLIDES {
        imports.push_str(&format!("import S{n} from \"./slides/s{n}\";\n"));
        slides.push_str(&format!("    <S{n} />\n"));
        files.insert(
            format!("slides/s{n}.tsx"),
            format!(
                "import {{ Slide, Title }} from \"@typeslides/components\";\n\nexport default function S{n}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{n}\">\n      <Title>Number {n}.</Title>\n    </Slide>\n  );\n}}\n"
            )
            .into_bytes(),
        );
    }
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
    let deck = deck
        .replace("import One from \"./slides/one\";\n", &imports)
        .replace("import Two from \"./slides/two\";\n", "")
        .replace("    <One />\n    <Two />\n", &slides);
    files.insert(ENTRY.to_string(), deck.into_bytes());
    export_pptx(&files, ENTRY, None).unwrap()
}

fn parts(package: &[u8]) -> Parts {
    let mut zip = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    (0..zip.len())
        .map(|at| {
            let mut entry = zip.by_index(at).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (entry.name().unwrap().into_owned(), bytes)
        })
        .collect()
}

/// `package` with its presentation part as `edit` makes it.
fn edited(package: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, mut bytes) in parts(package) {
        if name == PRESENTATION {
            bytes = edit(std::str::from_utf8(&bytes).unwrap()).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// The entries of the slide list, in its order.
fn listed(presentation: &str) -> Vec<String> {
    let (_, rest) = presentation.split_once("<p:sldIdLst>").unwrap();
    let (list, _) = rest.split_once("</p:sldIdLst>").unwrap();
    list.split_inclusive("/>").map(str::to_string).collect()
}

fn id_of(entry: &str) -> &str {
    let (_, rest) = entry.split_once(" id=\"").unwrap();
    rest.split_once('"').unwrap().0
}

/// `package` with its slide list in `order` and `sections`, each of the slides it names, all by
/// their numbers.
fn sectioned(package: &[u8], order: &[usize], sections: &[&[usize]]) -> Vec<u8> {
    edited(package, |presentation| {
        let entries = listed(presentation);
        let list: String = order.iter().map(|n| entries[n - 1].as_str()).collect();
        let cut: String = sections
            .iter()
            .enumerate()
            .map(|(at, numbers)| {
                let named: String = numbers
                    .iter()
                    .map(|n| format!("<p14:sldId id=\"{}\"/>", id_of(&entries[n - 1])))
                    .collect();
                format!("<p14:section name=\"Part {at}\" id=\"{{00000000-0000-4000-8000-{at:012}}}\"><p14:sldIdLst>{named}</p14:sldIdLst></p14:section>")
            })
            .collect();
        let extension = format!(
            "<p:extLst><p:ext uri=\"{{521415D9-36F7-43E2-AB2F-B90AF26B5E84}}\"><p14:sectionLst xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\">{cut}</p14:sectionLst></p:ext></p:extLst></p:presentation>"
        );
        assert!(!presentation.contains("<p:extLst>"));
        presentation
            .replace(&entries.concat(), &list)
            .replace("</p:presentation>", &extension)
    })
}

/// A deck by its slide list and its sections, all by the slides' numbers.
struct Case {
    name: &'static str,
    order: [usize; SLIDES],
    sections: &'static [&'static [usize]],
}

fn case(name: &'static str, order: [usize; SLIDES], sections: &'static [&'static [usize]]) -> Case {
    Case {
        name,
        order,
        sections,
    }
}

/// Slides in no section at the start, in the middle and at the end, sections in another order
/// than their slides, sections that take slides from each other, and a slide in two sections.
fn decks() -> Vec<(&'static str, Vec<u8>)> {
    let package = package();
    let in_order = [1, 2, 3, 4, 5, 6];
    [
        case("first in none", in_order, &[&[2, 3], &[4, 5, 6]]),
        case("middle in none", in_order, &[&[1, 2], &[4, 5, 6]]),
        case("last in none", in_order, &[&[1, 2, 3], &[4, 5]]),
        case("sections turned", in_order, &[&[4, 5, 6], &[1, 2, 3]]),
        case("slides turned", in_order, &[&[3, 1, 2], &[6, 5, 4]]),
        case("sections mixed", in_order, &[&[1, 3, 5], &[2, 4, 6]]),
        case("list turned", [5, 1, 2, 6, 3, 4], &[&[1, 2, 3], &[5, 6]]),
        case("one in two", in_order, &[&[1, 2, 3], &[3, 5, 6]]),
    ]
    .into_iter()
    .map(|c| (c.name, sectioned(&package, &c.order, c.sections)))
    .collect()
}

/// The number in the title of each slide shown, in the order shown.
fn shown(s: &Session) -> Vec<usize> {
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let number = |slide: &typeslides_model::deck::Slide| {
        let told = format!("{:?}", slide.slide.c_sld);
        let (_, rest) = told.split_once("Number ").unwrap();
        rest.split_once('.').unwrap().0.parse().unwrap()
    };
    deck.slides.iter().map(|slide| number(slide)).collect()
}

/// The slide part of the slide titled with the number `n`.
fn part_of(parts: &Parts, n: usize) -> String {
    let title = format!("Number {n}.");
    let of_slide = |(name, bytes): &(&String, &Vec<u8>)| {
        name.starts_with("ppt/slides/slide") && String::from_utf8_lossy(bytes).contains(&title)
    };
    let mut found = parts.iter().filter(of_slide);
    let part = found.next().unwrap().0.clone();
    assert!(found.next().is_none());
    part
}

/// The slide parts that differ between `a` and `b`.
fn changed(a: &Parts, b: &Parts) -> Vec<String> {
    let slides = |name: &&String| name.starts_with("ppt/slides/slide");
    assert_eq!(
        a.keys().filter(slides).collect::<Vec<_>>(),
        b.keys().filter(slides).collect::<Vec<_>>()
    );
    a.keys()
        .filter(slides)
        .filter(|name| a[*name] != b[*name])
        .cloned()
        .collect()
}

fn stroke() -> InkEdit {
    let at = |x: f64, y: f64| InkPoint {
        x,
        y,
        pressure: None,
    };
    InkEdit::Add {
        traces: vec![InkTrace {
            brush: InkBrush::default(),
            points: vec![at(2_540_160.0, 2_540_160.0), at(3_810_240.0, 3_810_240.0)],
            at: None,
        }],
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("talk.pptx")
}

fn viewed(origin: PackageOrigin) -> Session {
    Session::view_pptx(origin, &ReadLimits::default(), None).unwrap()
}

/// Where the changes of a session are written, and how the package they are in is read.
#[derive(Debug, Clone, Copy)]
enum Kept {
    /// Into the file viewed, before the change is answered.
    File,
    /// Into the file viewed, the ink on a thread of its own.
    Later,
    /// Into the package the session holds, given back by its export.
    Memory,
}

/// The parts of the package that holds the changes made in `s`.
fn written(s: &mut Session, file: &Path, kept: Kept) -> Parts {
    match kept {
        Kept::Memory => {
            let mut random = |out: &mut [u8]| out.fill(7);
            parts(&s.export_package(&mut random).unwrap().bytes)
        }
        Kept::File | Kept::Later => {
            s.finish_ink_writes();
            assert!(s.take_ink_lost().is_none());
            parts(&std::fs::read(file).unwrap())
        }
    }
}

#[test]
fn every_slide_is_shown_once() {
    for (name, package) in decks() {
        let s = viewed(PackageOrigin::Memory(PackageBytes::from(package)));
        let mut numbers = shown(&s);
        numbers.sort_unstable();
        assert_eq!(numbers, (1..=SLIDES).collect::<Vec<_>>(), "{name}");
    }
}

#[test]
fn a_change_of_a_slide_reaches_the_part_of_that_slide_and_no_other() {
    let file = scratch("section-lists-changes");
    for (name, package) in decks() {
        let before = parts(&package);
        for kept in [Kept::File, Kept::Later, Kept::Memory] {
            std::fs::write(&file, &package).unwrap();
            let mut s = viewed(match kept {
                Kept::Memory => PackageOrigin::Memory(PackageBytes::from(package.clone())),
                Kept::File | Kept::Later => PackageOrigin::File(file.clone()),
            });
            if matches!(kept, Kept::Later) {
                s.write_ink_in_background(Arc::new(|| {}));
            }
            for (at, n) in shown(&s).into_iter().enumerate() {
                let told = format!("{name}, {kept:?}, slide {n} shown at {at}");
                let part = part_of(&before, n);
                let was = written(&mut s, &file, kept);

                s.set_slides_hidden(&BTreeSet::from([at]), true).unwrap();
                let hidden = written(&mut s, &file, kept);
                assert_eq!(changed(&was, &hidden), [part.as_str()], "{told}: hidden");
                let xml = String::from_utf8_lossy(&hidden[&part]);
                assert!(xml.contains(" show=\"0\""), "{told}");

                s.set_slides_hidden(&BTreeSet::from([at]), false).unwrap();
                let again = written(&mut s, &file, kept);
                assert!(
                    again == was,
                    "{told}: shown again, the package is as it was"
                );

                s.set_slide_ink(at, &[stroke()]).unwrap();
                let drawn = written(&mut s, &file, kept);
                assert_eq!(changed(&was, &drawn), [part.as_str()], "{told}: drawn on");
                let xml = String::from_utf8_lossy(&drawn[&part]);
                assert!(xml.contains("contentPart"), "{told}");
            }
        }
    }
}

/// The file is saved with its slides in another order after the session read it: a change made
/// before the session takes that save still reaches its slide.
#[test]
fn a_change_follows_its_slide_in_a_file_saved_in_another_order_meanwhile() {
    let file = scratch("section-lists-saved-meanwhile");
    let package = package();
    let turned = sectioned(&package, &[6, 5, 4, 3, 2, 1], &[]);
    let before = parts(&turned);
    for n in 1..=SLIDES {
        std::fs::write(&file, &package).unwrap();
        let mut s = viewed(PackageOrigin::File(file.clone()));
        let at = shown(&s).iter().position(|&number| number == n).unwrap();
        std::fs::write(&file, &turned).unwrap();
        s.set_slides_hidden(&BTreeSet::from([at]), true).unwrap();
        let hidden = parts(&std::fs::read(&file).unwrap());
        assert_eq!(
            changed(&before, &hidden),
            [part_of(&before, n)],
            "slide {n}"
        );
    }
}

/// A slide the package does not name for itself takes no change, and nothing is written.
#[test]
fn a_change_of_a_slide_that_shares_its_identifier_is_refused() {
    let file = scratch("section-lists-shared-identifier");
    let package = edited(&package(), |presentation| {
        let entries = listed(presentation);
        let (second, third) = (id_of(&entries[1]), id_of(&entries[2]));
        let shared = entries[2].replace(&format!("\"{third}\""), &format!("\"{second}\""));
        presentation.replace(&entries[2], &shared)
    });
    std::fs::write(&file, &package).unwrap();
    let mut s = viewed(PackageOrigin::File(file.clone()));
    assert_eq!(shown(&s).len(), SLIDES);
    let built = s.built().unwrap().clone();
    for at in [1, 2] {
        let hidden = s.set_slides_hidden(&BTreeSet::from([at]), true);
        let drawn = s.set_slide_ink(at, &[stroke()]);
        for refused in [hidden.err(), drawn.err()] {
            let refused = refused.expect("refused");
            assert!(matches!(refused, SessionError::Product(_)), "{refused}");
        }
        assert!(s.built() == Some(&built), "the deck shown is as it was");
        assert!(
            std::fs::read(&file).unwrap() == package,
            "the file is as it was"
        );
    }
    s.set_slides_hidden(&BTreeSet::from([0, 3]), true).unwrap();
}
