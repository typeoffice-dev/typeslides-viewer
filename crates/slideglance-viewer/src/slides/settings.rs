//! The presentation's part of `settings`.

use crate::Viewer;
use crate::app_data::Document;
use crate::settings::Settings;
use crate::settings::SettingsCore;

impl Viewer {
    /// The settings in force.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.slides.settings
    }

    /// Changes the settings with `change`, applies them at once and keeps them in the app
    /// data.
    pub fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.slides.settings.clone();
        change(&mut settings);
        settings.bound();
        if settings == self.slides.settings {
            return;
        }
        let motion = settings.motion != self.slides.settings.motion;
        let hidden = settings.show_hidden != self.slides.settings.show_hidden;
        self.slides.settings = settings;
        self.apply_recent_count();
        if motion {
            self.show_motion();
        }
        if hidden {
            self.show_hidden_slides();
        }
        let saved = self.slides.settings.clone();
        self.data_saved(&saved);
    }
}
