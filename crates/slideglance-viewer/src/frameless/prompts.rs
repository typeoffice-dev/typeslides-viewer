//! The questions the viewer asks in a dialog, as events and answers: a frameless viewer draws
//! no dialog, so each one the viewer opens is announced once as a [`Prompt`], and the answer
//! comes through the same call that runs a command (`answer-password`, `answer-integrity`,
//! `answer-repair`, `answer-keep-ink`, `answer-fonts`, each also with `cancel`).

use egui::Context;

use super::CallError;
use super::args::CallArgs;
use crate::Viewer;
use crate::hosts::SlidesDialog;
use typecore_app::dispatch::DispatchCore;
use typecore_app::fonts_ui::FontChoice;
use typecore_app::fonts_ui::FontsUiCore;
use typecore_app::hosts::ViewerDialog;
use typecore_app::unlocking::UnlockingCore;

/// Which question the viewer asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    /// The package is encrypted with a password.
    Password,
    /// The package's integrity check is missing or fails: open it anyway?
    Integrity,
    /// The package is damaged: open it repaired?
    Repair,
    /// The show drew ink: keep it in the presentation?
    KeepInk,
    /// Font groups the presentation needs were not fetched: start without them, or fetch them?
    Fonts,
}

impl PromptKind {
    /// The kind's name in an event.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PromptKind::Password => "password",
            PromptKind::Integrity => "integrity",
            PromptKind::Repair => "repair",
            PromptKind::KeepInk => "keep-ink",
            PromptKind::Fonts => "fonts",
        }
    }
}

/// Why a password is asked for again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptReason {
    /// The password given did not open the package.
    WrongPassword,
}

impl PromptReason {
    /// The reason's code in an event.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            PromptReason::WrongPassword => "wrong-password",
        }
    }
}

/// A question to answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub kind: PromptKind,
    /// The file the question is about, as the viewer names it; `None` when it is about the
    /// show or the presentation open.
    pub file: Option<String>,
    /// For a password, which try this asks for, from 1.
    pub attempt: Option<u32>,
    /// Why the question is asked again.
    pub reason: Option<PromptReason>,
}

/// What a call by identifier means to the open question.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Reply {
    /// The password typed.
    Password(String),
    /// Open a package whose integrity check fails, or not.
    Integrity(bool),
    /// Open a damaged package repaired, or not.
    Repair(bool),
    /// Keep the show's ink in the presentation, or drop it.
    KeepInk(bool),
    /// Start without the font groups, or fetch them.
    Fonts(FontChoice),
    /// Dismiss the question as its 「취소」 does.
    Cancel,
}

/// The reply a call by identifier gives, or `None` when `id` is not a reply.
pub(super) fn parse(
    id: &str,
    args: &CallArgs,
) -> Option<Result<(Option<PromptKind>, Reply), CallError>> {
    let (kind, reply) = match id {
        "cancel" => (None, Ok(Reply::Cancel)),
        "answer-password" => (
            Some(PromptKind::Password),
            args.text(id, "password")
                .map(|p| Reply::Password(p.to_owned())),
        ),
        "answer-integrity" => (
            Some(PromptKind::Integrity),
            args.flag(id, "open").map(Reply::Integrity),
        ),
        "answer-repair" => (
            Some(PromptKind::Repair),
            args.flag(id, "repair").map(Reply::Repair),
        ),
        "answer-keep-ink" => (
            Some(PromptKind::KeepInk),
            args.flag(id, "keep").map(Reply::KeepInk),
        ),
        "answer-fonts" => (
            Some(PromptKind::Fonts),
            args.text(id, "choice").and_then(|c| match c {
                "start" => Ok(Reply::Fonts(FontChoice::Anyway)),
                "fetch" => Ok(Reply::Fonts(FontChoice::Fetch)),
                _ => Err(CallError::bad(id, "choice")),
            }),
        ),
        _ => return None,
    };
    Some(reply.map(|r| (kind, r)))
}

impl Viewer {
    /// The question the viewer's dialog asks now, as a [`Prompt`]; `None` when no dialog is
    /// open or the dialog is none of the questions.
    pub(super) fn open_prompt(&self) -> Option<Prompt> {
        let (kind, file) = match self.app.hosts().dialogs.current()? {
            ViewerDialog::Password(form) => (PromptKind::Password, Some(form.name.clone())),
            ViewerDialog::Unverified(name) => (PromptKind::Integrity, Some(name.clone())),
            ViewerDialog::Repair(name) => (PromptKind::Repair, Some(name.clone())),
            ViewerDialog::Product => match self.slides_dialog() {
                Some(SlidesDialog::KeepInk) => (PromptKind::KeepInk, None),
                _ => return None,
            },
            ViewerDialog::Fonts(_) => (PromptKind::Fonts, None),
            _ => return None,
        };
        let tries = self.slides.frameless.password_tries;
        let password = kind == PromptKind::Password;
        Some(Prompt {
            kind,
            file,
            attempt: password.then_some(tries + 1),
            reason: (password && tries > 0).then_some(PromptReason::WrongPassword),
        })
    }

    /// Gives `reply` to the question the viewer's dialog asks (`kind` names the question it is
    /// meant for; `None` for any), as the dialog's buttons do.
    ///
    /// # Errors
    ///
    /// [`CallError::NoPrompt`] when no dialog is open, or it asks another question than `kind`.
    pub(super) fn reply_to_prompt(
        &mut self,
        ctx: &Context,
        kind: Option<PromptKind>,
        reply: Reply,
    ) -> Result<(), CallError> {
        let asked = self.open_prompt().map(|p| p.kind);
        let Some(asked) = asked.filter(|asked| kind.is_none_or(|kind| kind == *asked)) else {
            return Err(CallError::NoPrompt(kind));
        };
        let Some(dialog) = self.app.hosts().dialogs.current().cloned() else {
            return Err(CallError::NoPrompt(kind));
        };
        // The dialog is closed first: the answer may open the next one.
        self.app.hosts_mut().dialogs.close();
        match (asked, reply) {
            (PromptKind::Password, Reply::Password(password)) => {
                self.slides.frameless.password_tries += 1;
                self.answer_password(Some(password));
            }
            (PromptKind::Password, Reply::Cancel) => self.answer_password(None),
            (PromptKind::Integrity, Reply::Integrity(open)) => self.answer_unverified(open),
            (PromptKind::Integrity, Reply::Cancel) => self.answer_unverified(false),
            (PromptKind::Repair, Reply::Repair(repair)) => self.answer_repair(repair),
            (PromptKind::Repair, Reply::Cancel) => self.answer_repair(false),
            (PromptKind::KeepInk, Reply::KeepInk(keep)) => self.answer_keep_ink(keep),
            (PromptKind::KeepInk, Reply::Cancel) => self.answer_keep_ink(false),
            (PromptKind::Fonts, Reply::Fonts(choice)) => {
                if let ViewerDialog::Fonts(id) = dialog
                    && let Some(after) = self.command_of(id)
                {
                    self.answer_fonts(ctx, after, choice);
                }
            }
            (PromptKind::Fonts, Reply::Cancel) => {}
            _ => {
                // Not this question's reply: the question stays asked.
                self.app.hosts_mut().dialogs.open(dialog);
                return Err(CallError::NoPrompt(kind));
            }
        }
        Ok(())
    }
}
