//! The questions an open asks before a PPTX package it cannot read as it is, for both apps
//! (viewer.md 「열기」 암호로 보호된 PPTX, 복구): the 「열기 암호」 dialog, which names the file
//! and masks what is typed; the integrity question (「신뢰할 수 없는 파일」) after the right
//! password when the package's integrity check is missing or does not match; the repair question
//! (「프레젠테이션 복구」) before a damaged package is repaired; and the bars that say a password
//! was wrong or a package was repaired.
//!
//! Each app shows the questions in its own dialog host and reads the package again its own way
//! (a path on a session thread, bytes in memory, a linked presentation, an import into a deck
//! folder); what both share is here: which question an open's failure asks ([`Question::of`]),
//! what the package waiting for an answer holds ([`Locked`]), and what the next try is given
//! after each answer ([`Locked::answered`]): the password typed, the integrity check waived with
//! the same password, or the repair asked for with the same password, each with the text a
//! repair writes in the UI language and today's date.
//!
//! Bound: one package waits at a time in each app, holding where it is read from, its name and
//! the last try. The password typed is held by the dialog until it is answered and is never
//! printed ([`PasswordForm`]'s `Debug`).

use slideglance_doc::DeckError;
use std::fmt;

use egui::{Grid, Key as EguiKey, Ui, Widget, vec2};
use slideglance_l10n::{Args, Language, Localizer, Message};
use slideglance_look::Look;
use slideglance_look::tokens::dialog::QUESTION_WIDTH;
use slideglance_look::widgets::{DialogButton, DialogKind, DialogSpec, Label, TextField, Tone};
use slideglance_pptx::{PptxError, RepairLanguage};
use typecore_doc::DocError;
use typecore_package::CryptoError;
use typecore_package::{RepairDate, Unlocking};

use crate::keys::{
    VIEWER_PASSWORD_CANCEL, VIEWER_PASSWORD_FIELD, VIEWER_PASSWORD_FILE_NAME, VIEWER_PASSWORD_OPEN,
    VIEWER_PASSWORD_PROMPT, VIEWER_PASSWORD_TITLE, VIEWER_PASSWORD_WRONG, VIEWER_REPAIR_CANCEL,
    VIEWER_REPAIR_DO, VIEWER_REPAIR_DONE, VIEWER_REPAIR_QUESTION, VIEWER_REPAIR_TITLE,
    VIEWER_UNVERIFIED_NO, VIEWER_UNVERIFIED_QUESTION, VIEWER_UNVERIFIED_TITLE,
    VIEWER_UNVERIFIED_YES,
};
use crate::show::platform::system_date;

/// The label column's width (mockup `.vw-dlgf`: 90).
const LABEL_WIDTH: f32 = 90.0;

/// The gap after the label column and between the rows (mockup `.vw-dlgf`: gap 8 10).
const COLUMN_GAP: f32 = 10.0;
const ROW_GAP: f32 = 8.0;

/// The width of the password field: the question's width less its margins, the label column and
/// the gap after it.
const FIELD_WIDTH: f32 = QUESTION_WIDTH - 32.0 - LABEL_WIDTH - COLUMN_GAP;

/// What an open that did not read a package asks, by its failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// The package is encrypted and no password was given: 「열기 암호」.
    Password,
    /// The password given does not open it: the error bar with 「암호 다시 입력…」.
    WrongPassword,
    /// The right password opened it and its integrity check is missing or does not match:
    /// 「신뢰할 수 없는 파일」.
    Unverified,
    /// The package is damaged and can be repaired: 「프레젠테이션 복구」.
    Repair,
}

impl Question {
    /// The question an open refused with `error` asks; `None` when the package is refused as
    /// unreadable with the sentence of its failure.
    #[must_use]
    pub fn of(error: &DocError) -> Option<Self> {
        match error.product::<DeckError>()? {
            DeckError::Read(PptxError::Encrypted) => Some(Question::Password),
            DeckError::Read(PptxError::Encryption(CryptoError::WrongPassword)) => {
                Some(Question::WrongPassword)
            }
            DeckError::Read(PptxError::Encryption(CryptoError::Integrity)) => {
                Some(Question::Unverified)
            }
            DeckError::Read(PptxError::NeedsRepair(_)) => Some(Question::Repair),
            _ => None,
        }
    }
}

/// The answer a person gives to a question of [`Question`].
#[derive(Clone, PartialEq, Eq)]
pub enum Answer {
    /// The password typed in 「열기 암호」 (「열기」 or Return in the field).
    Password(String),
    /// 「예」 to the integrity question: open with the check waived.
    OpenUnverified,
    /// 「복구」 to the repair question: open repaired.
    Repair,
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The password itself is never printed.
        match self {
            Answer::Password(_) => f.write_str("Password(<typed>)"),
            Answer::OpenUnverified => f.write_str("OpenUnverified"),
            Answer::Repair => f.write_str("Repair"),
        }
    }
}

/// A package that waits for its password, or for the answer to its integrity or repair
/// question: where the app reads it from again (`F`), the name its dialog and bars show, and
/// what the last try was given.
#[derive(Clone, Debug)]
pub struct Locked<F> {
    from: F,
    name: String,
    /// What the last try was given: the password the integrity and repair questions open it
    /// with again.
    unlocking: Unlocking,
}

impl<F> Locked<F> {
    /// The package `from`, shown as `name`, that the try `unlocking` did not open and that now
    /// waits for the answer to `question`. A password question starts the next try afresh; the
    /// integrity and repair questions keep the password the try was given.
    #[must_use]
    pub fn new(from: F, name: String, question: Question, unlocking: Unlocking) -> Self {
        let unlocking = match question {
            Question::Password | Question::WrongPassword => Unlocking::default(),
            Question::Unverified | Question::Repair => unlocking,
        };
        Locked {
            from,
            name,
            unlocking,
        }
    }

    /// The name the package's dialog and bars show: its file's name, extension and all.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the app reads the package from again.
    #[must_use]
    pub fn from(&self) -> &F {
        &self.from
    }

    /// Where the package is read from again and what that try is given after `answer`, with
    /// the text a repair writes in `language` and today's date on the system's clock.
    #[must_use]
    pub fn answered(self, answer: Answer, language: Language) -> (F, Unlocking) {
        let mut unlocking = match answer {
            Answer::Password(password) => Unlocking::password(password),
            Answer::OpenUnverified => Unlocking {
                open_unverified: true,
                ..self.unlocking
            },
            Answer::Repair => Unlocking {
                repair: true,
                ..self.unlocking
            },
        };
        unlocking.language = repair_language(language);
        unlocking.today = repair_today();
        (self.from, unlocking)
    }
}

/// Today on the system's clock in the system's time zone, for the date a repair writes into the
/// date field of a master it makes again; `None` when the device states none (a browser build
/// reads no system clock, so the field is left empty).
#[must_use]
pub fn repair_today() -> Option<RepairDate> {
    let (year, month, day) = system_date()?;
    Some(RepairDate { year, month, day })
}

/// The language a repair writes the text of the parts it makes again in: the UI language when
/// the repair holds text in it, English otherwise (the pseudo language).
#[must_use]
pub fn repair_language(language: Language) -> RepairLanguage {
    RepairLanguage::from_tag(language.tag()).unwrap_or_default()
}

/// The 「열기 암호」 dialog's values: the file it names and the password as typed.
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordForm {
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
    /// The dialog for the file `name`, with an empty field that takes the keyboard when drawn.
    #[must_use]
    pub fn new(name: String) -> Self {
        PasswordForm {
            name,
            password: String::new(),
            focused: false,
            submitted: false,
        }
    }

    /// Whether Return was pressed in the field: the app answers as for 「열기」.
    #[must_use]
    pub fn submitted(&self) -> bool {
        self.submitted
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

/// The title, width and buttons of 「열기 암호」; 「열기」 is button 1.
#[must_use]
pub fn password_spec(l10n: &Localizer) -> DialogSpec {
    DialogSpec {
        title: l10n.text(VIEWER_PASSWORD_TITLE),
        kind: DialogKind::Question,
        buttons: vec![
            DialogButton::secondary(l10n.text(VIEWER_PASSWORD_CANCEL)),
            DialogButton::primary(l10n.text(VIEWER_PASSWORD_OPEN)),
        ],
    }
}

/// Draws what 「열기 암호」 asks: the sentence, the file's name and the masked password field,
/// which has the keyboard when the dialog opens and opens the file on Return.
pub fn password_body(ui: &mut Ui, look: &Look, l10n: &Localizer, form: &mut PasswordForm) {
    ui.add(Label::new(l10n.text(VIEWER_PASSWORD_PROMPT)).wrap());
    Grid::new("slideglance-viewer-password-fields")
        .num_columns(2)
        .min_col_width(LABEL_WIDTH)
        // A row is as high as what it holds: the file's name a line, the field its height.
        .min_row_height(0.0)
        .spacing(vec2(COLUMN_GAP, ROW_GAP))
        .show(ui, |ui| {
            ui.add(Label::new(l10n.text(VIEWER_PASSWORD_FILE_NAME)).tone(Tone::Secondary));
            ui.add(Label::written(form.name.as_str()));
            ui.end_row();
            ui.add(Label::new(l10n.text(VIEWER_PASSWORD_FIELD)).tone(Tone::Secondary));
            let field = TextField::new(
                look,
                &mut form.password,
                l10n.text(VIEWER_PASSWORD_FIELD),
                FIELD_WIDTH,
            )
            .dialog()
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

/// The title, width and buttons of the question before a package whose integrity check fails;
/// 「예」 is button 1.
#[must_use]
pub fn unverified_spec(l10n: &Localizer) -> DialogSpec {
    DialogSpec {
        title: l10n.text(VIEWER_UNVERIFIED_TITLE),
        kind: DialogKind::Question,
        buttons: vec![
            DialogButton::secondary(l10n.text(VIEWER_UNVERIFIED_NO)),
            DialogButton::primary(l10n.text(VIEWER_UNVERIFIED_YES)),
        ],
    }
}

/// Draws the integrity question's sentence.
pub fn unverified_body(ui: &mut Ui, l10n: &Localizer) {
    ui.add(Label::new(l10n.text(VIEWER_UNVERIFIED_QUESTION)).wrap());
}

/// The title, width and buttons of the question before a damaged package is repaired;
/// 「복구」 is button 1.
#[must_use]
pub fn repair_spec(l10n: &Localizer) -> DialogSpec {
    DialogSpec {
        title: l10n.text(VIEWER_REPAIR_TITLE),
        kind: DialogKind::Question,
        buttons: vec![
            DialogButton::secondary(l10n.text(VIEWER_REPAIR_CANCEL)),
            DialogButton::primary(l10n.text(VIEWER_REPAIR_DO)),
        ],
    }
}

/// Draws the repair question's sentence, which names the file.
pub fn repair_body(ui: &mut Ui, l10n: &Localizer, name: &str) {
    ui.add(
        Label::new(l10n.message(&Message::new(
            VIEWER_REPAIR_QUESTION,
            Args::new().text("name", name),
        )))
        .wrap(),
    );
}

/// The error bar's sentence when the password given does not open the file `name`; the bar
/// offers 「암호 다시 입력…」 ([`crate::keys::VIEWER_PASSWORD_RETRY`]).
#[must_use]
pub fn wrong_password(name: &str) -> Message {
    Message::new(VIEWER_PASSWORD_WRONG, Args::new().text("name", name))
}

/// The bar's sentence when the file `name` was repaired as it opened.
#[must_use]
pub fn repaired(name: &str) -> Message {
    Message::new(VIEWER_REPAIR_DONE, Args::new().text("name", name))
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

    #[test]
    fn a_repair_writes_the_date_of_the_system_clock() {
        let today = repair_today().expect("the system clock states a date");
        assert!(today.year >= 2026);
        assert!((1..=12).contains(&today.month));
        assert!((1..=31).contains(&today.day));
    }

    #[test]
    fn each_failure_asks_its_question() {
        let read = |e| Question::of(&DocError::from(DeckError::Read(e)));
        assert_eq!(read(PptxError::Encrypted), Some(Question::Password));
        assert_eq!(
            read(PptxError::Encryption(CryptoError::WrongPassword)),
            Some(Question::WrongPassword)
        );
        assert_eq!(
            read(PptxError::Encryption(CryptoError::Integrity)),
            Some(Question::Unverified)
        );
        assert_eq!(
            read(PptxError::NeedsRepair(Vec::new())),
            Some(Question::Repair)
        );
        assert_eq!(read(PptxError::OldFormat), None);
    }

    fn tried() -> Unlocking {
        Unlocking::password("secret")
    }

    #[test]
    fn the_password_answer_starts_afresh() {
        let locked = Locked::new("deck", "a.pptx".into(), Question::Password, tried());
        let (from, next) = locked.answered(Answer::Password("other".into()), Language::Korean);
        assert_eq!(from, "deck");
        assert_eq!(next.password.as_deref(), Some("other"));
        assert!(!next.open_unverified && !next.repair);
        assert_eq!(next.language, RepairLanguage::Korean);
    }

    #[test]
    fn a_wrong_password_forgets_the_password_tried() {
        let locked = Locked::new((), "a.pptx".into(), Question::WrongPassword, tried());
        let (_, next) = locked.answered(Answer::OpenUnverified, Language::English);
        assert_eq!(next.password, None);
    }

    #[test]
    fn the_integrity_answer_keeps_the_password_and_waives_the_check() {
        let locked = Locked::new((), "a.pptx".into(), Question::Unverified, tried());
        assert_eq!(locked.name(), "a.pptx");
        let (_, next) = locked.answered(Answer::OpenUnverified, Language::English);
        assert_eq!(next.password.as_deref(), Some("secret"));
        assert!(next.open_unverified && !next.repair);
    }

    #[test]
    fn the_repair_answer_keeps_the_password_and_repairs_in_the_ui_language() {
        let locked = Locked::new((), "a.pptx".into(), Question::Repair, tried());
        let (_, next) = locked.answered(Answer::Repair, Language::Korean);
        assert_eq!(next.password.as_deref(), Some("secret"));
        assert!(next.repair && !next.open_unverified);
        assert_eq!(next.language, RepairLanguage::Korean);
        assert!(next.today.is_some());
    }

    #[test]
    fn neither_value_prints_the_password() {
        let mut form = PasswordForm::new("a.pptx".into());
        form.password = "secret".into();
        assert!(!format!("{form:?}").contains("secret"));
        assert!(!format!("{:?}", Answer::Password("secret".into())).contains("secret"));
    }
}
