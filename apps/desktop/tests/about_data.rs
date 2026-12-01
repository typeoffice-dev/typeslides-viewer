//! The viewer's about data as the app ships it: its NOTICE parses and names the logo and the
//! icons with their source and license text, the desktop app's library list for each target
//! holds that target's crates alone, and every use the license groups name has its name in each
//! language.
#![cfg(not(target_arch = "wasm32"))]

#[path = "../../../crates/slideglance-viewer/tests/typecore/mod.rs"]
mod typecore;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use typecore_about_build::{GROUPS_FILE, libraries, metadata_for, parse_groups, parse_notice};

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The file or folder at `path`, a path of this repository or, under `crates/typecore-*`, of
/// the TypeCORE checkout this build reads.
fn located(path: &str) -> PathBuf {
    match path.strip_prefix("crates/") {
        Some(rest) if rest.starts_with("typecore-") => {
            let (name, inside) = rest.split_once('/').unwrap_or((rest, ""));
            typecore::crate_dir(name).join(inside)
        }
        _ => root().join(path),
    }
}

/// Where a NOTICE block says its material was copied to.
fn copied_to(text: &str) -> String {
    text.split("copied unchanged to")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .map(|path| path.trim_end_matches('.').to_string())
        .expect("the block says where the material was copied to")
}

#[test]
fn the_repository_notice_parses_and_every_block_carries_a_text() {
    let notice = include_str!("../../../NOTICE");
    let entries = parse_notice(notice).unwrap();
    assert!(entries.len() >= 10, "{}", entries.len());
    for entry in &entries {
        assert!(!entry.text.is_empty(), "{} has no text", entry.name);
    }
    assert!(entries.iter().any(|e| e.name == "SlideGlance logo"));
}

/// The logo is the original repository's `icon.svg` copied into the look's assets, and the
/// icons are the Fluent designs: each is named in the NOTICE with its source, where it was
/// copied to, and its license text.
#[test]
fn the_logo_and_the_icons_are_named_in_the_notice_with_their_source_and_license_text() {
    let entries = parse_notice(include_str!("../../../NOTICE")).unwrap();
    let named = |name: &str| {
        entries
            .iter()
            .find(|e| e.name == name)
            .unwrap_or_else(|| panic!("the NOTICE has no block for {name}"))
    };
    let logo = named("SlideGlance logo");
    assert_eq!(logo.used_for, "Logo");
    assert!(logo.text.contains("apps/landing/icon.svg"), "{}", logo.text);
    let copied = copied_to(&logo.text);
    assert!(located(&copied).is_file(), "{copied} is not a file");
    assert!(logo.text.contains("Permission is hereby granted"));

    let icons = named("Fluent UI System Icons");
    assert_eq!(icons.used_for, "Icons");
    assert_eq!(icons.license, "MIT");
    assert!(icons.text.contains("fluentui-system-icons"));
    assert!(icons.text.contains("Permission is hereby granted"));
    assert!(
        icons
            .text
            .contains("Copyright (c) 2020 Microsoft Corporation")
    );
    let folder = copied_to(&icons.text);
    let folder = folder.trim_end_matches("*.svg");
    assert!(located(folder).is_dir(), "{folder} is not a folder");
}

/// The desktop app's list for each target holds the crates that target builds and none
/// another platform's build would: the macOS list has the macOS accessibility adapter and
/// no Windows, Linux or Wayland crate, and the Windows list the other way round.
#[test]
fn each_target_lists_only_the_crates_it_builds() {
    let desktop = Path::new(env!("CARGO_MANIFEST_DIR"));
    let names = |target: &str| -> BTreeSet<String> {
        let metadata = metadata_for(desktop, target).unwrap();
        libraries(&metadata, "slideglance-viewer-desktop")
            .unwrap()
            .into_iter()
            .map(|l| l.name)
            .collect()
    };
    let elsewhere = [
        "accesskit_windows",
        "accesskit_unix",
        "atspi",
        "sctk-adwaita",
    ];
    let mac = names("x86_64-apple-darwin");
    assert!(mac.contains("accesskit_macos"));
    for name in elsewhere {
        assert!(!mac.contains(name), "{name} in the macOS list");
    }
    let windows = names("x86_64-pc-windows-msvc");
    assert!(windows.contains("accesskit_windows"));
    assert!(!windows.contains("accesskit_macos"));
    assert!(!windows.contains("sctk-adwaita"));
}

/// Every use the repository's groups name has its name in each language the apps ship: in the
/// look's strings (TypeCORE) or in one of this workspace's crates' about.ftl.
#[test]
fn every_use_of_the_repositorys_groups_has_its_name_in_both_languages() {
    let groups = parse_groups(&fs::read_to_string(root().join(GROUPS_FILE)).unwrap()).unwrap();
    let mut folders: Vec<PathBuf> = fs::read_dir(root().join("crates"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    folders.push(typecore::crate_dir("typecore-look"));
    for lang in ["ko", "en"] {
        let strings: String = folders
            .iter()
            .filter_map(|folder| {
                fs::read_to_string(folder.join(format!("strings/{lang}/about.ftl"))).ok()
            })
            .collect();
        for group in &groups {
            for id in &group.uses {
                assert!(
                    strings
                        .lines()
                        .any(|l| l.starts_with(&format!("about-licenses-use-{id} ="))),
                    "{lang}: no name for the use {id} of {}",
                    group.name
                );
            }
        }
    }
}
