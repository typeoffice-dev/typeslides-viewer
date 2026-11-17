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
//! The same flow serves each way a package is opened: a file on the desktop, opened on a session
//! thread ([`Viewer::open_path`]), and a package read from memory, opened in place on the desktop
//! and in steps between frames in the browser ([`Viewer::open_bytes`]). The password reaches the
//! session only through the import; the session keeps it with the watched file, so the import
//! that follows a change on disk opens the file the same way. An edit never reads it.
//!
//! Bound: one package waiting for its password ([`Locked`]): a file's path, or the bytes of a
//! package read from memory, held while its dialog or its wrong-password bar is up, and released
//! when the dialog is answered or dismissed, when the bar is closed, and when another
//! presentation is chosen. The password typed is held by the dialog alone and is never printed
//! ([`PasswordForm`]'s `Debug`).

use std::fmt;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::SystemTime;

use egui::{Context, Grid, Key as EguiKey, Ui, Widget};
use slideglance_doc::DocError;
use slideglance_font::AppFonts;
use slideglance_l10n::{Args, Language, Localizer, Message};
use slideglance_look::Look;
use slideglance_look::tokens::dialog::QUESTION_WIDTH;
use slideglance_look::widgets::{
    DialogButton, DialogKind, DialogOutcome, DialogSpec, Label, MessageKind, TextField, Tone,
};
use slideglance_pptx::{
    CryptoError, PackageOrigin, PptxError, ReadLimits, RepairDate, RepairLanguage, Unlocking,
};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_session::Opening as OpenTarget;

#[cfg(not(target_arch = "wasm32"))]
use crate::READ_LIMITS;
use crate::hosts::ViewerDialog;
#[cfg(not(target_arch = "wasm32"))]
use crate::links::LinkDialog;
#[cfg(not(target_arch = "wasm32"))]
use crate::opening::local_civil;
#[cfg(not(target_arch = "wasm32"))]
use crate::recent::shown;
use crate::recent::{RecentKind, presentation_name};
use crate::refusal::OpenRefusal;
use crate::{Viewer, keys, reason};

/// The label column's width (mockup `.vw-dlgf`: 90).
const LABEL_WIDTH: f32 = 90.0;

/// The width of the password field: the question's width less its margins, the label column and
/// the gap after it (mockup `.vw-dlgf`: 10).
const FIELD_WIDTH: f32 = QUESTION_WIDTH - 32.0 - LABEL_WIDTH - 10.0;

/// Where a package waiting for its password is read from, so it can be opened again.
#[derive(Clone, Debug)]
pub(crate) enum LockedFrom {
    /// A file the desktop opens on a session thread.
    #[cfg(not(target_arch = "wasm32"))]
    Path { path: PathBuf, kind: RecentKind },
    /// A presentation a link in a show plays as a show of its own, from the slide `slide` (from
    /// 0) ([`crate::linked_show`]).
    #[cfg(not(target_arch = "wasm32"))]
    Linked { path: PathBuf, slide: usize },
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

/// A package that waits for its password, or for the answer to its integrity question.
#[derive(Clone, Debug)]
pub(crate) struct Locked {
    from: LockedFrom,
    /// The file's name as the dialog and the bar show it.
    name: String,
    /// What the last try was given: the password the integrity question opens it with again.
    unlocking: Unlocking,
}

/// The 「열기 암호」 dialog's values: the file it names and the password as typed.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PasswordForm {
    /// The file's name.
    pub name: String,
    /// The password as typed.
    pub password: String,
    /// Whether the field was given the keyboard when the dialog opened.
    focused: bool,
    /// Whether Return was pressed in the field, which opens the file as 「열기」 does.
    submitted: bool,
}

impl PasswordForm {
    fn new(name: String) -> Self {
        PasswordForm {
            name,
            password: String::new(),
            focused: false,
            submitted: false,
        }
    }
}

impl fmt::Debug for PasswordForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The password itself is never printed.
        f.debug_struct("PasswordForm")
            .field("name", &self.name)
            .field("password", &"<typed>")
            .field("submitted", &self.submitted)
            .finish()
    }
}

/// Today on the system's clock in the system's time zone, for the date a repair writes into the
/// date field of a master it makes again; `None` when the clock states none.
#[cfg(not(target_arch = "wasm32"))]
fn repair_today() -> Option<RepairDate> {
    let civil = local_civil(SystemTime::now())?;
    Some(RepairDate {
        year: i32::from(civil.year()),
        month: u8::try_from(civil.month()).ok()?,
        day: u8::try_from(civil.day()).ok()?,
    })
}

/// A browser build holds no system clock the viewer reads, so the date field of a master a repair
/// makes again is left empty.
#[cfg(target_arch = "wasm32")]
fn repair_today() -> Option<RepairDate> {
    None
}

/// The language a repair writes the text of the parts it makes again in: the UI language when
/// the repair holds text in it, English otherwise (the pseudo language).
fn repair_language(language: Language) -> RepairLanguage {
    RepairLanguage::from_tag(language.tag()).unwrap_or_default()
}

impl Viewer {
    /// Answers the open of the package `from` that `unlocking` did not open with `error`: asks
    /// for the password, says that the one given was wrong, asks whether to open a package whose
    /// integrity check fails, or refuses the package with the sentence of its failure. What was
    /// shown stays shown.
    pub(crate) fn refuse_package(
        &mut self,
        error: &DocError,
        from: LockedFrom,
        unlocking: Unlocking,
    ) {
        self.reading = None;
        let name = locked_name(&from);
        // A linked presentation that cannot be read is told by a link dialog over the show; the
        // presentation shown is not touched.
        #[cfg(not(target_arch = "wasm32"))]
        let linked = matches!(from, LockedFrom::Linked { .. });
        #[cfg(not(target_arch = "wasm32"))]
        if linked
            && !matches!(
                error,
                DocError::Read(
                    PptxError::Encrypted
                        | PptxError::Encryption(CryptoError::Integrity)
                        | PptxError::NeedsRepair(_)
                )
            )
        {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Unreadable {
                    name,
                    reason: Some(reason::doc_error(error)),
                }));
            return;
        }
        let locked = |unlocking| Locked {
            from,
            name: name.clone(),
            unlocking,
        };
        match error {
            DocError::Read(PptxError::Encrypted) => {
                self.frame.password_tries = 0;
                self.locked = Some(locked(Unlocking::default()));
                self.hosts
                    .dialogs
                    .open(ViewerDialog::Password(PasswordForm::new(name)));
            }
            DocError::Read(PptxError::Encryption(CryptoError::WrongPassword)) => {
                self.locked = Some(locked(Unlocking::default()));
                self.refuse(OpenRefusal::WrongPassword { name });
            }
            DocError::Read(PptxError::Encryption(CryptoError::Integrity)) => {
                self.locked = Some(locked(unlocking));
                self.hosts.dialogs.open(ViewerDialog::Unverified(name));
            }
            DocError::Read(PptxError::NeedsRepair(_)) => {
                self.locked = Some(locked(unlocking));
                self.hosts.dialogs.open(ViewerDialog::Repair(name));
            }
            _ => self.refuse(OpenRefusal::UnreadablePptx {
                reason: reason::doc_error(error),
            }),
        }
    }

    /// Asks the integrity question again of the PPTX file viewed when the import after a change
    /// on disk was refused for it: the answer given before was for the bytes the file had then.
    /// What is shown stays shown until 「예」 opens the file again. The question waits while
    /// another open or dialog is up.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn ask_integrity_again(&mut self) {
        if self.reading.is_some() || self.hosts.dialogs.current().is_some() {
            return;
        }
        let Some((path, unlocking)) = self.integrity_again.take() else {
            return;
        };
        let error = DocError::Read(PptxError::Encryption(CryptoError::Integrity));
        let from = LockedFrom::Path {
            path,
            kind: RecentKind::Pptx,
        };
        self.refuse_package(&error, from, unlocking);
    }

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
            let form = PasswordForm::new(locked.name.clone());
            self.hosts.dialogs.open(ViewerDialog::Password(form));
        }
    }

    /// Opens the package waiting for its password again with `unlocking`, which asks for the
    /// text a repair writes in the UI language.
    fn unlock_with(&mut self, mut unlocking: Unlocking) {
        let Some(locked) = self.locked.take() else {
            return;
        };
        unlocking.language = repair_language(self.language());
        unlocking.today = repair_today();
        match locked.from {
            #[cfg(not(target_arch = "wasm32"))]
            LockedFrom::Path { path, kind } => {
                let target = OpenTarget::PptxUnlocked(path.clone(), READ_LIMITS, unlocking);
                if !self.start_open(target, path.clone(), kind) {
                    // As `open_path` answers a thread that did not start.
                    self.refuse(OpenRefusal::UnreadableFolder {
                        name: presentation_name(&path, kind),
                    });
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            LockedFrom::Linked { path, slide } => {
                let slide = u32::try_from(slide).ok().map(|s| s.saturating_add(1));
                self.open_linked_show(path, slide, unlocking);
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
                    self.named = Some(presentation_name(Path::new(file), RecentKind::Pptx));
                }
            }
        }
    }

    /// Draws the 「열기 암호」 dialog or the integrity question while one is open, and acts on
    /// the answer.
    pub(crate) fn show_unlocking_dialogs(&mut self, ctx: &Context) {
        match self.hosts.dialogs.current() {
            Some(ViewerDialog::Password(_)) => self.show_password_dialog(ctx),
            Some(ViewerDialog::Unverified(_)) => self.show_unverified_dialog(ctx),
            Some(ViewerDialog::Repair(_)) => self.show_repair_dialog(ctx),
            _ => {}
        }
    }

    fn show_password_dialog(&mut self, ctx: &Context) {
        let (look, l10n) = (&self.look, &self.l10n);
        let outcome = self.hosts.dialogs.show(
            ctx,
            look,
            |_| password_spec(l10n),
            |dialog, ui| {
                if let ViewerDialog::Password(form) = dialog {
                    password_body(ui, look, l10n, form);
                }
            },
        );
        let password = match outcome {
            Some(DialogOutcome::Pressed(ViewerDialog::Password(form), 1)) => Some(form.password),
            Some(_) => None,
            None => match self.hosts.dialogs.current() {
                Some(ViewerDialog::Password(form)) if form.submitted => {
                    let password = form.password.clone();
                    self.hosts.dialogs.close();
                    Some(password)
                }
                _ => return,
            },
        };
        self.answer_password(password);
    }

    /// Acts on the answer to the 「열기 암호」 question: the password typed opens the package
    /// again, `None` (「취소」 or Esc) keeps what was shown.
    pub(crate) fn answer_password(&mut self, password: Option<String>) {
        match password {
            Some(password) => self.unlock_with(Unlocking::password(password)),
            None => {
                self.frame.password_tries = 0;
                self.locked = None;
            }
        }
    }

    fn show_unverified_dialog(&mut self, ctx: &Context) {
        let (look, l10n) = (&self.look, &self.l10n);
        let outcome = self.hosts.dialogs.show(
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
    pub(crate) fn answer_unverified(&mut self, open: bool) {
        if !open {
            self.locked = None;
            return;
        }
        let tried = self.locked.as_ref().map(|locked| locked.unlocking.clone());
        self.unlock_with(Unlocking {
            open_unverified: true,
            ..tried.unwrap_or_default()
        });
    }

    fn show_repair_dialog(&mut self, ctx: &Context) {
        let (look, l10n) = (&self.look, &self.l10n);
        let outcome = self.hosts.dialogs.show(
            ctx,
            look,
            |_| repair_spec(l10n),
            |dialog, ui| {
                if let ViewerDialog::Repair(name) = dialog {
                    repair_body(ui, l10n, name);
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
    pub(crate) fn answer_repair(&mut self, repair: bool) {
        if !repair {
            self.locked = None;
            return;
        }
        let tried = self.locked.as_ref().map(|locked| locked.unlocking.clone());
        self.unlock_with(Unlocking {
            repair: true,
            ..tried.unwrap_or_default()
        });
    }

    /// Says on a bar that the package named `name` was repaired as it opened, when the open
    /// `unlocking` answered the repair question.
    pub(crate) fn tell_if_repaired(&mut self, unlocking: &Unlocking, name: String) {
        if unlocking.repair {
            self.open_notice = Some((
                MessageKind::Info,
                Message::new(keys::VIEWER_REPAIR_DONE, Args::new().text("name", name)),
            ));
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
        None => presentation_name(path, RecentKind::Pptx),
    }
}

/// The title, width and buttons of 「열기 암호」.
pub(crate) fn password_spec(l10n: &Localizer) -> DialogSpec {
    DialogSpec {
        title: l10n.text(keys::VIEWER_PASSWORD_TITLE),
        kind: DialogKind::Question,
        buttons: vec![
            DialogButton::secondary(l10n.text(keys::VIEWER_PASSWORD_CANCEL)),
            DialogButton::primary(l10n.text(keys::VIEWER_PASSWORD_OPEN)),
        ],
    }
}

/// Draws what 「열기 암호」 asks: the sentence, the file's name and the masked password field,
/// which has the keyboard when the dialog opens and opens the file on Return.
pub(crate) fn password_body(ui: &mut Ui, look: &Look, l10n: &Localizer, form: &mut PasswordForm) {
    ui.add(Label::new(l10n.text(keys::VIEWER_PASSWORD_PROMPT)).wrap());
    Grid::new("slideglance-viewer-password-fields")
        .num_columns(2)
        .min_col_width(LABEL_WIDTH)
        .show(ui, |ui| {
            ui.add(Label::new(l10n.text(keys::VIEWER_PASSWORD_FILE_NAME)).tone(Tone::Secondary));
            ui.add(Label::written(form.name.as_str()));
            ui.end_row();
            ui.add(Label::new(l10n.text(keys::VIEWER_PASSWORD_FIELD)).tone(Tone::Secondary));
            let field = TextField::new(
                look,
                &mut form.password,
                l10n.text(keys::VIEWER_PASSWORD_FIELD),
                FIELD_WIDTH,
            )
            .masked()
            .ui(ui);
            if !form.focused {
                field.request_focus();
                form.focused = true;
            }
            if field.lost_focus() && ui.input(|i| i.key_pressed(EguiKey::Enter)) {
                form.submitted = true;
            }
            ui.end_row();
        });
}

/// The title, width and buttons of the question before a package whose integrity check fails.
pub(crate) fn unverified_spec(l10n: &Localizer) -> DialogSpec {
    DialogSpec {
        title: l10n.text(keys::VIEWER_UNVERIFIED_TITLE),
        kind: DialogKind::Question,
        buttons: vec![
            DialogButton::secondary(l10n.text(keys::VIEWER_UNVERIFIED_NO)),
            DialogButton::primary(l10n.text(keys::VIEWER_UNVERIFIED_YES)),
        ],
    }
}

/// Draws the integrity question's sentence.
pub(crate) fn unverified_body(ui: &mut Ui, l10n: &Localizer) {
    ui.add(Label::new(l10n.text(keys::VIEWER_UNVERIFIED_QUESTION)).wrap());
}

/// The title, width and buttons of the question before a damaged package is repaired.
pub(crate) fn repair_spec(l10n: &Localizer) -> DialogSpec {
    DialogSpec {
        title: l10n.text(keys::VIEWER_REPAIR_TITLE),
        kind: DialogKind::Question,
        buttons: vec![
            DialogButton::secondary(l10n.text(keys::VIEWER_REPAIR_CANCEL)),
            DialogButton::primary(l10n.text(keys::VIEWER_REPAIR_DO)),
        ],
    }
}

/// Draws the repair question's sentence, which names the file.
pub(crate) fn repair_body(ui: &mut Ui, l10n: &Localizer, name: &str) {
    ui.add(
        Label::new(l10n.message(&Message::new(
            keys::VIEWER_REPAIR_QUESTION,
            Args::new().text("name", name),
        )))
        .wrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repair_writes_its_text_in_the_ui_language() {
        assert_eq!(repair_language(Language::Korean), RepairLanguage::Korean);
        assert_eq!(repair_language(Language::English), RepairLanguage::English);
    }

    #[test]
    fn the_pseudo_language_repairs_in_english() {
        assert_eq!(repair_language(Language::Pseudo), RepairLanguage::English);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_repair_writes_the_date_of_the_system_clock() {
        let today = repair_today().expect("the system clock states a date");
        assert!(today.year >= 2026);
        assert!((1..=12).contains(&today.month));
        assert!((1..=31).contains(&today.day));
    }
}
