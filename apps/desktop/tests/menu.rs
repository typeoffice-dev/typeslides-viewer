//! The viewer's menu bar table as the desktop's menu bar reads it: no command's identifier reads
//! as a row of the recent submenu or of the window list, every shortcut a row shows is a key
//! equivalent, and the menus are named in the UI language.
#![cfg(target_os = "macos")]

use slideglance_viewer::commands::{MENU_BAR, ViewerCommands};
use slideglance_viewer::resources;
use typecore_commands::MenuRow;
use typecore_desktop::menu::{RECENT_ID, WINDOW_ID, accelerator};
use typecore_l10n::{Language, Localizer};

/// No command's row reads as a row of the recent submenu or of the window list.
#[test]
fn no_command_row_reads_as_a_recent_or_window_row() {
    for spec in MENU_BAR {
        for row in spec.rows {
            if let MenuRow::Command { command, .. } = row {
                assert!(!command.id().starts_with(RECENT_ID), "{command:?}");
                assert!(!command.id().starts_with(WINDOW_ID), "{command:?}");
            }
        }
    }
}

/// Every command row that shows a shortcut carries the command's first chord.
#[test]
fn every_menu_shortcut_is_a_key_equivalent() {
    for spec in MENU_BAR {
        for row in spec.rows {
            if let MenuRow::Command {
                command,
                shortcut: true,
                ..
            } = row
                && let Some(chord) = command.spec().menu_chord()
            {
                assert!(accelerator(chord).is_some(), "{command:?}");
            }
        }
    }
}

/// The menus are titled in the language of the localizer, and a language switch renames them.
#[test]
fn the_menus_are_named_in_the_ui_language() {
    let english = Localizer::new(Language::English, &resources());
    let korean = Localizer::new(Language::Korean, &resources());
    let titles = |l10n: &Localizer| -> Vec<String> {
        MENU_BAR
            .iter()
            .map(|spec| l10n.text(spec.title).as_str().to_owned())
            .collect()
    };
    assert_eq!(titles(&english).len(), MENU_BAR.len());
    assert_ne!(
        titles(&english),
        titles(&korean),
        "a language switch renames the menus"
    );
}
