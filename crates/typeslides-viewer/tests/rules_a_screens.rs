//! Rules of the screens' structure (viewer.md 「화면 원칙」) and the presenter view's next preview
//! (viewer.md 「트리거」).

use crate::support;

use crate::typecore;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use typecore_session::Session;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use support::motion::MotionDeck;
use support::{framed, scratch, settle};
use typecore_l10n::Language;
use typeslides_session::SlidesSession;
use typeslides_viewer::{View, Viewer};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// A line that branches on the platform: an attribute or a macro on the operating system, the
/// architecture, or the unix and windows families.
fn branches_on_platform(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or("");
    let cfg = code.contains("cfg(") || code.contains("cfg!(") || code.contains("cfg_attr(");
    cfg && ["target_os", "target_arch", "unix", "windows"]
        .iter()
        .any(|w| code.contains(w))
}

/// Platform branches stand only in the files of `platform_cfg_files.txt`, each filed under one of
/// the categories viewer.md names; a file listed there holds one. The viewer, both panels crates,
/// both app crates and the command rows keep a list each, beside their tests.
#[test]
fn platform_branches_stand_only_in_the_files_of_the_declared_categories() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let lists = [
        (
            "typeslides-viewer",
            crates.join("typeslides-viewer"),
            include_str!("platform_cfg_files.txt").to_string(),
        ),
        (
            "typeslides-panels",
            crates.join("typeslides-panels"),
            include_str!("../../typeslides-panels/tests/platform_cfg_files.txt").to_string(),
        ),
    ]
    .into_iter()
    .chain(
        [
            "typecore-panels",
            "typecore-app",
            "typecore-apphost",
            "typecore-commands",
        ]
        .map(|krate| {
            (
                krate,
                typecore::crate_dir(krate),
                typecore::read(krate, "tests/platform_cfg_files.txt"),
            )
        }),
    );
    for (krate, folder, declared) in lists {
        branches_stand_in_their_files(krate, &folder.join("src"), &declared);
    }
}

/// The platform branches of the sources under `root` stand only in the files `declared` lists.
fn branches_stand_in_their_files(krate: &str, root: &Path, declared: &str) {
    let categories: BTreeSet<&str> = [
        "window",
        "dialog",
        "files",
        "threads",
        "clock",
        "device",
        "availability",
        "test",
    ]
    .into();
    let mut listed = BTreeSet::new();
    for line in declared.lines().filter(|l| !l.starts_with('#')) {
        let (file, category) = line.split_once(" | ").expect("file | category");
        assert!(
            categories.contains(category.trim()),
            "{krate} {file}: {category} is no category"
        );
        listed.insert(file.trim().to_owned());
    }
    let mut files = Vec::new();
    sources(root, &mut files);
    assert!(!files.is_empty(), "{krate} holds no source");
    let mut found = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        if text.lines().any(branches_on_platform) {
            found.insert(
                file.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
    let outside: Vec<_> = found.difference(&listed).collect();
    assert!(
        outside.is_empty(),
        "{krate}: a platform branch outside the declared files: {outside:?}"
    );
    let empty: Vec<_> = listed.difference(&found).collect();
    assert!(
        empty.is_empty(),
        "{krate}: listed without a platform branch: {empty:?}"
    );
}

/// The viewer and the shared panels place nothing themselves: they depend on no crate that lays
/// out slides or text, and name none in their sources, so slide pictures, find boxes and link
/// areas are what the render crate returns.
#[test]
fn the_viewer_depends_on_no_layout_crate_and_names_none() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for member in ["typeslides-viewer", "typeslides-panels"] {
        let manifest = std::fs::read_to_string(crates.join(member).join("Cargo.toml")).unwrap();
        let mut files = Vec::new();
        sources(&crates.join(member).join("src"), &mut files);
        for banned in ["layout", "text"] {
            let krate = format!("typeslides-{banned}");
            let name = krate.replace('-', "_");
            assert!(
                !manifest.lines().any(|l| l.trim_start().starts_with(&krate)),
                "{member}'s Cargo.toml depends on {krate}"
            );
            for file in &files {
                let text = std::fs::read_to_string(file).unwrap();
                assert!(
                    !text.contains(&format!("{name}::")) && !text.contains(&format!("use {name}")),
                    "{} names {name}",
                    file.display()
                );
            }
        }
    }
}

fn presenter_at(name: &str, slide: usize) -> egui_kittest::Harness<'static, support::Framed> {
    let deck = MotionDeck {
        trigger: true,
        ..MotionDeck::default()
    };
    let dir = scratch(name);
    // Without the deck's timings the show waits on every slide for the presenter.
    let file = deck.pptx(&dir, "motion.pptx", r#"<p:showPr useTimings="0"/>"#);
    let session = Session::view_pptx(
        typecore_package::deferred::PackageOrigin::File(file),
        &typeslides_viewer::READ_LIMITS,
        Some(support::common::app_fonts()),
    )
    .unwrap();
    let mut v = Viewer::new(session);
    v.go_to(slide);
    v.set_view(View::Presenter);
    let mut h = framed(v, Language::Korean, (1600.0, 900.0));
    settle(&mut h, |s| &s.viewer);
    h
}

/// A trigger shape is a button on the slide shown; the next preview beside it draws the next
/// slide at rest, with no trigger button of that slide.
#[test]
fn the_presenters_next_preview_carries_no_trigger_of_the_next_slide() {
    // Slide 4 holds the trigger; slide 3 is shown and slide 4 is the next preview.
    let mut h = presenter_at("rules-a-next-preview", 2);
    assert_eq!(h.state().viewer.showing(), Some(2));
    assert_eq!(
        h.state_mut().viewer.show_preview().map(|(slide, ..)| slide),
        Some(3),
        "the next preview is the slide holding the trigger"
    );
    assert!(
        h.query_by_role_and_label(Role::Button, "Start button")
            .is_none(),
        "the next slide's trigger is no button of the presenter view"
    );
    // Shown itself, the slide's trigger is a button.
    let h = presenter_at("rules-a-next-preview-main", 3);
    assert!(
        h.query_by_role_and_label(Role::Button, "Start button")
            .is_some(),
        "the slide shown has its trigger button"
    );
}
