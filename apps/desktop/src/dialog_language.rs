//! The system's dialogs (open, save, alerts) in the UI language the user chose.
//!
//! AppKit draws its panels in the first of the app's `AppleLanguages` that the bundle lists
//! (`CFBundleLocalizations`). The viewer writes the chosen language there, in the app's own
//! defaults domain, before AppKit first reads it at start-up, and removes it when the user
//! follows the system language. AppKit reads the value once per launch, so a language chosen
//! while the app runs reaches the system's dialogs at the next launch.
//!
//! The value is written with the `defaults` tool: setting it through `NSUserDefaults` needs
//! `unsafe`, which only the open-documents and click-counts modules may use. The app is only ever told the
//! bundle's identifier; a binary run outside its bundle has none and writes nothing.
//!
//! The app's own `AppleLanguages` comes first in what the process reads as its preferred
//! languages, so the system's languages are read from the global domain ([`system_languages`]).

use std::process::Command;

use objc2_foundation::{NSArray, NSBundle, NSString, NSUserDefaults, ns_string};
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

/// The system's languages, most wanted first: the user's global `AppleLanguages`, which the
/// app's own value written by [`follow`] does not hide. `None` when the global domain holds no
/// list, in which case the process's preferred languages are the system's.
pub fn system_languages() -> Option<Vec<String>> {
    let global = NSUserDefaults::standardUserDefaults()
        .persistentDomainForName(ns_string!("NSGlobalDomain"))?;
    let list = global
        .objectForKey(ns_string!("AppleLanguages"))?
        .downcast::<NSArray>()
        .ok()?;
    let languages: Vec<String> = list
        .iter()
        .filter_map(|item| item.downcast::<NSString>().ok())
        .map(|tag| tag.to_string())
        .collect();
    (!languages.is_empty()).then_some(languages)
}
