//! The one place the viewer shows its message bars, its dialogs and its status popovers
//! (viewer.md 「화면 원칙」): a screen never draws a bar, a dialog or a popover of its own. The
//! window holds one [`MessageHost`], one [`DialogHost`] and one [`PopoverHost`] ([`Hosts`]).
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
use typecore_l10n::{Args, Message};
use typecore_look::Icon;
use typecore_look::widgets::{Bar, BarOutcome, DialogHost, MessageHost, MessageKind, PopoverHost};
use typecore_panels::unlocking::PasswordForm;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::SourceState;

#[cfg(not(target_arch = "wasm32"))]
use typecore_l10n::Localizer;
#[cfg(not(target_arch = "wasm32"))]
use typecore_look::widgets::{DialogButton, DialogKind, DialogSpec, Label};

use crate::App;
use crate::Viewer;
use crate::commands::Command;
use crate::dispatch::DispatchCore;
use crate::dispatch::OpenRequest;
use crate::download::DownloadForm;
#[cfg(not(target_arch = "wasm32"))]
use crate::export::Form;
#[cfg(not(target_arch = "wasm32"))]
use crate::export_ui::ExportBarAction;
use crate::fonts_ui::FontBar;
use crate::fonts_ui::FontsUiCore;
use crate::keys;
#[cfg(not(target_arch = "wasm32"))]
use crate::links::LinkDialog;
use crate::refusal::OpenRefusal;
use crate::unlocking::UnlockingCore;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_panels::SlidesShownOf;
use typecore_commands::CoreCommand;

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
    /// The PDF export the browser saves ([`crate::download`]).
    Download(DownloadForm),
    /// Why the changed files did not build (「자세히」 on the bar that says so).
    #[cfg(not(target_arch = "wasm32"))]
    Failure(Message),
    /// The question before a show or a PDF export while font groups the presentation needs
    /// were not fetched, and what waits for its answer ([`crate::fonts_ui`]).
    Fonts(&'static str),
    /// 「열기 암호」: the password of a PPTX package encrypted with one ([`crate::unlocking`]).
    Password(PasswordForm),
    /// Whether to open the package named so although its integrity check fails.
    Unverified(String),
    /// A dialog of the presentation's own, which its part holds ([`SlidesDialog`]).
    Product,
    /// Whether to repair the damaged package named so as PowerPoint repairs it.
    Repair(String),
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
}

impl Viewer {
    /// Opens the presentation's dialog `dialog` in place of the one open.
    pub(crate) fn open_slides_dialog(&mut self, dialog: SlidesDialog) {
        self.slides.dialog = Some(dialog);
        self.app.hosts.dialogs.open(ViewerDialog::Product);
    }

    /// The presentation's dialog open, if the dialog open is one.
    pub(crate) fn slides_dialog(&self) -> Option<&SlidesDialog> {
        match self.app.hosts.dialogs.current() {
            Some(ViewerDialog::Product) => self.slides.dialog.as_ref(),
            _ => None,
        }
    }
}

/// What a bar's button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarCommand {
    /// The open dialog again: 「다른 폴더 열기…」 · 「다른 파일 열기…」.
    OpenAgain,
    /// 「열기 암호」 again after a wrong password: 「암호 다시 입력…」.
    RetryPassword,
    /// The app fonts that could not be fetched, fetched again: 「다시 시도」.
    RetryFonts,
    /// The font groups the presentation needs, fetched: 「받기」.
    FetchGroups,
    /// The confirmation put off: 「나중에」.
    LaterGroups,
    /// The group being fetched, stopped: 「취소」.
    CancelGroups,
    /// The group that failed, fetched again: 「다시 시도」.
    RetryGroups,
    /// A button of the PDF export's bar.
    #[cfg(not(target_arch = "wasm32"))]
    Export(ExportBarAction),
    /// 「새로 고침」: takes the changes made from outside that wait.
    #[cfg(not(target_arch = "wasm32"))]
    Refresh,
    /// 「자세히」: why the changed files did not build.
    #[cfg(not(target_arch = "wasm32"))]
    Details,
}

/// The hosts the viewer holds: one dialog and one bar at a time.
#[derive(Default)]
pub(crate) struct Hosts {
    pub dialogs: DialogHost<ViewerDialog>,
    pub bars: MessageHost<BarCommand>,
    /// The status indicator's popover open.
    pub popovers: PopoverHost<StatusPopover>,
}

/// The popovers the status bar's indicators open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusPopover {
    /// 「글꼴 대체 n」's list of the fonts drawn in another face and the fonts not read.
    Fonts,
    /// 「이 컴퓨터의 글꼴 n」's list of the fonts installed on the machine that drew slides.
    Installed,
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
    #[cfg(not(target_arch = "wasm32"))]
    Failed,
    #[cfg(not(target_arch = "wasm32"))]
    Gone,
    #[cfg(target_os = "macos")]
    Restart,
    Unsaved,
    Fallen,
    Locator,
    Hidden,
    Skipped,
    Ink,
    Opened,
    Fonts,
    SlowOrigin,
    Download,
    Groups,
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
            let bar = Bar::new(MessageKind::Error, refusal.message());
            let bar = match refusal {
                OpenRefusal::WrongPassword { .. } => {
                    bar.action(keys::VIEWER_PASSWORD_RETRY, BarCommand::RetryPassword)
                }
                _ => bar.action(refusal.again().label(), BarCommand::OpenAgain),
            };
            bars.push((Source::Refusal, bar.closable()));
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
        if let Some(message) = self.gone_message() {
            bars.push((
                Source::Gone,
                Bar::new(MessageKind::Error, message)
                    .action(keys::VIEWER_EXTERNAL_REOPEN, BarCommand::OpenAgain)
                    .closable(),
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(bar) = self.refresh_bar() {
            bars.push(bar);
        }
        #[cfg(target_os = "macos")]
        if self.app.restart_notice {
            bars.push((
                Source::Restart,
                Bar::new(
                    MessageKind::Info,
                    Message::from(keys::VIEWER_SETTINGS_LANGUAGE_RESTART),
                )
                .closable(),
            ));
        }
        if let Some(message) = self.app.data_notices.unsaved() {
            bars.push((
                Source::Unsaved,
                Bar::new(MessageKind::Warning, message.clone()).closable(),
            ));
        }
        if let Some(message) = &self.app.fonts_problem {
            bars.push((
                Source::Fonts,
                Bar::new(MessageKind::Error, message.clone())
                    .action(keys::VIEWER_FONTS_RETRY, BarCommand::RetryFonts)
                    .closable(),
            ));
        }
        match self.font_bar() {
            Some(FontBar::Confirm(message)) => bars.push((
                Source::Groups,
                Bar::new(MessageKind::Info, message)
                    .icon(Icon::TextFont)
                    .primary_action(keys::VIEWER_FONTS_DOWNLOAD, BarCommand::FetchGroups)
                    .action(keys::VIEWER_FONTS_LATER, BarCommand::LaterGroups),
            )),
            Some(FontBar::Fetching(message, share)) => bars.push((
                Source::Groups,
                Bar::new(MessageKind::Info, message)
                    .icon(Icon::ArrowDownload)
                    .progress(share)
                    .action(keys::VIEWER_FONTS_CANCEL, BarCommand::CancelGroups),
            )),
            Some(FontBar::Failed(message)) => bars.push((
                Source::Groups,
                Bar::new(MessageKind::Error, message)
                    .action(keys::VIEWER_FONTS_RETRY, BarCommand::RetryGroups)
                    .closable(),
            )),
            None => {}
        }
        if self.app.slow_origin {
            bars.push((
                Source::SlowOrigin,
                Bar::new(MessageKind::Warning, keys::VIEWER_WEB_SLOW_ORIGIN).closable(),
            ));
        }
        if let Some(message) = self.app.data_notices.fallen() {
            bars.push((
                Source::Fallen,
                Bar::new(MessageKind::Info, message.clone()).closable(),
            ));
        }
        if let Some((kind, message)) = &self.app.locator_bar {
            bars.push((Source::Locator, Bar::new(*kind, message.clone()).closable()));
        }
        if let Some((kind, message)) = &self.app.open_notice {
            bars.push((Source::Opened, Bar::new(*kind, message.clone()).closable()));
        }
        if let Some((kind, message)) = &self.slides.hide_bar {
            bars.push((Source::Hidden, Bar::new(*kind, message.clone()).closable()));
        }
        if let Some((kind, message)) = &self.slides.skipped_bar {
            bars.push((Source::Skipped, Bar::new(*kind, message.clone()).closable()));
        }
        if let Some((kind, message)) = &self.slides.ink_bar {
            bars.push((Source::Ink, Bar::new(*kind, message.clone()).closable()));
        }
        if let Some((kind, message)) = &self.app.download_bar {
            bars.push((
                Source::Download,
                Bar::new(*kind, message.clone()).closable(),
            ));
        }
        let top = bars.iter().map(|(_, bar)| urgency(bar.kind)).max()?;
        bars.into_iter().find(|(_, bar)| urgency(bar.kind) == top)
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
            (Source::Refusal, BarOutcome::Action(BarCommand::RetryPassword)) => {
                self.ask_password_again();
            }
            (Source::Refusal, outcome) => {
                let again = self.open_refusal().map(|refusal| refusal.again());
                if outcome == BarOutcome::Action(BarCommand::OpenAgain)
                    && self.run(ctx, Command::Core(CoreCommand::Open))
                    && let Some(again) = again
                {
                    // The app that offers folders and files apart opens the one the button names.
                    self.app.open_requested = Some(OpenRequest::Again(again));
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
            #[cfg(not(target_arch = "wasm32"))]
            (Source::Gone, BarOutcome::Action(BarCommand::OpenAgain)) => {
                self.run(ctx, Command::Core(CoreCommand::Open));
            }
            #[cfg(not(target_arch = "wasm32"))]
            (Source::Gone, BarOutcome::Closed) => self.app.gone_closed = true,
            #[cfg(not(target_arch = "wasm32"))]
            (Source::Failed, BarOutcome::Action(BarCommand::Details)) => {
                if let Some(problem) = self.rebuild_problem().cloned() {
                    self.app.hosts.dialogs.open(ViewerDialog::Failure(problem));
                }
            }
            #[cfg(target_os = "macos")]
            (Source::Restart, BarOutcome::Closed) => self.app.restart_notice = false,
            (Source::Unsaved, BarOutcome::Closed) => self.app.data_notices.close_unsaved(),
            (Source::Fallen, BarOutcome::Closed) => self.app.data_notices.close_fallen(),
            (Source::Locator, BarOutcome::Closed) => self.app.locator_bar = None,
            (Source::Hidden, BarOutcome::Closed) => self.slides.hide_bar = None,
            (Source::Skipped, BarOutcome::Closed) => self.slides.skipped_bar = None,
            (Source::Ink, BarOutcome::Closed) => self.slides.ink_bar = None,
            (Source::Opened, BarOutcome::Closed) => self.app.open_notice = None,
            (Source::Fonts, BarOutcome::Action(BarCommand::RetryFonts)) => {
                self.app.fonts_problem = None;
                self.app.fonts_retry = true;
            }
            (Source::Fonts, BarOutcome::Closed) => self.app.fonts_problem = None,
            (Source::Groups, BarOutcome::Action(BarCommand::FetchGroups)) => {
                self.fetch_missing_fonts();
            }
            (Source::Groups, BarOutcome::Action(BarCommand::LaterGroups)) => {
                self.app.font_downloads.later = true;
            }
            (Source::Groups, BarOutcome::Action(BarCommand::CancelGroups)) => {
                self.app.font_downloads.cancel();
            }
            (Source::Groups, BarOutcome::Action(BarCommand::RetryGroups)) => {
                self.app.font_downloads.retry();
            }
            (Source::Groups, BarOutcome::Closed) => self.app.font_downloads.dismiss_failure(),
            (Source::SlowOrigin, BarOutcome::Closed) => self.app.slow_origin = false,
            (Source::Download, BarOutcome::Closed) => self.app.download_bar = None,
            _ => {}
        }
    }

    /// Draws the bar [`Viewer::bar`] answers at the top of what `ui` draws next, taking its
    /// height, so the page below stands under it (the start page's frames), and does what was
    /// pressed on it; the narrow touch layout's bar above the slide area too.
    pub(crate) fn show_bar_in_flow(&mut self, ui: &mut Ui) {
        self.post_bar();
        if let Some(outcome) = self
            .app
            .hosts
            .bars
            .show_in_flow(ui, &self.app.look, &self.app.l10n)
        {
            self.bar_pressed(ui.ctx(), outcome);
        }
    }

    /// Draws the bar [`Viewer::bar`] answers over the top of `ui`'s area and does what was
    /// pressed on it.
    pub(crate) fn show_bar(&mut self, ui: &mut Ui) {
        self.post_bar();
        if let Some(outcome) = self.app.hosts.bars.show(ui, &self.app.look, &self.app.l10n) {
            self.bar_pressed(ui.ctx(), outcome);
        }
    }

    /// Posts the bar [`Viewer::bar`] answers to the window's host, or clears it.
    pub(crate) fn post_bar(&mut self) {
        match self.bar() {
            Some(bar) => self.app.hosts.bars.post(bar),
            None => self.app.hosts.bars.clear(),
        }
    }

    /// Draws the dialog open over the window, and acts on what the user did with it.
    pub(crate) fn show_dialogs(&mut self, ctx: &Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.show_export_dialogs(ctx);
            self.show_link_dialogs(ctx);
            self.show_failure_dialog(ctx);
        }
        self.show_fonts_dialog(ctx);
        self.show_unlocking_dialogs(ctx);
        self.show_keep_ink_dialog(ctx);
    }
}

impl App {
    /// The header bar of changes made from outside: the one that waits with its button, or
    /// that the last one was taken.
    #[cfg(not(target_arch = "wasm32"))]
    fn refresh_bar(&self) -> Option<(Source, Bar<BarCommand>)> {
        use crate::keys::{
            VIEWER_REFRESH_CHANGED, VIEWER_REFRESH_DETAILS, VIEWER_REFRESH_FAILED,
            VIEWER_REFRESH_RELOAD, VIEWER_REFRESH_UPDATED, VIEWER_SLIDES_REBUILD_BROKEN_MESSAGE,
        };

        if self.rebuild_problem().is_some() {
            // The slide being fixed, when an error stands on one (「다시 빌드가 깨짐」); else
            // that the changed files do not build.
            let fixing = self
                .shown
                .as_ref()
                .and_then(|shown| shown.errors().iter().find_map(|e| e.slide));
            let message = match fixing {
                Some(number) => Message::new(
                    VIEWER_SLIDES_REBUILD_BROKEN_MESSAGE,
                    Args::new().number("number", number as f64),
                ),
                None => Message::from(VIEWER_REFRESH_FAILED),
            };
            let bar = Bar::new(MessageKind::Warning, message)
                .action(VIEWER_REFRESH_DETAILS, BarCommand::Details);
            return Some((Source::Failed, bar));
        }
        // A slide show, a PPTX file and 「파일이 수정되면 자동으로 새로 고침」 off all wait for
        // the same button.
        if self.refresh_waiting() {
            let bar = Bar::new(MessageKind::Info, Message::from(VIEWER_REFRESH_CHANGED))
                .primary_action(VIEWER_REFRESH_RELOAD, BarCommand::Refresh);
            return Some((Source::Refresh, bar));
        }
        self.refresh_updated().then(|| {
            (
                Source::Updated,
                Bar::new(MessageKind::Info, Message::from(VIEWER_REFRESH_UPDATED)).closable(),
            )
        })
    }

    /// What the bar says while the presentation's folder or PPTX file is gone from where it was
    /// opened (「폴더가 없어짐」 · 「PPTX 파일이 없어짐」), unless its bar was closed since it went.
    #[cfg(not(target_arch = "wasm32"))]
    fn gone_message(&self) -> Option<Message> {
        let shown = self.shown.as_ref()?;
        if shown.source() != SourceState::Gone || self.gone_closed {
            return None;
        }
        Some(Message::from(match self.opened() {
            Some((_, kind)) if !kind.folder => keys::VIEWER_EXTERNAL_PPTX_MISSING_MESSAGE,
            _ => keys::VIEWER_EXTERNAL_FOLDER_MISSING_MESSAGE,
        }))
    }

    /// Why the changed files did not build, while the last build that did stays shown;
    /// `None` when the files build or nothing was built from them yet.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn rebuild_problem(&self) -> Option<&Message> {
        let shown = self.shown.as_ref()?;
        shown.built()?;
        shown.problem()
    }

    /// Draws why the changed files did not build while that dialog is open; its button and
    /// Esc close it.
    #[cfg(not(target_arch = "wasm32"))]
    fn show_failure_dialog(&mut self, ctx: &Context) {
        let Some(ViewerDialog::Failure(problem)) = self.hosts.dialogs.current().cloned() else {
            return;
        };
        let (look, l10n) = (&self.look, &self.l10n);
        self.hosts.dialogs.show(
            ctx,
            look,
            |_| failure_spec(l10n),
            |_, ui| failure_body(ui, l10n, &problem),
        );
    }
}

/// The title, width and button of the dialog that says why the changed files did not build.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn failure_spec(l10n: &Localizer) -> DialogSpec {
    DialogSpec {
        title: l10n.text(keys::VIEWER_REFRESH_FAILED),
        kind: DialogKind::Question,
        buttons: vec![DialogButton::primary(
            l10n.text(keys::VIEWER_REFRESH_DETAILS_OK),
        )],
    }
}

/// Draws why the changed files did not build: the build's own message.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn failure_body(ui: &mut Ui, l10n: &Localizer, problem: &Message) {
    ui.add(Label::new(l10n.message(problem)).wrap());
}
