//! The one place the viewer shows its message bars and its dialogs (viewer.md 「화면 원칙」): a
//! screen never draws a bar or a dialog of its own. Each kind of thing the viewer shows is an
//! arm of [`ViewerDialog`] or [`ViewerBarAction`], and the hosts of `slideglance-look` hold the
//! one that is shown; what an arm does is its module's (the PDF export's in `export_ui.rs`).

use egui::{Context, Ui};
use slideglance_look::widgets::{DialogHost, MessageHost};

use crate::Viewer;
#[cfg(not(target_arch = "wasm32"))]
use crate::export::Form;
#[cfg(not(target_arch = "wasm32"))]
use crate::export_ui::ExportBarAction;

/// The dialog the PDF export shows.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ExportDialog {
    /// The file name, the location and the hidden slides.
    Form(Form),
    /// The question about replacing the file the form names.
    Overwrite(Form),
}

/// The dialogs the viewer shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ViewerDialog {
    #[cfg(not(target_arch = "wasm32"))]
    Export(ExportDialog),
}

/// What a button of a message bar the viewer shows asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ViewerBarAction {
    #[cfg(not(target_arch = "wasm32"))]
    Export(ExportBarAction),
}

/// The hosts the viewer holds: one dialog and one bar at a time.
#[derive(Default)]
pub(crate) struct Hosts {
    pub dialogs: DialogHost<ViewerDialog>,
    pub bars: MessageHost<ViewerBarAction>,
}

impl Viewer {
    /// Draws the dialog open over the window, and acts on what the user did with it.
    pub(crate) fn show_dialogs(&mut self, ctx: &Context) {
        #[cfg(not(target_arch = "wasm32"))]
        self.show_export_dialogs(ctx);
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }

    /// Draws the message bar over the top of `ui`'s area, and acts on its buttons.
    pub(crate) fn show_bars(&mut self, ui: &mut Ui) {
        #[cfg(not(target_arch = "wasm32"))]
        self.show_export_bar(ui);
        #[cfg(target_arch = "wasm32")]
        let _ = ui;
    }
}
