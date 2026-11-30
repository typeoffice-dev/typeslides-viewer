//! The files the app keeps in its data folder (viewer.md 「상태의 소유와 한도」): the display
//! language's file and how a failure to read or write it is told.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::path::Path;

use slideglance_viewer::Viewer;
use slideglance_viewer::hosts::HostsCore;
use slideglance_viewer::settings::SettingsCore;
use support::scratch;
use typecore_l10n::Language;
use typecore_look::widgets::MessageKind;

/// A viewer keeping its app data in `dir` on a system whose language is English.
fn viewer_in(dir: &Path) -> Viewer {
    let mut v = Viewer::default();
    v.set_app_fonts(Some(support::common::app_fonts()));
    v.set_system_languages(vec!["en-US".to_owned()]);
    v.set_app_data(support::app_data(dir));
    v.answer_open();
    v
}

fn write_stored(dir: &Path, name: &str, text: &str) {
    let file = dir.join("app-data").join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn shown(v: &Viewer) -> Option<(MessageKind, String)> {
    v.bar()
        .map(|bar| (bar.kind, v.text(&bar.message).as_str().to_owned()))
}

/// `language.json` that cannot be read (damaged, another schema version, a value the user
/// cannot choose) reads as the system language; a damaged or other-version file tells why on
/// the same info bar the settings use, and a value the viewer does not offer does not.
#[test]
fn an_unreadable_language_file_reads_as_the_system_language_and_says_so_as_the_settings_do() {
    for (name, text, expected) in [
        (
            "damaged",
            "{ broken",
            Some("The saved settings could not be read, so the default settings are used."),
        ),
        (
            "older",
            r#"{"schema": 0, "language": "ko"}"#,
            Some("The saved settings are from another version, so the default settings are used."),
        ),
        (
            "newer",
            r#"{"schema": 2, "language": "ko"}"#,
            Some("The saved settings are from another version, so the default settings are used."),
        ),
        ("unchoosable", r#"{"schema": 1, "language": "fr"}"#, None),
    ] {
        let dir = scratch(&format!("rules-c-files-language-{name}"));
        write_stored(&dir, "language.json", text);
        let v = viewer_in(&dir);
        assert_eq!(
            v.language(),
            Language::English,
            "{name}: the system's language"
        );
        assert_eq!(v.chosen_language(), None, "{name}");
        assert_eq!(
            shown(&v),
            expected.map(|e| (MessageKind::Info, e.to_owned())),
            "{name}"
        );
        if name == "newer" {
            // A newer file is never overwritten: the choice lasts this run only.
            let mut v = viewer_in(&dir);
            v.choose_language(Some(Language::Korean));
            assert_eq!(v.language(), Language::Korean, "applied at once");
            assert_eq!(
                std::fs::read_to_string(dir.join("app-data/language.json")).unwrap(),
                text,
                "never overwritten"
            );
        }
    }
}

/// A `language.json` that cannot be written says so on the warning bar the settings use, and the
/// language chosen still applies in this window.
#[test]
fn a_language_file_that_cannot_be_written_says_so_and_the_choice_still_applies() {
    let dir = scratch("rules-c-files-language-unsaved");
    std::fs::create_dir_all(
        dir.join("app-data")
            .join("language.json")
            .join("in-the-way"),
    )
    .unwrap();
    let mut v = viewer_in(&dir);
    v.choose_language(Some(Language::Korean));
    assert_eq!(v.language(), Language::Korean, "applied at once");
    assert_eq!(
        shown(&v),
        Some((
            MessageKind::Warning,
            "설정을 저장하지 못했습니다. 바꾼 값은 이 창을 닫으면 사라집니다.".to_owned()
        ))
    );
}
