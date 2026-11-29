//! Which theme an app's screens are drawn in, as both apps keep it in their settings: the
//! system's, followed while it changes, or one chosen. The slides and the show are drawn alike in
//! every theme.

use serde::{Deserialize, Serialize};

/// The theme an app's screens are drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    /// The theme of the system's appearance (web: `prefers-color-scheme`), followed while it
    /// changes; the light one when the system tells none.
    #[default]
    System,
    /// The light theme.
    Light,
    /// The dark theme.
    Dark,
}

impl Appearance {
    /// Every choice, in the order the settings list them.
    pub const ALL: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

    /// Whether the theme chosen is dark; `None` follows the system.
    #[must_use]
    pub fn dark(self) -> Option<bool> {
        match self {
            Appearance::System => None,
            Appearance::Light => Some(false),
            Appearance::Dark => Some(true),
        }
    }
}
