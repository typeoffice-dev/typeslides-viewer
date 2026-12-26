//! The presentation's part of `hosts`.

use crate::Viewer;
#[cfg(not(target_arch = "wasm32"))]
use crate::links::LinkDialog;
use typecore_app::hosts::ViewerDialog;
use typeslides_panels::print::PrintForm;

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

/// The dialogs of the presentation's own: what the core dialog host shows while
/// [`ViewerDialog::Product`] is open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SlidesDialog {
    /// A link pressed in a show ([`crate::links`]).
    #[cfg(not(target_arch = "wasm32"))]
    Link(LinkDialog),
    /// The question when a show that drew ink ends: keep it in the presentation
    /// ([`crate::inking`]).
    KeepInk,
    /// 「인쇄」 with what it has been answered so far ([`crate::print`]).
    Print(PrintForm),
}
