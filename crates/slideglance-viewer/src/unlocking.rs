//! Opening a PPTX package encrypted with a password (viewer.md 「열기」 암호로 보호된 PPTX).
//!
//! An open that meets a package encrypted with a password asks for it in the 「열기 암호」
//! dialog, which names the file and masks what is typed; 「열기」 (or Return in the field) opens
//! it again with the password, 「취소」 (or Esc) keeps what was shown. A password that does not
//! open it is answered with an error bar (「암호가 올바르지 않아 …」) whose 「암호 다시 입력…」
//! asks again; the presentation shown stays shown, as every refusal leaves it. A package whose
//! integrity check is missing or does not match after the right password asks whether to open it
//! anyway (「신뢰할 수 없는 파일」): 「예」 opens it with the same password and the check
//! waived, 「아니요」 keeps what was shown. That answer is for the bytes the file had: when the
//! file changes on disk and fails the check again, the question is asked again and the file
//! shown stays shown until 「예」. An encryption reading does not implement, or damaged
//! encryption streams, are refused as every unreadable PPTX is, with the sentence of their kind.
//!
//! A damaged package asks the same way before it is repaired (viewer.md 「열기」 복구): the
//! 「프레젠테이션 복구」 question names the file, 「복구」 opens it again with the repair
//! answered (and the password it was given, if any), 「취소」 or Esc keeps what was shown. A
//! package opened so says on a bar that it was repaired.
//!
//! The questions, the state of the package that waits for an answer and what each answer opens
//! it with are the shared panels' ([`typecore_panels::unlocking`]), which the editor asks as
//! well; this module reads the package again the viewer's ways. The same flow serves each way a package is opened: a file on the desktop, opened on a session
//! thread ([`App::open_path`]), and a package read from memory, opened in place on the desktop
//! and in steps between frames in the browser ([`Viewer::open_bytes`]). The password reaches the
//! session only through the import; the session keeps it with the watched file, so the import
//! that follows a change on disk opens the file the same way. An edit never reads it.
//!
//! Bound: one package waiting for its password ([`Locked`]): a file's path, or the bytes of a
//! package read from memory, held while its dialog or its wrong-password bar is up, and released
//! when the dialog is answered or dismissed, when the bar is closed, and when another
//! presentation is chosen. The password typed is held by the dialog alone and is never printed
//! ([`PasswordForm`]'s `Debug`).

use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;

use egui::Context;
use slideglance_font::AppFonts;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::PPTX;
use typecore_doc::DocError;
use typecore_look::widgets::{DialogOutcome, MessageKind};
use typecore_package::Question;
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_panels::unlocking::{
    Answer, Locked as Waiting, PasswordForm, password_body, password_spec, repair_body,
    repair_spec, repaired, unverified_body, unverified_spec,
};

use crate::App;
use crate::hooks::AppHooks;
use crate::hosts::ViewerDialog;
use crate::reason;
#[cfg(not(target_arch = "wasm32"))]
use crate::recent::RecentKind;
use crate::recent::presentation_name;
#[cfg(not(target_arch = "wasm32"))]
use crate::recent::shown;
use crate::refusal::RefusalCore;
use crate::refusal::{OpenRefusal, SlidesRefusal};

/// Where a package waiting for its password is read from, so it can be opened again.
#[derive(Clone, Debug)]
pub(crate) enum LockedFrom {
    /// A file the desktop opens on a session thread.
    #[cfg(not(target_arch = "wasm32"))]
    Path { path: PathBuf, kind: RecentKind },
    /// A document the product opens from a link in the one shown, at its page `page` (from 0)
    /// ([`AppHooks::open_linked`]).
    #[cfg(not(target_arch = "wasm32"))]
    Linked { path: PathBuf, page: usize },
    /// A package read from memory, with what its open was given: the read limits, the app font
    /// set and the file name a locator names it by.
    Memory {
        origin: PackageOrigin,
        limits: ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        package: Option<String>,
        /// The slide to show first ([`Viewer::open_bytes_from`]).
        start: Option<usize>,
    },
}

/// A package that waits for its password, or for the answer to its integrity or repair
/// question.
pub(crate) type Locked = Waiting<LockedFrom>;

impl App {
    /// Forgets the package waiting for its password and closes its dialog: another presentation
    /// was chosen.
    pub(crate) fn forget_locked(&mut self) {
        self.locked = None;
        if matches!(
            self.hosts.dialogs.current(),
            Some(ViewerDialog::Password(_) | ViewerDialog::Unverified(_) | ViewerDialog::Repair(_))
        ) {
            self.hosts.dialogs.close();
        }
    }

    /// Asks for the password of the package whose password was wrong again: 「암호 다시
    /// 입력…」 on its bar.
    pub(crate) fn ask_password_again(&mut self) {
        self.refusal = None;
        if let Some(locked) = &self.locked {
            let form = PasswordForm::new(locked.name().to_owned());
            self.hosts.dialogs.open(ViewerDialog::Password(form));
        }
    }

    /// Says on a bar that the package named `name` was repaired as it opened, when the open
    /// `unlocking` answered the repair question.
    pub(crate) fn tell_if_repaired(&mut self, unlocking: &Unlocking, name: String) {
        if unlocking.repair {
            self.open_notice = Some((MessageKind::Info, repaired(&name)));
        }
    }
}

/// The name a package waiting for its password is shown by: its file's name, extension and all.
fn locked_name(from: &LockedFrom) -> String {
    match from {
        #[cfg(not(target_arch = "wasm32"))]
        LockedFrom::Path { path, .. } | LockedFrom::Linked { path, .. } => path_name(path),
        LockedFrom::Memory { package, .. } => package.clone().unwrap_or_default(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn path_name(path: &Path) -> String {
    match path.file_name() {
        Some(name) => shown(name),
        None => presentation_name(path, PPTX),
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub(crate) trait UnlockingCore: AppHooks {
    /// Answers the open of the package `from` that `unlocking` did not open with `error`: asks
    /// for the password, says that the one given was wrong, asks whether to open a package whose
    /// integrity check fails, or refuses the package with the sentence of its failure. What was
    /// shown stays shown.
    fn refuse_package(&mut self, error: &DocError, from: LockedFrom, unlocking: Unlocking) {
        self.app_mut().reading = None;
        let name = locked_name(&from);
        let question = error.question();
        // A linked presentation that cannot be read is told by a link dialog over the show; the
        // presentation shown is not touched. A wrong password is such a failure there.
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(from, LockedFrom::Linked { .. })
            && !matches!(
                question,
                Some(Question::Password | Question::Unverified | Question::Repair)
            )
        {
            self.linked_refused(name, error);
            return;
        }
        let Some(question) = question else {
            self.app_mut()
                .refuse(OpenRefusal::from(SlidesRefusal::UnreadablePptx {
                    reason: reason::doc_error(error),
                }));
            return;
        };
        self.ask_question(from, name, question, unlocking);
    }

    /// Asks `question` of the package `from` named `name`, which waits with `unlocking` for the
    /// answer, or refuses it when the password given was wrong.
    fn ask_question(
        &mut self,
        from: LockedFrom,
        name: String,
        question: Question,
        unlocking: Unlocking,
    ) {
        self.app_mut().locked = Some(Locked::new(from, name.clone(), question, unlocking));
        match question {
            Question::Password => {
                self.app_mut().frame.password_tries = 0;
                self.app_mut()
                    .hosts
                    .dialogs
                    .open(ViewerDialog::Password(PasswordForm::new(name)));
            }
            Question::WrongPassword => self.app_mut().refuse(OpenRefusal::WrongPassword { name }),
            Question::Unverified => self
                .app_mut()
                .hosts
                .dialogs
                .open(ViewerDialog::Unverified(name)),
            Question::Repair => self
                .app_mut()
                .hosts
                .dialogs
                .open(ViewerDialog::Repair(name)),
        }
    }

    /// Asks the integrity question again of the PPTX file viewed when the import after a change
    /// on disk was refused for it: the answer given before was for the bytes the file had then.
    /// What is shown stays shown until 「예」 opens the file again. The question waits while
    /// another open or dialog is up.
    #[cfg(not(target_arch = "wasm32"))]
    fn ask_integrity_again(&mut self) {
        if self.app_mut().reading.is_some() || self.app_mut().hosts.dialogs.current().is_some() {
            return;
        }
        let Some((path, unlocking)) = self.app_mut().integrity_again.take() else {
            return;
        };
        self.app_mut().reading = None;
        let kind = self.file_kind();
        let from = LockedFrom::Path { path, kind };
        let name = locked_name(&from);
        self.ask_question(from, name, Question::Unverified, unlocking);
    }

    /// Opens the package waiting for its password again with what `answer` gives it, and the
    /// text a repair writes in the UI language.
    fn unlock_with(&mut self, answer: Answer) {
        let Some(locked) = self.app_mut().locked.take() else {
            return;
        };
        let (from, unlocking) = locked.answered(answer, self.app_mut().language());
        match from {
            #[cfg(not(target_arch = "wasm32"))]
            LockedFrom::Path { path, kind } => {
                let fonts = self.app().opening.fonts.clone();
                let opener = self.path_opener(path.clone(), kind, Some(unlocking.clone()), fonts);
                if !self
                    .app_mut()
                    .start_open(opener, path.clone(), kind, unlocking)
                {
                    // As `open_path` answers a thread that did not start.
                    self.app_mut().refuse(OpenRefusal::UnreadableFolder {
                        name: presentation_name(&path, kind),
                    });
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            LockedFrom::Linked { path, page } => {
                let page = u32::try_from(page).ok().map(|p| p.saturating_add(1));
                self.open_linked(path, page, unlocking);
            }
            LockedFrom::Memory {
                origin,
                limits,
                fonts,
                package,
                start,
            } => {
                let opened = self.open_pptx_unlocked(
                    origin,
                    &limits,
                    fonts,
                    package.as_deref(),
                    start,
                    unlocking,
                );
                if opened && let Some(file) = &package {
                    let kind = self.file_kind();
                    self.app_mut().named = Some(presentation_name(Path::new(file), kind));
                }
            }
        }
    }

    /// Draws the 「열기 암호」 dialog or the integrity question while one is open, and acts on
    /// the answer.
    fn show_unlocking_dialogs(&mut self, ctx: &Context) {
        match self.app_mut().hosts.dialogs.current() {
            Some(ViewerDialog::Password(_)) => self.show_password_dialog(ctx),
            Some(ViewerDialog::Unverified(_)) => self.show_unverified_dialog(ctx),
            Some(ViewerDialog::Repair(_)) => self.show_repair_dialog(ctx),
            _ => {}
        }
    }

    fn show_password_dialog(&mut self, ctx: &Context) {
        let texts = self.unlocking_texts();
        let app = self.app_mut();
        let (look, l10n) = (&app.look, &app.l10n);
        let outcome = app.hosts.dialogs.show(
            ctx,
            look,
            |_| password_spec(l10n),
            |dialog, ui| {
                if let ViewerDialog::Password(form) = dialog {
                    password_body(ui, look, l10n, texts, form);
                }
            },
        );
        let password = match outcome {
            Some(DialogOutcome::Pressed(ViewerDialog::Password(form), 1)) => Some(form.password),
            Some(_) => None,
            None => match self.app_mut().hosts.dialogs.current() {
                Some(ViewerDialog::Password(form)) if form.submitted() => {
                    let password = form.password.clone();
                    self.app_mut().hosts.dialogs.close();
                    Some(password)
                }
                _ => return,
            },
        };
        self.answer_password(password);
    }

    /// Acts on the answer to the 「열기 암호」 question: the password typed opens the package
    /// again, `None` (「취소」 or Esc) keeps what was shown.
    fn answer_password(&mut self, password: Option<String>) {
        match password {
            Some(password) => self.unlock_with(Answer::Password(password)),
            None => {
                self.app_mut().frame.password_tries = 0;
                self.app_mut().locked = None;
            }
        }
    }

    fn show_unverified_dialog(&mut self, ctx: &Context) {
        let app = self.app_mut();
        let (look, l10n) = (&app.look, &app.l10n);
        let outcome = app.hosts.dialogs.show(
            ctx,
            look,
            |_| unverified_spec(l10n),
            |_, ui| unverified_body(ui, l10n),
        );
        match outcome {
            Some(DialogOutcome::Pressed(_, 1)) => self.answer_unverified(true),
            Some(_) => self.answer_unverified(false),
            None => {}
        }
    }

    /// Acts on the answer to the integrity question: `true` (「예」) opens the package with the
    /// check waived, `false` keeps what was shown.
    fn answer_unverified(&mut self, open: bool) {
        match open {
            true => self.unlock_with(Answer::OpenUnverified),
            false => self.app_mut().locked = None,
        }
    }

    fn show_repair_dialog(&mut self, ctx: &Context) {
        let texts = self.unlocking_texts();
        let app = self.app_mut();
        let (look, l10n) = (&app.look, &app.l10n);
        let outcome = app.hosts.dialogs.show(
            ctx,
            look,
            |_| repair_spec(l10n, texts),
            |dialog, ui| {
                if let ViewerDialog::Repair(name) = dialog {
                    repair_body(ui, l10n, texts, name);
                }
            },
        );
        match outcome {
            Some(DialogOutcome::Pressed(_, 1)) => self.answer_repair(true),
            Some(_) => self.answer_repair(false),
            None => {}
        }
    }

    /// Acts on the answer to the repair question: `true` (「복구」) opens the package repaired,
    /// `false` keeps what was shown.
    fn answer_repair(&mut self, repair: bool) {
        match repair {
            true => self.unlock_with(Answer::Repair),
            false => self.app_mut().locked = None,
        }
    }
}

impl<H: AppHooks + ?Sized> UnlockingCore for H {}
