//! The settings: the display language and the viewer's own values, kept in the app data and
//! applied at once, the sections of the settings page, the about page and the license list.
//! Every setting the page shows is read by the behaviour it changes, and a file that does not
//! read, holds an older schema or was saved by a newer app is read as the defaults with the
//! reason shown and a newer app's file is never written.

mod support;

use std::path::Path;

use egui::{Context, Event, Key, Modifiers, RawInput, Rect, Theme, pos2, vec2};
use slideglance_viewer::Viewer;
use slideglance_viewer::commands::Command;
use slideglance_viewer::settings::Settings;
use support::{deck_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::hosts::HostsCore;
use typecore_app::opening::OpeningCore;
use typecore_app::settings::PdfFolder;
use typecore_app::settings::Section;
use typecore_app::settings::SettingsCore;
use typecore_app::settings::Startup;
use typecore_apphost::appearance::Appearance;
use typecore_commands::CoreCommand;
use typecore_l10n::Language;
use typecore_look::about::AboutInfo;
use typecore_look::about::License;
use typecore_look::about::Use;
use typecore_look::about::UsedBy;
use typecore_look::widgets::MessageKind;

const WINDOW: (f32, f32) = (1280.0, 800.0);

const TEXTS: &[&str] = &["MIT License\n\nPermission is hereby granted, free of charge."];
const LICENSES: &[License] = &[
    License {
        name: "egui",
        version: "0.37.0",
        license: "MIT OR Apache-2.0",
        used_by: UsedBy::Crates {
            names: &["typecore-look", "slideglance-viewer"],
            more: 0,
        },
        text: Some(0),
    },
    License {
        name: "taffy",
        version: "0.9.1",
        license: "MIT",
        used_by: UsedBy::Crates {
            names: &[
                "slideglance-layout",
                "slideglance-doc",
                "slideglance-render",
            ],
            more: 4,
        },
        text: Some(0),
    },
    License {
        name: "Fluent UI System Icons",
        version: "1.1.344",
        license: "MIT",
        used_by: UsedBy::Purpose(Use::Icons),
        text: Some(0),
    },
    License {
        name: "no-license-file",
        version: "1.0.0",
        license: "MIT",
        used_by: UsedBy::Crates {
            names: &["slideglance-viewer"],
            more: 0,
        },
        text: None,
    },
];

/// The about data an app gives, here a fixture of the shape the build generates.
const ABOUT: AboutInfo = AboutInfo {
    version: "1.0.0-alpha.0",
    commit: Some("702c12f"),
    licenses: LICENSES,
    groups: &[],
    texts: TEXTS,
};

/// A viewer keeping its app data in `dir`, given the about data and the system's languages.
fn viewer_with_about(dir: &Path, system: &[&str]) -> Viewer {
    let mut v = Viewer::default();
    v.set_app_fonts(Some(support::common::app_fonts()));
    v.set_system_languages(system.iter().map(|s| (*s).to_owned()).collect());
    v.set_about(ABOUT);
    v.set_app_data(support::app_data(dir));
    v.answer_open();
    v
}

fn stored(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join("app-data").join(name)).unwrap()
}

fn write_stored(dir: &Path, name: &str, text: &str) {
    let file = dir.join("app-data").join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

fn bar_kind(v: &Viewer) -> Option<MessageKind> {
    v.bar().map(|bar| bar.kind)
}

/// One frame of `v` in a window, with `events`.
fn frame(ctx: &Context, v: &mut Viewer, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(WINDOW.0, WINDOW.1),
        )),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| v.show(ui));
    output.textures_delta.clear();
}

fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// ⌘ on macOS is Ctrl on the platform a test context reports.
fn command() -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    }
}

#[test]
fn the_display_language_is_applied_at_once_and_kept_for_the_next_start() {
    let dir = scratch("settings-language");
    let mut v = viewer_with_about(&dir, &["en-US"]);
    assert_eq!(v.language(), Language::English, "the system's language");
    assert_eq!(v.chosen_language(), None);

    v.choose_language(Some(Language::Korean));
    assert_eq!(v.language(), Language::Korean, "at once");
    let language = json(&stored(&dir, "language.json"));
    assert_eq!(language["schema"], 1);
    assert_eq!(language["language"], "ko");

    // The next start reads it before the system's language.
    let next = viewer_with_about(&dir, &["en-US"]);
    assert_eq!(next.language(), Language::Korean);
    assert_eq!(next.chosen_language(), Some(Language::Korean));

    // 「시스템 언어 사용」 follows the system again, and the file says none.
    let mut v = next;
    v.choose_language(None);
    assert_eq!(v.language(), Language::English);
    assert!(json(&stored(&dir, "language.json"))["language"].is_null());
    assert_eq!(
        viewer_with_about(&dir, &["ko-KR"]).language(),
        Language::Korean
    );
    assert_eq!(
        viewer_with_about(&dir, &["fr-FR", "en"]).language(),
        Language::English
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An app that gives no system languages keeps the language it set with `set_language` until
/// the user chooses one.
#[test]
fn an_app_that_gave_no_system_languages_keeps_the_language_it_set() {
    let dir = scratch("settings-language-kept");
    let mut v = Viewer::default();
    v.set_language(Language::Korean);
    v.set_app_data(support::app_data(&dir));
    assert_eq!(v.language(), Language::Korean);
    v.choose_language(Some(Language::English));
    assert_eq!(v.language(), Language::English);
    let mut next = Viewer::default();
    next.set_language(Language::Korean);
    next.set_app_data(support::app_data(&dir));
    assert_eq!(
        next.language(),
        Language::English,
        "what the user chose wins"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// On macOS a language chosen while the app runs reaches the system's open and save dialogs
/// at the next launch, and a bar says so until it is closed.
#[cfg(target_os = "macos")]
#[test]
fn a_language_chosen_while_running_says_the_dialogs_follow_at_the_next_launch() {
    use typecore_app::keys::VIEWER_SETTINGS_LANGUAGE_RESTART;
    use typecore_look::widgets::BarOutcome;

    let mut v = Viewer::default();
    assert!(v.bar().is_none());
    v.choose_language(Some(Language::English));
    let bar = v.bar().expect("a bar says it");
    assert_eq!(bar.message.key, VIEWER_SETTINGS_LANGUAGE_RESTART);
    assert!(bar.closable);
    v.bar_pressed(&Context::default(), BarOutcome::Closed);
    assert!(v.bar().is_none());
}

/// The window follows the system's appearance, frame by frame as the system changes, until
/// 「어둡게 모드 끄기」 is turned on, which holds the light theme whatever the system draws
/// (viewer.md 「색」 테마). The system's theme is this test's input, as egui reads it from the window.
#[test]
fn the_theme_follows_the_systems_until_one_is_chosen() {
    let dir = scratch("settings-theme");
    let mut v = viewer_with_about(&dir, &[]);
    let ctx = Context::default();
    let drawn = |ctx: &Context, v: &mut Viewer, system: Theme| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(WINDOW.0, WINDOW.1),
            )),
            system_theme: Some(system),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| v.show(ui));
        output.textures_delta.clear();
        ctx.theme()
    };
    assert_eq!(v.settings().appearance, Appearance::System);
    assert_eq!(drawn(&ctx, &mut v, Theme::Dark), Theme::Dark);
    assert_eq!(
        drawn(&ctx, &mut v, Theme::Light),
        Theme::Light,
        "followed as it changes"
    );
    v.change_settings(|s| s.appearance = Appearance::Light);
    assert_eq!(
        drawn(&ctx, &mut v, Theme::Dark),
        Theme::Light,
        "「어둡게 모드 끄기」 holds the light theme"
    );
    assert_eq!(json(&stored(&dir, "settings.json"))["appearance"], "light");
    v.change_settings(|s| s.appearance = Appearance::System);
    assert_eq!(drawn(&ctx, &mut v, Theme::Light), Theme::Light);
    assert_eq!(json(&stored(&dir, "settings.json"))["appearance"], "system");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_settings_are_kept_with_a_schema_and_read_at_the_next_start_within_their_bounds() {
    let dir = scratch("settings-kept");
    let mut v = viewer_with_about(&dir, &[]);
    assert_eq!(*v.settings(), Settings::default());
    v.change_settings(|s| {
        s.startup = Startup::LastPresentation;
        s.recent_count = 20;
        s.pdf_folder = PdfFolder::Documents;
        s.pdf_hidden = true;
        s.pdf_open = true;
    });
    let file = json(&stored(&dir, "settings.json"));
    assert_eq!(file["schema"], 1);
    assert_eq!(file["startup"], "last-presentation");
    assert_eq!(file["recent_count"], 20);
    assert_eq!(file["pdf_folder"], "documents");
    assert_eq!(file["pdf_hidden"], true);
    assert_eq!(file["pdf_open"], true);
    assert_eq!(*viewer_with_about(&dir, &[]).settings(), *v.settings());

    // A value the settings do not offer is brought within them, when it is read and when it is
    // changed to.
    v.change_settings(|s| s.recent_count = 7);
    assert_eq!(v.settings().recent_count, 10);
    write_stored(
        &dir,
        "settings.json",
        r#"{"schema": 1, "recent_count": 999, "startup": "start-page"}"#,
    );
    assert_eq!(viewer_with_about(&dir, &[]).settings().recent_count, 20);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A settings file that does not read or holds an older schema is read as the defaults with the
/// reason on an information bar and written again by the next change; one a newer app saved is
/// read as the defaults too but never written.
#[test]
fn a_damaged_older_or_newer_settings_file_reads_as_the_defaults_and_a_newer_one_is_never_written() {
    for (name, text, rewritten) in [
        ("damaged", "{ broken".to_owned(), true),
        (
            "older",
            r#"{"schema": 0, "pdf_open": true}"#.to_owned(),
            true,
        ),
        (
            "newer",
            r#"{"schema": 2, "pdf_open": true, "later": 1}"#.to_owned(),
            false,
        ),
    ] {
        let dir = scratch(&format!("settings-{name}"));
        write_stored(&dir, "settings.json", &text);
        let mut v = viewer_with_about(&dir, &[]);
        assert_eq!(*v.settings(), Settings::default(), "{name}");
        assert_eq!(
            bar_kind(&v),
            Some(MessageKind::Info),
            "{name}: the reason is shown"
        );
        let shown = v.text(&v.bar().unwrap().message).as_str().to_owned();
        let expected = match name {
            "damaged" => "The saved settings could not be read, so the default settings are used.",
            _ => "The saved settings are from another version, so the default settings are used.",
        };
        assert_eq!(shown, expected, "{name}");
        assert_eq!(
            stored(&dir, "settings.json"),
            text,
            "{name}: left as it was until a change"
        );

        v.change_settings(|s| s.pdf_hidden = true);
        assert!(v.settings().pdf_hidden, "{name}: applied in this window");
        if rewritten {
            assert_eq!(json(&stored(&dir, "settings.json"))["schema"], 1, "{name}");
            assert_eq!(
                bar_kind(&v),
                None,
                "{name}: the bar goes once the file is this build's"
            );
        } else {
            assert_eq!(
                stored(&dir, "settings.json"),
                text,
                "{name}: never overwritten"
            );
            assert_eq!(bar_kind(&v), Some(MessageKind::Info), "{name}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn a_settings_file_that_cannot_be_written_says_so_and_the_value_still_applies() {
    let dir = scratch("settings-unsaved");
    std::fs::create_dir_all(
        dir.join("app-data")
            .join("settings.json")
            .join("in-the-way"),
    )
    .unwrap();
    let mut v = viewer_with_about(&dir, &[]);
    // The directory in the way reads as unreadable first.
    assert_eq!(bar_kind(&v), Some(MessageKind::Info));
    v.change_settings(|s| s.pdf_open = true);
    assert!(v.settings().pdf_open);
    assert_eq!(bar_kind(&v), Some(MessageKind::Warning));
    let shown = v.text(&v.bar().unwrap().message).as_str().to_owned();
    assert_eq!(
        shown,
        "The settings could not be saved. Changes are lost when you close this window."
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A recent list longer than the settings' count shows that many rows, and 「목록 지우기」
/// empties it for the next start too.
#[test]
fn the_recent_count_sets_the_rows_of_the_start_page_and_clearing_empties_the_list() {
    let dir = scratch("settings-recent");
    let entries: Vec<String> = (0..12)
        .map(|k| {
            format!(
                r#"{{"path": "/Decks/deck-{k}", "kind": "folder", "opened": {}}}"#,
                100 - k
            )
        })
        .collect();
    write_stored(
        &dir,
        "recent.json",
        &format!(r#"{{"schema": 1, "entries": [{}]}}"#, entries.join(",")),
    );
    let mut v = viewer_with_about(&dir, &[]);
    assert_eq!(v.recent_rows().len(), 10, "the first count");
    for count in [5, 20, 10] {
        v.change_settings(|s| s.recent_count = count);
        assert_eq!(v.recent_rows().len(), count.min(12), "count {count}");
    }
    assert_eq!(viewer_with_about(&dir, &[]).recent_rows().len(), 10, "kept");

    v.clear_recent();
    assert!(v.recent().entries().is_empty());
    assert!(v.recent_rows().is_empty());
    let next = viewer_with_about(&dir, &[]);
    assert!(next.recent().entries().is_empty(), "the file is empty too");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_start_up_setting_opens_the_last_presentation_or_the_start_page() {
    let dir = scratch("settings-startup");
    let deck = deck_in(&dir, "quarterly");
    let mut first = viewer_in(&dir);
    first.open_path(&deck);
    support::opened(&mut first);
    assert!(first.presentation().is_some());

    let mut start = viewer_with_about(&dir, &[]);
    start.open_startup();
    assert!(
        start.presentation().is_none(),
        "the start page is the first value"
    );

    let mut last = viewer_with_about(&dir, &[]);
    last.change_settings(|s| s.startup = Startup::LastPresentation);
    let mut next = viewer_with_about(&dir, &[]);
    next.open_startup();
    support::opened(&mut next);
    assert!(
        next.presentation().is_some(),
        "the presentation opened last"
    );
    assert_eq!(next.presentation_name().as_deref(), Some("quarterly"));

    // With nothing in the list there is nothing to open.
    let empty = scratch("settings-startup-empty");
    let mut v = viewer_with_about(&empty, &[]);
    v.change_settings(|s| s.startup = Startup::LastPresentation);
    v.open_startup();
    assert!(v.presentation().is_none());
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&empty).unwrap();
}

#[test]
fn settings_and_about_open_through_the_command_table_and_escape_goes_back() {
    let dir = scratch("settings-commands");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    assert!(
        v.enabled(Command::Core(CoreCommand::Options)),
        "from the start page"
    );
    assert!(
        !v.enabled(Command::Core(CoreCommand::About)),
        "the app gave no about data"
    );
    assert!(!v.run(&ctx, Command::Core(CoreCommand::About)));

    // ⌘, opens the page, Escape closes it, and it opens again from a presentation.
    frame(&ctx, &mut v, vec![press(Key::Comma, command())]);
    assert_eq!(v.page(), Some(Page::Settings(Section::General)));
    frame(&ctx, &mut v, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(v.page(), None);

    v.set_about(ABOUT);
    assert!(v.enabled(Command::Core(CoreCommand::About)));
    assert!(v.run(&ctx, Command::Core(CoreCommand::About)));
    assert_eq!(v.page(), Some(Page::Settings(Section::About)));
    // The settings page is reachable from another page, as the shortcuts page is left by ⌘,.
    assert!(v.run(&ctx, Command::Core(CoreCommand::Options)));
    assert_eq!(v.page(), Some(Page::Settings(Section::General)));
    frame(&ctx, &mut v, vec![press(Key::Escape, Modifiers::NONE)]);

    let deck = deck_in(&dir, "quarterly");
    v.open_path(&deck);
    support::opened(&mut v);
    assert!(v.run(&ctx, Command::Core(CoreCommand::Options)));
    assert_eq!(v.slide(), 0, "the view under the page is as it was");
    std::fs::remove_dir_all(&dir).unwrap();
}
