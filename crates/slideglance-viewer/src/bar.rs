//! The window's message bar: the one place that decides which bar the window shows and what
//! its buttons do. A screen draws the bar [`Viewer::bar`] answers and hands what was pressed to
//! [`Viewer::bar_pressed`]; it never keeps a bar of its own. One bar shows at a time, the most
//! urgent first: an error (a refusal to open), then a warning (app data not saved), then
//! information (app data read as its defaults, [`crate::app_data`]).

use slideglance_l10n::{Key, Message};

use crate::Viewer;

/// The three kinds of message bar (viewer.md 「색」 메시지 막대).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKind {
    Info,
    Warning,
    Error,
}

/// The bar the window shows: its kind, its sentence, the button beside it and whether it
/// has a close button.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub kind: BarKind,
    pub message: Message,
    /// The text of the button the bar offers, if any.
    pub action: Option<Key>,
    pub closable: bool,
}

/// What was pressed on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPress {
    /// The bar's button.
    Action,
    /// The close button.
    Close,
}

impl Viewer {
    /// The bar the window shows now, if any.
    #[must_use]
    pub fn bar(&self) -> Option<Bar> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(refusal) = self.open_refusal() {
            return Some(Bar {
                kind: BarKind::Error,
                message: refusal.message(),
                action: Some(refusal.again().label()),
                closable: true,
            });
        }
        if let Some(message) = self.data_notices.unsaved() {
            return Some(Bar {
                kind: BarKind::Warning,
                message: message.clone(),
                action: None,
                closable: true,
            });
        }
        if let Some(message) = self.data_notices.fallen() {
            return Some(Bar {
                kind: BarKind::Info,
                message: message.clone(),
                action: None,
                closable: true,
            });
        }
        None
    }

    /// Does what `press` on the bar [`Viewer::bar`] shows asks: the button of a refusal asks
    /// for the open dialog again and closes the bar; the close button closes it.
    pub fn bar_pressed(&mut self, press: BarPress) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.open_refusal().is_some() {
            if press == BarPress::Action {
                self.request_open();
            }
            self.dismiss_open_refusal();
            return;
        }
        if press != BarPress::Close {
            return;
        }
        if self.data_notices.unsaved().is_some() {
            self.data_notices.close_unsaved();
        } else {
            self.data_notices.close_fallen();
        }
    }
}
