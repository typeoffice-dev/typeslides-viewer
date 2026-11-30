//! The presentation's part of `hosts`.

use crate::Viewer;
use crate::hosts::SlidesDialog;
use crate::hosts::ViewerDialog;

impl Viewer {
    /// Opens the presentation's dialog `dialog` in place of the one open.
    pub(crate) fn open_slides_dialog(&mut self, dialog: SlidesDialog) {
        self.slides.dialog = Some(dialog);
        self.app.hosts_mut().dialogs.open(ViewerDialog::Product);
    }

    /// The presentation's dialog open, if the dialog open is one.
    pub(crate) fn slides_dialog(&self) -> Option<&SlidesDialog> {
        match self.app.hosts().dialogs.current() {
            Some(ViewerDialog::Product) => self.slides.dialog.as_ref(),
            _ => None,
        }
    }
}
