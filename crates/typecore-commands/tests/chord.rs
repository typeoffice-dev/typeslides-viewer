//! A chord's modifiers: the shortcut it gives egui, and how a key press with egui's modifiers
//! is read against it on macOS and elsewhere.

use egui::{Key, KeyboardShortcut, Modifiers};
use typecore_commands::Chord;

/// ⌘ on macOS: egui sets both `command` and `mac_cmd`.
const MAC_COMMAND: Modifiers = Modifiers::MAC_CMD.plus(Modifiers::COMMAND);
/// Ctrl off macOS: egui sets both `ctrl` and `command`.
const OTHER_CTRL: Modifiers = Modifiers::CTRL.plus(Modifiers::COMMAND);

#[test]
fn a_chord_gives_egui_the_shortcut_of_its_modifiers() {
    for modifiers in [
        Modifiers::NONE,
        Modifiers::COMMAND,
        Modifiers::COMMAND.plus(Modifiers::SHIFT),
        Modifiers::COMMAND.plus(Modifiers::ALT),
        Modifiers::CTRL.plus(Modifiers::ALT),
        Modifiers::MAC_CMD.plus(Modifiers::CTRL),
    ] {
        let chord = Chord::of(modifiers, Key::Z);
        assert_eq!(chord.shortcut(), KeyboardShortcut::new(modifiers, Key::Z));
    }
}

#[test]
fn a_command_chord_takes_the_command_key_and_no_control_key_on_macos() {
    let chord = Chord::of(Modifiers::COMMAND, Key::G);
    assert!(chord.matches(Key::G, MAC_COMMAND));
    assert!(chord.matches(Key::G, OTHER_CTRL));
    assert!(!chord.matches(Key::G, MAC_COMMAND.plus(Modifiers::SHIFT)));
    assert!(!chord.matches(Key::G, MAC_COMMAND.plus(Modifiers::CTRL)));
    assert!(!chord.matches(Key::G, Modifiers::CTRL));
}

#[test]
fn a_control_chord_takes_the_control_key_on_macos_and_elsewhere() {
    let chord = Chord::of(Modifiers::CTRL.plus(Modifiers::ALT), Key::ArrowUp);
    assert!(chord.matches(Key::ArrowUp, Modifiers::CTRL.plus(Modifiers::ALT)));
    assert!(chord.matches(Key::ArrowUp, OTHER_CTRL.plus(Modifiers::ALT)));
    assert!(!chord.matches(Key::ArrowUp, MAC_COMMAND.plus(Modifiers::ALT)));
    assert!(!chord.matches(
        Key::ArrowUp,
        MAC_COMMAND.plus(Modifiers::CTRL).plus(Modifiers::ALT)
    ));
    assert!(!chord.matches(Key::ArrowUp, Modifiers::ALT));
}

#[test]
fn a_chord_of_the_macs_own_command_key_takes_it_alone() {
    let chord = Chord::of(Modifiers::MAC_CMD.plus(Modifiers::CTRL), Key::F);
    assert!(chord.matches(Key::F, MAC_COMMAND.plus(Modifiers::CTRL)));
    assert!(!chord.matches(Key::F, OTHER_CTRL));
    assert!(!chord.matches(Key::F, MAC_COMMAND));
}
