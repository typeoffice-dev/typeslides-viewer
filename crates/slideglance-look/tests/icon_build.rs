//! The build's icon check (`build/icons.rs`, which the build script runs): the crate's own
//! folder passes, and a folder with a listed icon missing, a file nobody lists, a name listed
//! twice or a malformed name is refused, so the build fails.

#[path = "../build/icons.rs"]
#[allow(dead_code)]
mod icons;

use std::fs;
use std::path::{Path, PathBuf};

use icons::{IconProblem, generate_code, read, variant};

fn crate_icons() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("icons")
}

/// A copy of the crate's icon folder in a fresh directory named `name`.
fn copy(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("icon-build")
        .join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("the old copy is removed");
    }
    fs::create_dir_all(&dir).expect("the copy's folder is made");
    for entry in fs::read_dir(crate_icons()).expect("the icons folder reads") {
        let entry = entry.expect("an entry reads");
        fs::copy(entry.path(), dir.join(entry.file_name())).expect("a file copies");
    }
    dir
}

#[test]
fn the_crate_folder_passes() {
    let sets = read(&crate_icons()).expect("the crate's icons pass the check");
    assert_eq!(sets.len(), 117);
    assert!(
        sets.iter()
            .all(|s| s.designs.iter().any(|(d, _)| *d == icons::BASE))
    );
    let code = generate_code(&crate_icons()).expect("the code is written");
    assert!(code.contains("    FolderOpen,\n"));
    assert!(code.contains("pub const ALL: [Icon; 117]"));
}

#[test]
fn a_listed_icon_without_its_base_design_fails() {
    let dir = copy("missing");
    fs::remove_file(dir.join("pen_20_regular.svg")).expect("the base design is removed");
    let problems = read(&dir).expect_err("the check refuses the folder");
    assert_eq!(
        problems,
        vec![IconProblem::Missing {
            name: "pen".to_string()
        }]
    );
}

#[test]
fn a_name_with_no_file_at_all_fails() {
    let dir = copy("unknown");
    let mut names = fs::read_to_string(dir.join("names.txt")).expect("the list reads");
    names.push_str("slide_wand\n");
    fs::write(dir.join("names.txt"), names).expect("the list is written");
    let problems = read(&dir).expect_err("the check refuses the folder");
    assert_eq!(
        problems,
        vec![IconProblem::Missing {
            name: "slide_wand".to_string()
        }]
    );
}

#[test]
fn a_file_nobody_lists_fails() {
    let dir = copy("unlisted");
    fs::write(dir.join("rocket_20_regular.svg"), "<svg/>").expect("a stray file is written");
    let problems = read(&dir).expect_err("the check refuses the folder");
    assert_eq!(
        problems,
        vec![IconProblem::Unlisted {
            file: "rocket_20_regular.svg".to_string()
        }]
    );
}

#[test]
fn a_name_listed_twice_or_malformed_fails() {
    let dir = copy("names");
    let mut names = fs::read_to_string(dir.join("names.txt")).expect("the list reads");
    names.push_str("pen\nZoom-Fit\n");
    fs::write(dir.join("names.txt"), names).expect("the list is written");
    let problems = read(&dir).expect_err("the check refuses the folder");
    assert_eq!(problems.len(), 2);
    assert!(problems.contains(&IconProblem::Duplicate {
        name: "pen".to_string()
    }));
    assert!(
        problems
            .iter()
            .any(|p| matches!(p, IconProblem::BadName { name, .. } if name == "Zoom-Fit"))
    );
}

#[test]
fn names_turn_into_variants() {
    assert_eq!(variant("folder_open"), "FolderOpen");
    assert_eq!(variant("arrow_counterclockwise"), "ArrowCounterclockwise");
    assert_eq!(variant("pen"), "Pen");
}
