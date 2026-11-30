//! A presentation opened from a path on the desktop, followed on a thread of its own
//! ([`SessionThread`]): the window never waits for it to open or to build again.
//!
//! **Opening.** [`App::open_path`] starts the thread and the window draws at once: the slide
//! area says the presentation is being opened (viewer.md 「여는 중」) and the status line how far
//! its first build has come. What was shown stays shown and every command it allows keeps
//! working; the presentation replaces it when the thread has built it, or a refusal answers.
//!
//! **Changes made from outside.** The thread builds what changed once the folder has been quiet
//! for [`typecore_session::QUIET`], one build at a time, the latest state winning, through the
//! session's fast path. The window keeps showing the build it holds until the next one lands,
//! then shows it and says so in the header (「변경 내용을 반영했습니다」) for
//! [`UPDATED_FOR`]. A build that fails keeps the one shown and says why in the status line.
//!
//! **Changes that wait** ([`Refresh`]): during a slide show or the presenter view, for a PPTX
//! file, and with 「변경 내용 자동 반영」 off, the thread holds the changes and the header offers
//! 「반영」, which takes them; a show that ends takes them too, unless the setting is off or the
//! presentation is a PPTX file.
//!
//! Bound: one thread for the presentation shown and one for a presentation being opened, which
//! a later open replaces; one snapshot shown.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::Context;
use slideglance_session::SlidesThread;
use slideglance_session::{Opening, SlidesEvent};
use typecore_l10n::{Args, Message};
use typecore_package::Unlocking;
use typecore_session::SourceState;
use typecore_session::{Event, OpenError, SessionThread};

use crate::App;
use crate::hooks::AppHooks;
use crate::recent::{RecentKind, presentation_name};
use crate::refusal::{OpenRefusal, Reading};
use crate::unlocking::UnlockingCore;
use crate::unlocking::{LockedFrom, path_name};
use typecore_app::jobs::wake_window;

use crate::{Viewer, keys, reason};
use slideglance_panels::SlidesShownOf;
use typecore_panels::shown::Shown;

/// How long the header says a change from outside was taken.
pub const UPDATED_FOR: Duration = Duration::from_secs(3);

/// How often the window reads the first build's progress while a presentation is opened.
const OPENING_POLL: Duration = Duration::from_millis(100);

/// A presentation being opened on its thread.
pub(crate) struct PendingOpen {
    pub thread: SessionThread<Message>,
    pub path: PathBuf,
    pub kind: RecentKind,
    /// What a PPTX file was opened with, so one that asks for its password waits for it.
    pub unlocking: Unlocking,
}

/// Why changes made from outside wait to be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshReason {
    /// A slide show or the presenter view runs.
    Show,
    /// The presentation is a PPTX file: it is imported again only when asked.
    Pptx,
    /// 「변경 내용 자동 반영」 is off.
    Manual,
}

/// What the window knows of the changes made from outside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refresh {
    /// Whether the thread holds the changes, as last told.
    pub held: bool,
    /// Whether a change waits to be applied.
    pub waiting: bool,
    /// When the last change was taken and shown, while the header says so.
    pub updated: Option<Instant>,
}

impl Viewer {
    /// Takes what the presentation's own jobs reported: hidden slides and ink this window asked
    /// for, whose builds are its own, and a file to ask the integrity question of again.
    pub(crate) fn slides_answered(&mut self, event: SlidesEvent) {
        match event {
            SlidesEvent::Hidden { result, .. } => {
                self.app.own_build = result.is_ok();
                self.hidden_answered(result);
            }
            SlidesEvent::Ink { result, .. } => {
                self.app.own_build = result.is_ok();
                self.ink_answered(result);
            }
            // The build that follows has the ink gone: this window's own, not a change from
            // outside.
            SlidesEvent::InkUnsaved { reason, .. } => {
                self.app.own_build = true;
                self.ink_unsaved(&reason);
            }
            SlidesEvent::InkSignatureDropped => self.ink_signature_dropped(),
            // The answer to the integrity question was for other bytes: asked again.
            SlidesEvent::Unverified { file, unlocking } => {
                self.app.integrity_again = Some((file, unlocking));
            }
        }
    }
}

impl App {
    /// Whether a presentation chosen is being opened on its thread.
    #[must_use]
    pub fn opening_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether a change made from outside waits to be applied.
    #[must_use]
    pub fn refresh_waiting(&self) -> bool {
        self.refresh.waiting
    }

    /// Whether the header says a change from outside was just taken.
    #[must_use]
    pub fn refresh_updated(&self) -> bool {
        self.refresh.updated.is_some()
    }

    /// Closes the header's notice that the last change was taken.
    pub fn close_refresh_updated(&mut self) {
        self.refresh.updated = None;
    }

    /// Takes the changes that wait: 「반영」 in the header.
    pub fn apply_refresh(&mut self) {
        if let Some(thread) = &self.thread {
            thread.apply();
        }
        self.refresh.waiting = false;
    }

    /// Starts opening `path` (`kind`) on a thread of its own; the window shows that it is
    /// being opened until the thread answers. Says whether the thread started.
    pub(crate) fn start_open(&mut self, opening: Opening, path: PathBuf, kind: RecentKind) -> bool {
        let fonts = self.opening.fonts.clone();
        let unlocking = match &opening {
            Opening::PptxUnlocked(_, _, unlocking) => unlocking.clone(),
            Opening::Folder(_) | Opening::Write(_) | Opening::Pptx(..) => Unlocking::default(),
        };
        let Ok(thread) = SessionThread::start(opening, fonts, reason::doc_error) else {
            return false;
        };
        self.reading = Some(Reading {
            name: presentation_name(&path, kind),
            kind,
            read: 0,
            total: 0,
            making: true,
            progress: None,
        });
        self.refusal = None;
        self.pending = Some(PendingOpen {
            thread,
            path,
            kind,
            unlocking,
        });
        self.pending_waking = false;
        true
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait FollowingCore: AppHooks {
    /// Why changes made from outside would wait now, `None` when they are taken as they come.
    #[must_use]
    fn refresh_reason(&self) -> Option<RefreshReason> {
        // A document opened from a file, not a folder, is imported again only when asked.
        let file = self.app().opened().is_some_and(|(_, kind)| !kind.folder);
        if file {
            Some(RefreshReason::Pptx)
        } else if self.holds_outside_changes() {
            Some(RefreshReason::Show)
        } else if !self.app_settings().auto_apply() {
            Some(RefreshReason::Manual)
        } else {
            None
        }
    }

    /// Takes what the threads reported since the last frame: a presentation opened or
    /// refused, a change built, a change that waits. Asks `ctx` for a frame while the header
    /// says a change was taken, and tells the thread whether to hold changes.
    fn follow_threads(&mut self, ctx: &Context, now: Instant) {
        self.take_opened(ctx);
        let hold = self.refresh_reason().is_some();
        let app = self.app_mut();
        let Some(thread) = &app.thread else {
            return;
        };
        if !app.waking {
            thread.set_waker(Arc::new(wake_window(ctx)));
            app.waking = true;
        }
        if hold != app.refresh.held {
            thread.hold(hold);
            app.refresh.held = hold;
            if !hold {
                app.refresh.waiting = false;
            }
        }
        let events = thread.events();
        for event in events {
            match event {
                Event::Built(snapshot) => {
                    // A folder or file back where it was gone from is followed again: the next
                    // time it goes, the bar says so again.
                    let gone = snapshot.source == SourceState::Gone;
                    // A PPTX file that could not be imported again keeps the slides imported
                    // last and says nothing on a bar: the app's log tells why.
                    let unreadable = snapshot.reimport.is_some();
                    if !gone {
                        self.app_mut().gone_closed = false;
                    }
                    self.before_rebuild();
                    let app = self.app_mut();
                    let language = app.l10n.language();
                    crate::adopt_snapshot(&mut app.shown, snapshot, language);
                    app.message = None;
                    let own = app.own_build;
                    self.document_rebuilt(own);
                    // Slides this window hid or showed and a variant it picked are no change
                    // from outside, and a folder or file gone is told by its own bar.
                    if !std::mem::take(&mut self.app_mut().own_build) && !gone {
                        self.app_mut().refresh.waiting = false;
                        if !unreadable {
                            self.app_mut().refresh.updated = Some(now);
                        }
                    }
                }
                Event::Product(product) => self.product_event(product),
                // A job this window asked: the build that follows is its own.
                Event::Done { result, .. } => self.app_mut().own_build = result.is_ok(),
                // A variant this window picked is no change from outside either.
                Event::Variant(_) => self.app_mut().own_build = true,
                Event::Waiting => self.app_mut().refresh.waiting = true,
                Event::Failed(e) => {
                    self.app_mut().message = Some(Message::new(
                        keys::VIEWER_WATCH_FAILED,
                        Args::new().message("reason", reason::session_error(&e)),
                    ));
                }
                // A thread reports its opening once, to the pending open.
                Event::Opened(_) => {}
            }
        }
        self.ask_integrity_again();
        if let Some(at) = self.app_mut().refresh.updated {
            let shown = now.duration_since(at);
            if shown >= UPDATED_FOR {
                self.app_mut().refresh.updated = None;
            } else {
                ctx.request_repaint_after(UPDATED_FOR - shown);
            }
        }
    }

    /// Takes the answer of the presentation being opened, if it came: shows it, or refuses it
    /// keeping what was shown.
    fn take_opened(&mut self, ctx: &Context) {
        let app = self.app_mut();
        let Some(pending) = &app.pending else {
            return;
        };
        if !app.pending_waking {
            pending.thread.set_waker(Arc::new(wake_window(ctx)));
            app.pending_waking = true;
        }
        if let Some(reading) = &mut app.reading {
            reading.progress = pending.thread.opening_state();
        }
        // The build's step and count are read from its progress, which wakes nobody: the
        // window looks again at this interval while the presentation is being opened.
        ctx.request_repaint_after(OPENING_POLL);
        let mut answer = None;
        for event in pending.thread.events() {
            if let Event::Opened(opened) = event {
                answer = Some(opened);
            }
        }
        let Some(opened) = answer else {
            return;
        };
        let Some(PendingOpen {
            thread,
            path,
            kind,
            unlocking,
        }) = self.app_mut().pending.take()
        else {
            return;
        };
        match opened {
            Ok(snapshot) => {
                let app = self.app_mut();
                app.gone_closed = false;
                app.session = None;
                let language = crate::render_language(app.l10n.language());
                app.shown = Some(Shown::new(snapshot, language));
                app.thread = Some(thread);
                self.document_opened();
                self.app_mut()
                    .tell_if_repaired(&unlocking, path_name(&path));
                self.app_mut().opened_from(path, kind);
            }
            Err(error) => {
                let name = presentation_name(&path, kind);
                match error {
                    OpenError::Doc(e) => {
                        self.refuse_package(&e, LockedFrom::Path { path, kind }, unlocking);
                    }
                    OpenError::Session(_) => {
                        self.app_mut()
                            .refuse(OpenRefusal::UnreadableFolder { name });
                    }
                }
            }
        }
    }
}

impl<H: AppHooks + ?Sized> FollowingCore for H {}
