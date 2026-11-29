//! Which theme an app's screens are drawn in, as both apps keep it in their settings: the
//! system's, followed while it changes, or the light one while 「어둡게 모드 끄기」 is on.
//! PowerPoint 16.114 keeps this one checkbox under 환경설정 › 일반 › 개인 설정, off at first;
//! no setting draws the dark theme over a light system. The slides and the show are drawn alike
//! in every theme.
//!
//! A settings file keeps it as `appearance`: "light" reads as 「어둡게 모드 끄기」 on, and any
//! other value ("system", "dark") as off.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The theme an app's screens are drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    /// The theme of the system's appearance (web: `prefers-color-scheme`), followed while it
    /// changes; the light one when the system tells none. 「어둡게 모드 끄기」 is off.
    #[default]
    System,
    /// The light theme whatever the system's appearance: 「어둡게 모드 끄기」 is on.
    Light,
}

impl Appearance {
    /// The appearance with 「어둡게 모드 끄기」 on or off.
    #[must_use]
    pub fn dark_mode_off(on: bool) -> Self {
        if on {
            Appearance::Light
        } else {
            Appearance::System
        }
    }

    /// Whether 「어둡게 모드 끄기」 is on.
    #[must_use]
    pub fn is_dark_mode_off(self) -> bool {
        self == Appearance::Light
    }

    /// Whether the theme chosen is dark; `None` follows the system.
    #[must_use]
    pub fn dark(self) -> Option<bool> {
        match self {
            Appearance::System => None,
            Appearance::Light => Some(false),
        }
    }

    /// The value the settings file keeps.
    #[must_use]
    pub fn tag(self) -> &'static str {
        match self {
            Appearance::System => "system",
            Appearance::Light => "light",
        }
    }

    /// The appearance a kept value reads as: "light" is 「어둡게 모드 끄기」 on, any other value
    /// off.
    #[must_use]
    pub fn from_tag(tag: &str) -> Self {
        Appearance::dark_mode_off(tag == "light")
    }
}

impl Serialize for Appearance {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.tag())
    }
}

impl<'de> Deserialize<'de> for Appearance {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let tag = String::deserialize(deserializer)?;
        Ok(Appearance::from_tag(&tag))
    }
}

#[cfg(test)]
mod tests {
    use super::Appearance;

    #[test]
    fn a_kept_value_reads_as_the_checkbox_and_is_written_back() {
        for (kept, on) in [
            ("light", true),
            ("system", false),
            ("dark", false),
            ("other", false),
        ] {
            let read: Appearance = serde_json::from_str(&format!("\"{kept}\"")).unwrap();
            assert_eq!(read.is_dark_mode_off(), on, "{kept}");
        }
        assert_eq!(
            serde_json::to_string(&Appearance::dark_mode_off(true)).unwrap(),
            "\"light\""
        );
        assert_eq!(
            serde_json::to_string(&Appearance::dark_mode_off(false)).unwrap(),
            "\"system\""
        );
        assert_eq!(Appearance::default(), Appearance::System);
        assert_eq!(Appearance::System.dark(), None);
        assert_eq!(Appearance::Light.dark(), Some(false));
    }
}
