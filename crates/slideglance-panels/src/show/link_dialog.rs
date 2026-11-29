//! The dialogs a link pressed in a show opens, for both apps' shows (viewer.md 「하이퍼링크와
//! 동작」, 「연결된 프레젠테이션」): the question before a file or another presentation opens, with
//! its whole resolved path; why a link is not followed (a program, a macro, an object's action, a
//! kind of file links do not open, another computer's file, nothing where it points); and why a
//! presentation a link plays could not be read or may not open over the shows already standing.
//! Each app shows them in its own dialog host and acts on the answer; this module holds what they
//! say and the mount table that decides which paths open without the question.
//!
//! Bound: a dialog holds the link's text and one path; the mount table is read at most once a
//! show and let go when it ends.

use std::path::{Path, PathBuf};

use egui::Ui;
use slideglance_look::widgets::{DialogButton, DialogKind, DialogSpec, Label, Tone};
use typecore_l10n::{Args, Localizer, Message, ScreenText};
use typecore_panels::link_target::{
    Mount, Refusal, SystemProbe, file_name, lexical, mounts, proven_local,
};

use super::link_target::slide_named;
use super::{LINKED_DEPTH, LinkRequest};
use crate::keys::{
    VIEWER_LINK_CANCEL, VIEWER_LINK_DEPTH, VIEWER_LINK_DEPTH_HINT, VIEWER_LINK_DEPTH_TITLE,
    VIEWER_LINK_FILE, VIEWER_LINK_FILE_TITLE, VIEWER_LINK_KIND, VIEWER_LINK_KIND_HINT,
    VIEWER_LINK_KIND_TITLE, VIEWER_LINK_MACRO, VIEWER_LINK_MACRO_HINT, VIEWER_LINK_MACRO_TITLE,
    VIEWER_LINK_MISSING, VIEWER_LINK_MISSING_TITLE, VIEWER_LINK_MISSING_WHERE, VIEWER_LINK_OK,
    VIEWER_LINK_OPEN, VIEWER_LINK_OPEN_HINT, VIEWER_LINK_PRESENTATION,
    VIEWER_LINK_PRESENTATION_SLIDE, VIEWER_LINK_PRESENTATION_TITLE, VIEWER_LINK_PROGRAM,
    VIEWER_LINK_PROGRAM_HINT, VIEWER_LINK_PROGRAM_TITLE, VIEWER_LINK_REMOTE,
    VIEWER_LINK_REMOTE_HINT, VIEWER_LINK_REMOTE_TITLE, VIEWER_LINK_UNREADABLE,
    VIEWER_LINK_UNREADABLE_TITLE, VIEWER_LINK_VERB, VIEWER_LINK_VERB_HINT, VIEWER_LINK_VERB_TITLE,
};

/// The dialog a pressed link shows.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkDialog {
    /// The question before a file or another presentation opens: its whole path, and the link
    /// as the deck states it. The file system is asked about the path only once the person
    /// confirms.
    Open {
        link: String,
        path: PathBuf,
        presentation: bool,
        slide: Option<u32>,
    },
    /// A program the link asks to run, which the viewer does not.
    Program(String),
    /// A macro the link asks to run, which the viewer does not.
    Macro(String),
    /// An embedded object's action the link asks to run, which the viewer does not.
    Verb,
    /// A file of a kind links do not open.
    Kind { name: String },
    /// A file on another computer, a network share or a device.
    Remote,
    /// Nothing where the link points.
    Missing { file: String, looked: PathBuf },
    /// A presentation a link plays that could not be read: its name and, when the import said,
    /// the sentence of its kind of failure.
    Unreadable {
        name: String,
        reason: Option<Message>,
    },
    /// A link pressed in the deepest linked show the viewer plays.
    Depth,
}

/// The dialog `request` shows once its target is checked: a file or presentation becomes the
/// question with its resolved path, or the reason it is not opened.
pub fn dialog_for(request: LinkRequest, base: Option<&Path>) -> LinkDialog {
    let (link, presentation, slide) = match request {
        LinkRequest::File { file } => (file, false, None),
        LinkRequest::Presentation { file, slide } => (file, true, slide),
        LinkRequest::Program(program) => return LinkDialog::Program(program),
        LinkRequest::Macro(name) => return LinkDialog::Macro(name),
        LinkRequest::Verb => return LinkDialog::Verb,
    };
    // A presentation named with a slide after `#` is that presentation at that slide.
    let (target, slide) = match slide_named(&link) {
        Some((file, named)) => (file.to_owned(), named.or(slide)),
        None => (link.clone(), slide),
    };
    match lexical(&target, base) {
        Ok(path) => LinkDialog::Open {
            link,
            path,
            presentation,
            slide,
        },
        Err(refusal) => refused(refusal, &link),
    }
}

/// The dialog that says why `link` is not opened.
pub fn refused(refusal: Refusal, link: &str) -> LinkDialog {
    match refusal {
        Refusal::Remote => LinkDialog::Remote,
        Refusal::Kind { name } => LinkDialog::Kind { name },
        Refusal::Missing { looked } => LinkDialog::Missing {
            file: file_name(link),
            looked,
        },
    }
}

/// The system's table of mounts as the show running read it: read at the first link press that
/// needs it and kept until the show ends, so a show asks the system for it once. `None` inside
/// when it could not be read: nothing is proven local then.
#[derive(Default)]
pub struct MountTable(Option<Option<Vec<Mount>>>);

impl MountTable {
    /// Whether `path` is proven to lie on this computer's own disks without reading anything of
    /// it on another mount (`typecore_panels::link_target::proven_local`).
    pub fn proves_local(&mut self, path: &Path) -> bool {
        let table = self.0.get_or_insert_with(|| mounts().ok());
        table
            .as_deref()
            .is_some_and(|table| proven_local(path, table, &SystemProbe).is_ok())
    }

    /// Lets the table go: the show ended.
    pub fn forget(&mut self) {
        self.0 = None;
    }

    /// Whether the table was read during this show.
    pub fn read(&self) -> bool {
        self.0.is_some()
    }
}

/// The title, width and buttons of the link dialog `dialog`, its primary button last.
pub fn link_spec(l10n: &Localizer, dialog: &LinkDialog) -> DialogSpec {
    let ok = || vec![DialogButton::primary(l10n.text(VIEWER_LINK_OK))];
    let (title, buttons) = match dialog {
        LinkDialog::Open { presentation, .. } => (
            if *presentation {
                VIEWER_LINK_PRESENTATION_TITLE
            } else {
                VIEWER_LINK_FILE_TITLE
            },
            vec![
                DialogButton::secondary(l10n.text(VIEWER_LINK_CANCEL)),
                DialogButton::primary(l10n.text(VIEWER_LINK_OPEN)),
            ],
        ),
        LinkDialog::Program(_) => (VIEWER_LINK_PROGRAM_TITLE, ok()),
        LinkDialog::Macro(_) => (VIEWER_LINK_MACRO_TITLE, ok()),
        LinkDialog::Verb => (VIEWER_LINK_VERB_TITLE, ok()),
        LinkDialog::Kind { .. } => (VIEWER_LINK_KIND_TITLE, ok()),
        LinkDialog::Remote => (VIEWER_LINK_REMOTE_TITLE, ok()),
        LinkDialog::Missing { .. } => (VIEWER_LINK_MISSING_TITLE, ok()),
        LinkDialog::Unreadable { .. } => (VIEWER_LINK_UNREADABLE_TITLE, ok()),
        LinkDialog::Depth => (VIEWER_LINK_DEPTH_TITLE, ok()),
    };
    DialogSpec {
        title: l10n.text(title),
        kind: DialogKind::Question,
        buttons,
    }
}

/// One paragraph of a link dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// The app's own text, the secondary hint when `true`.
    Text(ScreenText, bool),
    /// A path the deck's link resolves to, shown as written: it is the deck's, not the app's.
    Path(String),
}

/// Draws what the link dialog `dialog` says.
pub fn link_body_ui(ui: &mut Ui, l10n: &Localizer, dialog: &LinkDialog) {
    for line in link_body(l10n, dialog) {
        match line {
            Line::Text(text, hint) => {
                let label = Label::new(text).wrap();
                ui.add(if hint {
                    label.tone(Tone::Secondary)
                } else {
                    label
                });
            }
            Line::Path(path) => {
                ui.add(Label::written(path).wrap());
            }
        }
    }
}

/// What the link dialog `dialog` says, paragraph by paragraph.
pub fn link_body(l10n: &Localizer, dialog: &LinkDialog) -> Vec<Line> {
    let text = |message: Message| Line::Text(l10n.message(&message), false);
    let key = |key| Line::Text(l10n.text(key), false);
    let hint = |key| Line::Text(l10n.text(key), true);
    let named = |key, name: &str| text(Message::new(key, Args::new().text("name", name)));
    match dialog {
        LinkDialog::Open {
            path,
            presentation,
            slide,
            ..
        } => {
            let said = match (presentation, slide) {
                (false, _) => key(VIEWER_LINK_FILE),
                (true, None) => key(VIEWER_LINK_PRESENTATION),
                (true, Some(slide)) => text(Message::new(
                    VIEWER_LINK_PRESENTATION_SLIDE,
                    Args::new().number("number", f64::from(*slide)),
                )),
            };
            vec![
                said,
                Line::Path(path.display().to_string()),
                hint(VIEWER_LINK_OPEN_HINT),
            ]
        }
        LinkDialog::Program(program) => vec![
            named(VIEWER_LINK_PROGRAM, &file_name(program)),
            hint(VIEWER_LINK_PROGRAM_HINT),
        ],
        LinkDialog::Macro(name) => {
            vec![named(VIEWER_LINK_MACRO, name), hint(VIEWER_LINK_MACRO_HINT)]
        }
        LinkDialog::Verb => vec![key(VIEWER_LINK_VERB), hint(VIEWER_LINK_VERB_HINT)],
        LinkDialog::Kind { name } => {
            vec![named(VIEWER_LINK_KIND, name), hint(VIEWER_LINK_KIND_HINT)]
        }
        LinkDialog::Remote => vec![key(VIEWER_LINK_REMOTE), hint(VIEWER_LINK_REMOTE_HINT)],
        LinkDialog::Missing { file, looked } => vec![
            text(Message::new(
                VIEWER_LINK_MISSING,
                Args::new().text("file", file.as_str()),
            )),
            hint(VIEWER_LINK_MISSING_WHERE),
            Line::Path(looked.display().to_string()),
        ],
        LinkDialog::Unreadable { name, reason } => {
            let mut lines = vec![named(VIEWER_LINK_UNREADABLE, name)];
            if let Some(reason) = reason {
                lines.push(Line::Text(l10n.message(reason), true));
            }
            lines
        }
        LinkDialog::Depth => vec![
            text(Message::new(
                VIEWER_LINK_DEPTH,
                Args::new().number("count", LINKED_DEPTH as f64),
            )),
            hint(VIEWER_LINK_DEPTH_HINT),
        ],
    }
}
