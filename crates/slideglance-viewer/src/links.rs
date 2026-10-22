//! Links in the slide show and the reading view (viewer.md 「하이퍼링크와 동작」): over a link
//! the pointer is a pointing hand, and a press follows it. A slide jump, a custom show and the
//! last slide viewed move the show through the playback's show plan and the show's route; a
//! web address opens in the system's browser. A file or another presentation opens only after
//! the person confirms it, in the system's app for it; a program, a macro and an object's
//! action are never run, and a dialog says what the link asked for. The areas a press is tested
//! against are the drawing's own (`slideglance_render::boxes::links`), read once per drawing of
//! the slide shown.

#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

#[cfg(not(target_arch = "wasm32"))]
use egui::Ui;
use egui::{Context, OpenUrl};
use slideglance_canvas::DrawnSlide;
use slideglance_draw::{Link, Run, SlideJump};
use slideglance_l10n::{Args, Message};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_l10n::{Localizer, ScreenText};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_look::widgets::{DialogButton, DialogKind, DialogOutcome, DialogSpec, Label, Tone};
use slideglance_playback::{Input, Position, ShowPlan};
use slideglance_render::boxes::links::{LinkArea, link_areas};

#[cfg(not(target_arch = "wasm32"))]
use crate::hosts::ViewerDialog;
use crate::keys;
#[cfg(not(target_arch = "wasm32"))]
use crate::recent::RecentKind;
use crate::{View, Viewer};

/// The schemes a link opens in the system's browser.
const WEB_SCHEMES: [&str; 3] = ["http:", "https:", "mailto:"];

/// What the system does for a link the person confirmed. The desktop app implements it.
#[cfg(not(target_arch = "wasm32"))]
pub trait LinkHost: Send + Sync {
    /// Opens `file` in the app the system gives its kind.
    ///
    /// # Errors
    ///
    /// The error of the system call that failed.
    fn open(&self, file: &Path) -> io::Result<()>;
}

/// The dialog a pressed link shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LinkDialog {
    /// The question before a file opens: the path as the deck states it.
    File { file: String },
    /// The question before another presentation opens, at slide `slide` when the link names one.
    Presentation { file: String, slide: Option<u32> },
    /// A program the link asks to run, which the viewer does not.
    Program(String),
    /// A macro the link asks to run, which the viewer does not.
    Macro(String),
    /// An embedded object's action the link asks to run, which the viewer does not.
    Verb,
    /// A file or presentation confirmed but not found where it was looked for.
    #[cfg(not(target_arch = "wasm32"))]
    Missing { file: String, looked: PathBuf },
}

/// What a press on a link asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Follow {
    /// A move through the show.
    Jump(SlideJump),
    /// A web page or a mail address, opened in the system's browser.
    Web(String),
    /// A dialog first.
    Ask(LinkDialog),
    /// Nothing: a link whose scheme runs code (`javascript:`) is never followed.
    Refused,
}

/// What a press on `link` asks for. A URL that names no web scheme is a file, as
/// PowerPoint opens a hyperlink to a document on the disk.
pub(crate) fn follow(link: &Link) -> Follow {
    if link.runs_code() {
        return Follow::Refused;
    }
    match link {
        Link::Slide(jump) => Follow::Jump(*jump),
        Link::Url(url) => {
            let lower = url.trim_start().to_ascii_lowercase();
            if WEB_SCHEMES.iter().any(|s| lower.starts_with(s)) {
                Follow::Web(url.clone())
            } else {
                Follow::Ask(LinkDialog::File { file: url.clone() })
            }
        }
        Link::File(file) => Follow::Ask(LinkDialog::File { file: file.clone() }),
        Link::Presentation { path, slide } => Follow::Ask(LinkDialog::Presentation {
            file: path.clone(),
            slide: slide.map(|s| s.get()),
        }),
        Link::Run(Run::Program(program)) => Follow::Ask(LinkDialog::Program(program.clone())),
        Link::Run(Run::Macro(name)) => Follow::Ask(LinkDialog::Macro(name.clone())),
        Link::Run(Run::OleVerb(_)) => Follow::Ask(LinkDialog::Verb),
    }
}

/// The name a dialog shows for the file `file` names: its last path segment, decoded.
pub(crate) fn file_name(file: &str) -> String {
    let decoded = percent_decoded(file.strip_prefix("file://").unwrap_or(file));
    decoded
        .rsplit(['/', '\\'])
        .find(|s| !s.is_empty())
        .unwrap_or(&decoded)
        .to_owned()
}

/// The name of the folder `path` is in, as a dialog names it.
#[cfg(not(target_arch = "wasm32"))]
fn folder_name(path: &Path) -> String {
    path.parent()
        .and_then(Path::file_name)
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// `text` with its `%XX` escapes decoded as UTF-8; an escape that is not one is kept as it is.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Where the file `file` names is, read from the presentation at `opened`: a `file:` URL and
/// an absolute path as they are, a relative path from the folder the PPTX file is in or from
/// the presentation folder.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn resolved(file: &str, opened: Option<(&Path, RecentKind)>) -> PathBuf {
    let path = PathBuf::from(percent_decoded(
        file.strip_prefix("file://").unwrap_or(file),
    ));
    if path.is_absolute() {
        return path;
    }
    let base = match opened {
        Some((deck, RecentKind::Pptx)) => deck.parent().map(Path::to_path_buf),
        Some((folder, RecentKind::Folder)) => Some(folder.to_path_buf()),
        None => None,
    };
    match base {
        Some(base) => base.join(path),
        None => path,
    }
}

/// The extensions of the files the systems run, or install, when they are opened: Windows'
/// programs, scripts and shortcuts, and macOS's applications, scripts, packages and workflows.
#[cfg(not(target_arch = "wasm32"))]
const RUN_EXTENSIONS: [&str; 17] = [
    "exe", "com", "bat", "cmd", "msi", "ps1", "vbs", "js", "wsf", "lnk", "scr", "app", "command",
    "tool", "pkg", "workflow", "sh",
];

/// Whether opening `path` in the system's app for it would run something: a folder (an
/// application bundle opens as the application), a file the system runs by its extension, or
/// a file marked executable.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn runs_when_opened(path: &Path) -> bool {
    if path.is_dir() {
        return true;
    }
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    if extension.is_some_and(|e| RUN_EXTENSIONS.contains(&e.as_str())) {
        return true;
    }
    executable(path)
}

#[cfg(all(unix, not(target_arch = "wasm32")))]
fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(all(not(unix), not(target_arch = "wasm32")))]
fn executable(_: &Path) -> bool {
    false
}

/// The links of the slide shown and the link pressed this frame.
///
/// Bound: the link areas of one drawing, released when the next slide's drawing replaces it;
/// the drawing itself is held weakly, so the canvas's cache still releases it.
#[derive(Default)]
pub(crate) struct Links {
    areas: Option<(Weak<DrawnSlide>, Vec<LinkArea>)>,
    pressed: Option<Link>,
    #[cfg(not(target_arch = "wasm32"))]
    host: Option<Arc<dyn LinkHost>>,
}

impl Links {
    /// The link at the slide point `(x, y)` of `drawn`, its areas read again when `drawn` is
    /// not the drawing they were read from.
    pub(crate) fn at(&mut self, drawn: &Arc<DrawnSlide>, x: f64, y: f64) -> Option<Link> {
        let same = self
            .areas
            .as_ref()
            .is_some_and(|(held, _)| Weak::ptr_eq(held, &Arc::downgrade(drawn)));
        if !same {
            let rendered = &drawn.rendered;
            let areas = link_areas(&rendered.list, rendered.faces.as_slice()).unwrap_or_default();
            self.areas = Some((Arc::downgrade(drawn), areas));
        }
        let (_, areas) = self.areas.as_ref()?;
        areas
            .iter()
            .rev()
            .find(|a| {
                let r = a.area;
                x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom()
            })
            .map(|a| a.link.clone())
    }

    /// Keeps `link` as pressed this frame.
    pub(crate) fn press(&mut self, link: Link) {
        self.pressed = Some(link);
    }

    /// The link pressed this frame, taken.
    pub(crate) fn take_pressed(&mut self) -> Option<Link> {
        self.pressed.take()
    }
}

/// The slide a show position stands on; `None` at the end.
fn slide_of(at: &Position) -> Option<usize> {
    match at {
        Position::Step { slide, .. } | Position::Transition { slide, .. } => Some(*slide),
        Position::End => None,
    }
}

impl Viewer {
    /// Sets what opens the files and presentations links name once the person confirms.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_link_host(&mut self, host: Arc<dyn LinkHost>) {
        self.links.host = Some(host);
    }

    /// Follows `link`, pressed in a show.
    pub(crate) fn follow_link(&mut self, ctx: &Context, link: &Link) {
        if !matches!(self.view, View::Show | View::Reading | View::Presenter) {
            return;
        }
        match follow(link) {
            Follow::Jump(jump) => self.jump(jump),
            Follow::Web(url) => ctx.open_url(OpenUrl::new_tab(url)),
            Follow::Ask(dialog) => self.ask_link(dialog),
            Follow::Refused => {}
        }
    }

    /// Moves the show as `jump` asks, through the show plan and the show's route.
    pub(crate) fn jump(&mut self, jump: SlideJump) {
        let Some(deck) = self.deck() else {
            return;
        };
        let plan = ShowPlan::new(deck);
        let Some(show) = self.show.as_mut() else {
            return;
        };
        let at = match show.at() {
            Some(slide) => Position::Step {
                slide,
                step: 0,
                t: 0,
                shown: 0,
            },
            None => Position::End,
        };
        let to = plan.next_routed(&at, show.route_mut(), Input::Jump(jump));
        self.step_routed(slide_of(&to));
    }

    /// Opens the dialog `dialog`; in a browser, which opens no file and runs nothing, the
    /// status line says what the link asked for.
    fn ask_link(&mut self, dialog: LinkDialog) {
        #[cfg(not(target_arch = "wasm32"))]
        self.hosts.dialogs.open(ViewerDialog::Link(dialog));
        #[cfg(target_arch = "wasm32")]
        self.notify(web_notice(&dialog));
    }

    /// Draws the link dialog while one is open, and acts on what the person did: 「열기」
    /// opens the file or presentation, every other button and Esc close the dialog.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn show_link_dialogs(&mut self, ctx: &Context) {
        let Some(ViewerDialog::Link(open)) = self.hosts.dialogs.current().cloned() else {
            return;
        };
        let (look, l10n) = (&self.look, &self.l10n);
        let outcome = self.hosts.dialogs.show(
            ctx,
            look,
            |_| link_spec(l10n, &open),
            |_, ui| link_body_ui(ui, l10n, &open),
        );
        if let Some(DialogOutcome::Pressed(ViewerDialog::Link(dialog), 1)) = outcome {
            self.open_linked(&dialog);
        }
    }

    /// Opens the file or presentation `dialog` asked about, or says it is not there.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_linked(&mut self, dialog: &LinkDialog) {
        let (LinkDialog::File { file } | LinkDialog::Presentation { file, .. }) = dialog else {
            return;
        };
        let path = resolved(file, self.opened());
        // A file the system would run when opened is a program: the viewer runs none.
        if runs_when_opened(&path) {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Program(file.clone())));
            return;
        }
        let opened = path.exists()
            && self
                .links
                .host
                .as_ref()
                .is_some_and(|host| host.open(&path).is_ok());
        if !opened {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Missing {
                    file: file_name(file),
                    looked: path,
                }));
        }
    }
}

/// The title, width and buttons of the link dialog `dialog`, its primary button last.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn link_spec(l10n: &Localizer, dialog: &LinkDialog) -> DialogSpec {
    let ok = || vec![DialogButton::primary(l10n.text(keys::VIEWER_LINK_OK))];
    let (title, buttons) = match dialog {
        LinkDialog::File { .. } => (
            keys::VIEWER_LINK_FILE_TITLE,
            vec![
                DialogButton::secondary(l10n.text(keys::VIEWER_LINK_CANCEL)),
                DialogButton::primary(l10n.text(keys::VIEWER_LINK_OPEN)),
            ],
        ),
        LinkDialog::Presentation { .. } => (
            keys::VIEWER_LINK_PRESENTATION_TITLE,
            vec![
                DialogButton::secondary(l10n.text(keys::VIEWER_LINK_CANCEL)),
                DialogButton::primary(l10n.text(keys::VIEWER_LINK_OPEN)),
            ],
        ),
        LinkDialog::Program(_) => (keys::VIEWER_LINK_PROGRAM_TITLE, ok()),
        LinkDialog::Macro(_) => (keys::VIEWER_LINK_MACRO_TITLE, ok()),
        LinkDialog::Verb => (keys::VIEWER_LINK_VERB_TITLE, ok()),
        LinkDialog::Missing { .. } => (keys::VIEWER_LINK_MISSING_TITLE, ok()),
    };
    DialogSpec {
        title: l10n.text(title),
        kind: DialogKind::Question,
        buttons,
    }
}

/// Draws what the link dialog `dialog` says.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn link_body_ui(ui: &mut Ui, l10n: &Localizer, dialog: &LinkDialog) {
    for (text, hint) in link_body(l10n, dialog) {
        let label = Label::new(text).wrap();
        ui.add(if hint {
            label.tone(Tone::Secondary)
        } else {
            label
        });
    }
}

/// What the link dialog `dialog` says: each paragraph and whether it is the secondary hint.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn link_body(l10n: &Localizer, dialog: &LinkDialog) -> Vec<(ScreenText, bool)> {
    let text = |message: Message| l10n.message(&message);
    let hint = |key| (l10n.text(key), true);
    match dialog {
        LinkDialog::File { file } => vec![
            (text(file_message(file)), false),
            hint(keys::VIEWER_LINK_OPEN_HINT),
        ],
        LinkDialog::Presentation { file, slide } => vec![
            (text(presentation_message(file, *slide)), false),
            hint(keys::VIEWER_LINK_OPEN_HINT),
        ],
        LinkDialog::Program(program) => vec![
            (
                text(Message::new(
                    keys::VIEWER_LINK_PROGRAM,
                    Args::new().text("name", file_name(program)),
                )),
                false,
            ),
            hint(keys::VIEWER_LINK_PROGRAM_HINT),
        ],
        LinkDialog::Macro(name) => vec![
            (
                text(Message::new(
                    keys::VIEWER_LINK_MACRO,
                    Args::new().text("name", name.as_str()),
                )),
                false,
            ),
            hint(keys::VIEWER_LINK_MACRO_HINT),
        ],
        LinkDialog::Verb => vec![
            (l10n.text(keys::VIEWER_LINK_VERB), false),
            hint(keys::VIEWER_LINK_VERB_HINT),
        ],
        LinkDialog::Missing { file, looked } => vec![
            (
                text(Message::new(
                    keys::VIEWER_LINK_MISSING,
                    Args::new().text("file", file.as_str()),
                )),
                false,
            ),
            (
                text(Message::new(
                    keys::VIEWER_LINK_MISSING_WHERE,
                    Args::new().text("folder", folder_name(looked)),
                )),
                true,
            ),
        ],
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn file_message(file: &str) -> Message {
    Message::new(
        keys::VIEWER_LINK_FILE,
        Args::new().text("file", file_name(file)),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn presentation_message(file: &str, slide: Option<u32>) -> Message {
    match slide {
        Some(slide) => Message::new(
            keys::VIEWER_LINK_PRESENTATION_SLIDE,
            Args::new()
                .text("file", file_name(file))
                .number("number", f64::from(slide)),
        ),
        None => Message::new(
            keys::VIEWER_LINK_PRESENTATION,
            Args::new().text("file", file_name(file)),
        ),
    }
}

/// What the status line of a browser says for a link it cannot follow.
#[cfg(target_arch = "wasm32")]
fn web_notice(dialog: &LinkDialog) -> Message {
    match dialog {
        LinkDialog::File { file } | LinkDialog::Presentation { file, .. } => Message::new(
            keys::VIEWER_LINK_WEB_FILE,
            Args::new().text("file", file_name(file)),
        ),
        LinkDialog::Program(program) => Message::new(
            keys::VIEWER_LINK_PROGRAM,
            Args::new().text("name", file_name(program)),
        ),
        LinkDialog::Macro(name) => Message::new(
            keys::VIEWER_LINK_MACRO,
            Args::new().text("name", name.as_str()),
        ),
        LinkDialog::Verb => Message::new(keys::VIEWER_LINK_VERB, Args::new()),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::*;

    #[test]
    fn a_link_is_followed_by_its_kind() {
        let next = Link::Slide(SlideJump::Next);
        assert_eq!(follow(&next), Follow::Jump(SlideJump::Next));
        assert_eq!(
            follow(&Link::Url("https://example.com".to_owned())),
            Follow::Web("https://example.com".to_owned())
        );
        assert_eq!(
            follow(&Link::Url("MAILTO:a@example.com".to_owned())),
            Follow::Web("MAILTO:a@example.com".to_owned())
        );
        // A hyperlink to a document on the disk is a file: it asks first.
        assert_eq!(
            follow(&Link::Url("report.docx".to_owned())),
            Follow::Ask(LinkDialog::File {
                file: "report.docx".to_owned()
            })
        );
        assert_eq!(
            follow(&Link::Url("javascript:alert(1)".to_owned())),
            Follow::Refused
        );
        assert_eq!(
            follow(&Link::Presentation {
                path: "other.pptx".to_owned(),
                slide: NonZeroU32::new(2)
            }),
            Follow::Ask(LinkDialog::Presentation {
                file: "other.pptx".to_owned(),
                slide: Some(2)
            })
        );
        assert_eq!(
            follow(&Link::Run(Run::Program("/bin/sh".to_owned()))),
            Follow::Ask(LinkDialog::Program("/bin/sh".to_owned()))
        );
        assert_eq!(
            follow(&Link::Run(Run::Macro("M".to_owned()))),
            Follow::Ask(LinkDialog::Macro("M".to_owned()))
        );
        assert_eq!(
            follow(&Link::Run(Run::OleVerb(0))),
            Follow::Ask(LinkDialog::Verb)
        );
    }

    #[test]
    fn a_file_is_named_by_its_last_segment_decoded() {
        assert_eq!(
            file_name("file:///Users/a/My%20Report.xlsx"),
            "My Report.xlsx"
        );
        assert_eq!(file_name("..\\data\\q3.xlsx"), "q3.xlsx");
        assert_eq!(file_name("plain.txt"), "plain.txt");
        assert_eq!(percent_decoded("100%"), "100%");
        assert_eq!(percent_decoded("%E2%80%9C"), "\u{201c}");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_file_the_system_would_run_is_never_opened() {
        let dir = std::env::temp_dir().join(format!("sg-links-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let text = dir.join("notes.txt");
        std::fs::write(&text, "x").expect("written");
        assert!(!runs_when_opened(&text));
        assert!(runs_when_opened(&dir.join("Setup.EXE")));
        assert!(runs_when_opened(&dir));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = dir.join("go");
            std::fs::write(&script, "#!/bin/sh").expect("written");
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
                .expect("marked");
            assert!(runs_when_opened(&script));
        }
        std::fs::remove_dir_all(&dir).expect("removed");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_relative_path_is_read_from_the_presentations_folder() {
        let deck = Path::new("/tmp/decks/q3.pptx");
        assert_eq!(
            resolved("data/q3.xlsx", Some((deck, RecentKind::Pptx))),
            PathBuf::from("/tmp/decks/data/q3.xlsx")
        );
        let folder = Path::new("/tmp/decks/q3");
        assert_eq!(
            resolved("q3.xlsx", Some((folder, RecentKind::Folder))),
            PathBuf::from("/tmp/decks/q3/q3.xlsx")
        );
        assert_eq!(
            resolved("file:///tmp/a%20b.txt", None),
            PathBuf::from("/tmp/a b.txt")
        );
    }
}
