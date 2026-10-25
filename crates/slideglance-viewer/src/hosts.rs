//! The one place the viewer shows its message bars and its dialogs (viewer.md 「화면 원칙」): a
//! screen never draws a bar or a dialog of its own. The window holds one [`MessageHost`] and
//! one [`DialogHost`] ([`Hosts`]).
//!
//! [`Viewer::bar`] answers the bar the window's state calls for, the most urgent first: an
//! error before a warning before information, and among bars of one kind a refusal to open,
//! then the PDF export's bar, then app data not saved, then app data read as its defaults
//! ([`crate::app_data`]). The host is posted that bar each frame and draws it
//! ([`Viewer::show_bar`]), and what was pressed goes to [`Viewer::bar_pressed`]. The bar follows
//! the state, and its text the UI language. Each kind of dialog is an arm of [`ViewerDialog`];
//! what an arm does is its module's (the PDF export's in `export_ui.rs`, a pressed link's in
//! `links.rs`).

use egui::{Context, Ui};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_l10n::Message;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_look::widgets::DialogHost;
use slideglance_look::widgets::{Bar, BarOutcome, MessageHost, MessageKind};

use crate::Viewer;
use crate::commands::Command;
use crate::dispatch::OpenRequest;
#[cfg(not(target_arch = "wasm32"))]
use crate::export::Form;
#[cfg(not(target_arch = "wasm32"))]
use crate::export_ui::ExportBarAction;
#[cfg(not(target_arch = "wasm32"))]
use crate::links::LinkDialog;

/// The dialog the PDF export shows.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ExportDialog {
    /// The file name, the location and the hidden slides.
    Form(Form),
    /// The question about replacing the file the form names.
    Overwrite(Form),
}

/// The dialogs the viewer shows; the web page shows none of its own.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ViewerDialog {
    Export(ExportDialog),
    /// A link pressed in a show ([`crate::links`]).
    Link(LinkDialog),
}

/// What a bar's button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarCommand {
    /// The open dialog again: 「다른 폴더 열기…」 · 「다른 파일 열기…」.
    OpenAgain,
    /// A button of the PDF export's bar.
    #[cfg(not(target_arch = "wasm32"))]
    Export(ExportBarAction),
    /// 「반영」 · 「다시 가져오기」: takes the changes made from outside that wait.
    #[cfg(not(target_arch = "wasm32"))]
    Refresh,
}

/// The hosts the viewer holds: one dialog and one bar at a time.
#[derive(Default)]
pub(crate) struct Hosts {
    #[cfg(not(target_arch = "wasm32"))]
    pub dialogs: DialogHost<ViewerDialog>,
    pub bars: MessageHost<BarCommand>,
}

/// What the bar shown tells of, so a press reaches what posted it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Refusal,
    #[cfg(not(target_arch = "wasm32"))]
    Export,
    #[cfg(not(target_arch = "wasm32"))]
    Refresh,
    #[cfg(not(target_arch = "wasm32"))]
    Updated,
    Unsaved,
    Fallen,
}

/// How urgent a bar of `kind` is: the higher, the sooner it is shown.
fn urgency(kind: MessageKind) -> u8 {
    match kind {
        MessageKind::Error => 2,
        MessageKind::Warning => 1,
        MessageKind::Info => 0,
    }
}

impl Viewer {
    /// The bar the window shows now, if any.
    #[must_use]
    pub fn bar(&self) -> Option<Bar<BarCommand>> {
        self.shown_bar().map(|(_, bar)| bar)
    }

    /// The bar the window shows now and what it tells of: every bar the state calls for, in
    /// the order of [`Source`], the first of the most urgent kind.
    fn shown_bar(&self) -> Option<(Source, Bar<BarCommand>)> {
        let mut bars: Vec<(Source, Bar<BarCommand>)> = Vec::new();
        if let Some(refusal) = self.open_refusal() {
            bars.push((
                Source::Refusal,
                Bar::new(MessageKind::Error, refusal.message())
                    .action(refusal.again().label(), BarCommand::OpenAgain)
                    .closable(),
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(export) = self.export_bar() {
            let mut bar = Bar::new(export.kind, export.message).closable();
            for (text, action) in export.actions {
                bar = bar.action(text, BarCommand::Export(action));
            }
            bars.push((Source::Export, bar));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(bar) = self.refresh_bar() {
            bars.push(bar);
        }
        if let Some(message) = self.data_notices.unsaved() {
            bars.push((
                Source::Unsaved,
                Bar::new(MessageKind::Warning, message.clone()).closable(),
            ));
        }
        if let Some(message) = self.data_notices.fallen() {
            bars.push((
                Source::Fallen,
                Bar::new(MessageKind::Info, message.clone()).closable(),
            ));
        }
        let top = bars.iter().map(|(_, bar)| urgency(bar.kind)).max()?;
        bars.into_iter().find(|(_, bar)| urgency(bar.kind) == top)
    }

    /// The header bar of changes made from outside: the one that waits with its button, or
    /// that the last one was taken.
    #[cfg(not(target_arch = "wasm32"))]
    fn refresh_bar(&self) -> Option<(Source, Bar<BarCommand>)> {
        use crate::following::RefreshReason;
        use crate::keys::{
            VIEWER_REFRESH_APPLY, VIEWER_REFRESH_MANUAL, VIEWER_REFRESH_PPTX,
            VIEWER_REFRESH_REIMPORT, VIEWER_REFRESH_SHOW, VIEWER_REFRESH_UPDATED,
        };

        if self.refresh_waiting() {
            let (message, button) = match self.refresh_reason() {
                Some(RefreshReason::Show) => (VIEWER_REFRESH_SHOW, VIEWER_REFRESH_APPLY),
                Some(RefreshReason::Pptx) => (VIEWER_REFRESH_PPTX, VIEWER_REFRESH_REIMPORT),
                Some(RefreshReason::Manual) | None => (VIEWER_REFRESH_MANUAL, VIEWER_REFRESH_APPLY),
            };
            let bar = Bar::new(MessageKind::Info, Message::from(message))
                .primary_action(button, BarCommand::Refresh);
            return Some((Source::Refresh, bar));
        }
        self.refresh_updated().then(|| {
            (
                Source::Updated,
                Bar::new(MessageKind::Info, Message::from(VIEWER_REFRESH_UPDATED)).closable(),
            )
        })
    }

    /// Does what `outcome` on the bar [`Viewer::bar`] shows asks, and closes that bar: the
    /// button of a refusal runs 「열기」 again through the command table, the
    /// export's buttons show, open or export again the file; the close button only closes it.
    /// `ctx` is the window's, which an export run again asks for frames on.
    pub fn bar_pressed(&mut self, ctx: &Context, outcome: BarOutcome<BarCommand>) {
        let Some((source, _)) = self.shown_bar() else {
            return;
        };
        match (source, outcome) {
            (Source::Refusal, outcome) => {
                let again = self.open_refusal().map(|refusal| refusal.again());
                if outcome == BarOutcome::Action(BarCommand::OpenAgain)
                    && self.run(ctx, Command::Open)
                    && let Some(again) = again
                {
                    // The app that offers folders and files apart opens the one the button names.
                    self.open_requested = Some(OpenRequest::Again(again));
                }
                self.dismiss_open_refusal();
            }
            #[cfg(not(target_arch = "wasm32"))]
            (Source::Export, BarOutcome::Action(BarCommand::Export(action))) => {
                self.export_bar_pressed(action, ctx);
            }
            #[cfg(not(target_arch = "wasm32"))]
            (Source::Export, BarOutcome::Closed) => self.close_export_bar(),
            #[cfg(not(target_arch = "wasm32"))]
            (Source::Refresh, BarOutcome::Action(BarCommand::Refresh)) => self.apply_refresh(),
            #[cfg(not(target_arch = "wasm32"))]
            (Source::Updated, BarOutcome::Closed) => self.close_refresh_updated(),
            (Source::Unsaved, BarOutcome::Closed) => self.data_notices.close_unsaved(),
            (Source::Fallen, BarOutcome::Closed) => self.data_notices.close_fallen(),
            _ => {}
        }
    }

    /// Draws the bar [`Viewer::bar`] answers at the top of what `ui` draws next, taking its
    /// height, so the page below stands under it (the start page's frames), and does what was
    /// pressed on it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn show_bar_in_flow(&mut self, ui: &mut Ui) {
        self.post_bar();
        if let Some(outcome) = self.hosts.bars.show_in_flow(ui, &self.look, &self.l10n) {
            self.bar_pressed(ui.ctx(), outcome);
        }
    }

    /// Draws the bar [`Viewer::bar`] answers over the top of `ui`'s area and does what was
    /// pressed on it.
    pub(crate) fn show_bar(&mut self, ui: &mut Ui) {
        self.post_bar();
        if let Some(outcome) = self.hosts.bars.show(ui, &self.look, &self.l10n) {
            self.bar_pressed(ui.ctx(), outcome);
        }
    }

    /// Posts the bar [`Viewer::bar`] answers to the window's host, or clears it.
    pub(crate) fn post_bar(&mut self) {
        match self.bar() {
            Some(bar) => self.hosts.bars.post(bar),
            None => self.hosts.bars.clear(),
        }
    }

    /// Draws the dialog open over the window, and acts on what the user did with it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn show_dialogs(&mut self, ctx: &Context) {
        self.show_export_dialogs(ctx);
        self.show_link_dialogs(ctx);
    }
}
