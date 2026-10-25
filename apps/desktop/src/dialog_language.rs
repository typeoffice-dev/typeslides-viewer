//! The system's dialogs (open, save, alerts) in the UI language the user chose.
//!
//! AppKit draws its panels in the first of the app's `AppleLanguages` that the bundle lists
//! (`CFBundleLocalizations`). The viewer writes the chosen language there, in the app's own
//! defaults domain, before AppKit first reads it at start-up, and removes it when the user
//! follows the system language. AppKit reads the value once per launch, so a language chosen
//! while the app runs reaches the system's dialogs at the next launch.
//!
//! The value is written with the `defaults` tool: setting it through `NSUserDefaults` needs
//! `unsafe`, which only the open-documents module may use. The app is only ever told the
//! bundle's identifier; a binary run outside its bundle has none and writes nothing.

use std::process::Command;

use objc2_foundation::NSBundle;
use slideglance_l10n::Language;

/// Makes the system's dialogs follow `language`, `None` for the system's languages. Says
/// whether the app's defaults now say so.
pub fn follow(language: Option<Language>) -> bool {
    let Some(domain) = NSBundle::mainBundle().bundleIdentifier() else {
        return false;
    };
    let domain = domain.to_string();
    let mut defaults = Command::new("/usr/bin/defaults");
    match language {
        Some(language) => {
            defaults.args(["write", &domain, "AppleLanguages", "-array", language.tag()])
        }
        // A domain without the key answers with a failure, which is the state wanted.
        None => defaults.args(["delete", &domain, "AppleLanguages"]),
    };
    match defaults.output() {
        Ok(out) => out.status.success() || language.is_none(),
        Err(e) => {
            log::warn!("the system dialogs' language is not set: {e}");
            false
        }
    }
}
