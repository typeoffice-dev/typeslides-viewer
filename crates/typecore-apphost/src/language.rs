//! The display language: the UI language the user chose, kept in the app data as one document
//! (`language.json`) the apps of a product all read and write, so the language is one value
//! for all of them. `{"schema": 1, "language": "ko"}`; `null` is the system language.

use serde::{Deserialize, Serialize};
use typecore_l10n::Language;

use crate::app_data::Document;
use crate::identity::AppIdentity;

/// The name of the language document's file and its schema version.
pub const LANGUAGE_FILE: &str = "language.json";
pub const LANGUAGE_SCHEMA: u32 = 1;

/// The display language the user chose: one of [`Language::CHOOSABLE`] by its tag, or none,
/// which follows the system's languages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayLanguage {
    language: Option<String>,
}

impl DisplayLanguage {
    /// The language chosen, `None` for the system language.
    #[must_use]
    pub fn chosen(&self) -> Option<Language> {
        let tag = self.language.as_deref()?;
        Language::CHOOSABLE.into_iter().find(|l| l.tag() == tag)
    }

    /// The document that chooses `language`; the system language for `None`.
    #[must_use]
    pub fn of(language: Option<Language>) -> Self {
        DisplayLanguage {
            language: language.map(|l| l.tag().to_owned()),
        }
    }
}

impl Document for DisplayLanguage {
    fn name(_identity: &AppIdentity) -> &'static str {
        LANGUAGE_FILE
    }
    const SCHEMA: u32 = LANGUAGE_SCHEMA;

    /// A tag that names no language the user can choose is the system language.
    fn bound(&mut self) {
        if self.chosen().is_none() {
            self.language = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_tag_the_user_cannot_choose_is_the_system_language() {
        for (tag, chosen) in [
            ("ko", Some(Language::Korean)),
            ("en", Some(Language::English)),
            ("en-XA", None),
            ("fr", None),
        ] {
            let mut document = DisplayLanguage {
                language: Some(tag.to_owned()),
            };
            document.bound();
            assert_eq!(document.chosen(), chosen, "{tag}");
        }
    }

    /// The stored form is the one both apps read: the schema beside the tag, `null` for the
    /// system language.
    #[test]
    fn the_document_is_stored_as_the_tag_or_null() {
        let chosen = serde_json::to_value(DisplayLanguage::of(Some(Language::Korean))).unwrap();
        assert_eq!(chosen, serde_json::json!({"language": "ko"}));
        let system = serde_json::to_value(DisplayLanguage::of(None)).unwrap();
        assert_eq!(system, serde_json::json!({"language": null}));
        assert_eq!(
            (LANGUAGE_FILE, DisplayLanguage::SCHEMA),
            ("language.json", 1)
        );
    }
}
