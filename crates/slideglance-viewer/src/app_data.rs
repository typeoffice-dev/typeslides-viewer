//! The presentation's part of `app_data`.

use crate::Viewer;
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::font_fetch::FontOrigin;
use typecore_app::settings::SettingsCore;
use typecore_apphost::app_data::AppData;

impl Viewer {
    /// Keeps the app data in `data` and reads the documents the viewer holds from it: the
    /// settings and the display language and, on the desktop, the recent list.
    pub fn set_app_data(&mut self, data: AppData) {
        // Where the groups confirmed are fetched from: the app data names a mirror or none,
        // and a copy that does not read is none (viewer.md 「상태의 소유와 한도」 글꼴 받는 곳).
        #[cfg(not(target_arch = "wasm32"))]
        self.app
            .font_downloads_mut()
            .set_origin(data.load::<FontOrigin>().value);
        *self.app.app_data_mut() = Some(data);
        #[cfg(not(target_arch = "wasm32"))]
        self.recent_loaded();
        self.settings_loaded();
    }

    /// Reads again the documents another window of the app may have changed since this window
    /// read them: the settings, the display language and, on the desktop, the recent list. The
    /// desktop app calls it on every other window when one window changed them.
    pub fn reread_app_data(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.recent_loaded();
        self.settings_loaded();
    }
}
