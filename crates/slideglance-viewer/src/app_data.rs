//! The viewer's use of the app data (`typecore-apphost`, which the editor uses too): the
//! documents a window reads when the app hands it the app data, and the bars that tell a
//! document read as its defaults or not saved, in the viewer's words ([`Notified`]).

use typecore_l10n::Message;

pub use typecore_apphost::app_data::{
    AppData, AppDataError, DataNotices, Document, Fallback, Loaded,
};

use crate::App;
use crate::texts::AppTexts;

/// A document whose fallbacks and failed saves the window tells on a bar
/// ([`App::data_loaded`], [`App::data_saved`]). A document that implements
/// [`Document`] alone (the window places) is read and saved through [`AppData`] directly and
/// falls back without a word.
pub trait Notified: Document {
    /// The sentence of the information bar that tells the document was read as its defaults
    /// for `fallback`.
    fn fallback_message(fallback: &Fallback, texts: &AppTexts) -> Message;

    /// The sentence of the warning bar that tells the document could not be saved.
    fn unsaved_message(texts: &AppTexts) -> Message;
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
        let texts = self.texts;
        self.data_notices
            .loaded::<D>(loaded.fallback.as_ref(), |f| D::fallback_message(f, texts));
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
        let texts = self.texts;
        self.data_notices
            .saved::<D>(result, || D::unsaved_message(texts));
    }

    /// Tells that the document `D` was read as its defaults for `fallback`, on an information
    /// bar. Only the desktop's recent list applies a change to a stored copy it read first.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn data_fell_back<D: Notified>(&mut self, fallback: &Fallback) {
        let texts = self.texts;
        self.data_notices
            .loaded::<D>(Some(fallback), |f| D::fallback_message(f, texts));
    }
}
