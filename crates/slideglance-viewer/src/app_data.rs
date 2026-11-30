//! The viewer's use of the app data (`typecore-apphost`, which the editor uses too): the
//! documents a window reads when the app hands it the app data, and the bars that tell a
//! document read as its defaults or not saved, in the viewer's words ([`Notified`]).

use typecore_l10n::Message;

use slideglance_session::SLIDEGLANCE;
pub use typecore_apphost::app_data::{
    AppData, AppDataError, DataNotices, Document, Fallback, Loaded,
};
use typecore_apphost::identity::AppIdentity;

use crate::App;
use crate::Viewer;
use crate::settings::SettingsCore;
#[cfg(not(target_arch = "wasm32"))]
use typecore_app::font_fetch::FontOrigin;

/// The viewer's identity: the product's ([`SLIDEGLANCE`]) under the viewer's name and bundle
/// identifier, as its bundle's `Info.plist` names it.
pub const VIEWER: AppIdentity = AppIdentity {
    name: "SlideGlance Viewer",
    bundle_id: "dev.slideglance.viewer",
    log_stem: "viewer",
    window_document: "viewer-window.json",
    ..SLIDEGLANCE
};

/// A document whose fallbacks and failed saves the window tells on a bar
/// ([`App::data_loaded`], [`App::data_saved`]). A document that implements
/// [`Document`] alone (the window places) is read and saved through [`AppData`] directly and
/// falls back without a word.
pub trait Notified: Document {
    /// The sentence of the information bar that tells the document was read as its defaults
    /// for `fallback`.
    fn fallback_message(fallback: &Fallback) -> Message;

    /// The sentence of the warning bar that tells the document could not be saved.
    fn unsaved_message() -> Message;
}

impl Viewer {
    /// Keeps the app data in `data` and reads the documents the viewer holds from it: the
    /// settings and the display language and, on the desktop, the recent list.
    pub fn set_app_data(&mut self, data: AppData) {
        // Where the groups confirmed are fetched from: the app data names a mirror or none,
        // and a copy that does not read is none (viewer.md 「상태의 소유와 한도」 글꼴 받는 곳).
        #[cfg(not(target_arch = "wasm32"))]
        self.app
            .font_downloads
            .set_origin(data.load::<FontOrigin>().value);
        self.app.app_data = Some(data);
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

impl App {
    /// The app data, when the app gave one.
    #[must_use]
    pub fn app_data(&self) -> Option<&AppData> {
        self.app_data.as_ref()
    }

    /// The document `D` from the app data ([`AppData::load`]), its defaults without app data.
    /// When the stored copy did not read, the window tells it on an information bar until it
    /// is closed or `D` is saved.
    pub fn data_loaded<D: Notified>(&mut self) -> D {
        let Some(data) = &self.app_data else {
            return D::default();
        };
        let loaded = data.load::<D>();
        self.data_notices
            .loaded::<D>(loaded.fallback.as_ref(), D::fallback_message);
        loaded.value
    }

    /// Stores `document` in the app data ([`AppData::save`]); whether it was stored. When it
    /// could not be, the window tells it on a warning bar until it is closed or `D` is saved.
    pub fn data_saved<D: Notified>(&mut self, document: &D) -> bool {
        let Some(data) = &self.app_data else {
            return false;
        };
        let result = data.save(document);
        self.data_saved_as::<D>(&result);
        result.is_ok()
    }

    /// Tells how storing the document `D` ended ([`AppData::save`]): a failed save on a warning
    /// bar; a save that stored it closes the bars `D` had.
    pub(crate) fn data_saved_as<D: Notified>(&mut self, result: &Result<(), AppDataError>) {
        self.data_notices.saved::<D>(result, D::unsaved_message);
    }

    /// Tells that the document `D` was read as its defaults for `fallback`, on an information
    /// bar. Only the desktop's recent list applies a change to a stored copy it read first.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn data_fell_back<D: Notified>(&mut self, fallback: &Fallback) {
        self.data_notices
            .loaded::<D>(Some(fallback), D::fallback_message);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// The name and bundle identifier the viewer's bundle is written with are its identity's.
    #[test]
    fn the_bundle_names_the_viewer_as_its_identity_does() {
        let plist = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../apps/desktop/packaging/Info.plist.in"),
        )
        .unwrap();
        for (key, value) in [
            ("CFBundleIdentifier", VIEWER.bundle_id),
            ("CFBundleName", VIEWER.name),
        ] {
            assert!(
                plist.contains(&format!("<key>{key}</key><string>{value}</string>")),
                "{key}"
            );
        }
    }
}
