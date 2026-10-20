//! The window's message bar: the one place that decides which bar the window shows and what
//! its buttons do. [`Viewer::bar`] answers the bar the window's state calls for, the most
//! urgent first: an error (a refusal to open), then a warning (app data not saved), then
//! information (app data read as its defaults, [`crate::app_data`]). The window's one
//! [`MessageHost`] is posted that bar each frame and draws it ([`Viewer::show_bar`]), and what
//! was pressed goes to [`Viewer::bar_pressed`]. No screen keeps a bar of its own: the bar
//! follows the state, and its text the UI language.

use egui::Ui;
use slideglance_look::widgets::{Bar, BarOutcome, MessageHost, MessageKind};

use crate::Viewer;

/// The window's message host.
pub(crate) type Bars = MessageHost<BarCommand>;

/// What a bar's button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarCommand {
    /// The open dialog again: 「다른 폴더 열기…」 · 「다른 파일 열기…」.
    OpenAgain,
}

impl Viewer {
    /// The bar the window shows now, if any.
    #[must_use]
    pub fn bar(&self) -> Option<Bar<BarCommand>> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(refusal) = self.open_refusal() {
            return Some(
                Bar::new(MessageKind::Error, refusal.message())
                    .action(refusal.again().label(), BarCommand::OpenAgain)
                    .closable(),
            );
        }
        if let Some(message) = self.data_notices.unsaved() {
            return Some(Bar::new(MessageKind::Warning, message.clone()).closable());
        }
        if let Some(message) = self.data_notices.fallen() {
            return Some(Bar::new(MessageKind::Info, message.clone()).closable());
        }
        None
    }

    /// Does what `outcome` on the bar [`Viewer::bar`] shows asks: the button of a refusal asks
    /// for the open dialog again and closes the bar; the close button closes it.
    pub fn bar_pressed(&mut self, outcome: BarOutcome<BarCommand>) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.open_refusal().is_some() {
            if outcome == BarOutcome::Action(BarCommand::OpenAgain) {
                self.request_open();
            }
            self.dismiss_open_refusal();
            return;
        }
        if outcome != BarOutcome::Closed {
            return;
        }
        if self.data_notices.unsaved().is_some() {
            self.data_notices.close_unsaved();
        } else {
            self.data_notices.close_fallen();
        }
    }

    /// Draws the bar [`Viewer::bar`] answers at the top of what `ui` draws next, taking its
    /// height, so the page below stands under it (the start page's frames), and does what was
    /// pressed on it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn show_bar_in_flow(&mut self, ui: &mut Ui) {
        self.post_bar();
        if let Some(outcome) = self.bars.show_in_flow(ui, &self.look, &self.l10n) {
            self.bar_pressed(outcome);
        }
    }

    /// Posts the bar [`Viewer::bar`] answers to the window's host, or clears it.
    fn post_bar(&mut self) {
        match self.bar() {
            Some(bar) => self.bars.post(bar),
            None => self.bars.clear(),
        }
    }

    /// Draws the bar [`Viewer::bar`] answers over the top of `ui`'s area and does what was
    /// pressed on it.
    pub(crate) fn show_bar(&mut self, ui: &mut Ui) {
        self.post_bar();
        if let Some(outcome) = self.bars.show(ui, &self.look, &self.l10n) {
            self.bar_pressed(outcome);
        }
    }
}
