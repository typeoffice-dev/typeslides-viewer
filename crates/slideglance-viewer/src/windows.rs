//! The presentation's part of `windows`.

use crate::Viewer;
use typecore_app::windows::WindowRequest;

impl Viewer {
    /// 「새 창」: asks the window host for a second window on the presentation shown, on the
    /// slide shown. Nothing when no presentation opened from a path is shown.
    pub(crate) fn request_new_window(&mut self) {
        let Some((path, _)) = self.opened() else {
            return;
        };
        let request = WindowRequest::NewWindow {
            path: path.to_path_buf(),
            slide: self.slides.deck_view.slide,
        };
        self.app.windows_mut().requests.push(request);
    }
}
