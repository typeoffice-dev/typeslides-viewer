//! Links in the slide show and the reading view (viewer.md 「하이퍼링크와 동작」): over a link
//! the pointer is a pointing hand, and a press follows it. A slide jump, a custom show and the
//! last slide viewed move the show through the playback's show plan and the show's route; a
//! web address opens in the system's browser. A file or another presentation is checked first
//! (`crate::link_target`: a local document, picture, sound or video only) and opens only after
//! the person confirms its whole resolved path, in the system's app for it; a program, a macro
//! and an object's action are never run, and a dialog says what the link asked for. The areas a
//! press is tested against are the drawing's own (`slideglance_render::boxes::links`), read once
//! per drawing of the slide shown.

#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use egui::Context;
#[cfg(not(target_arch = "wasm32"))]
use egui::OpenUrl;
#[cfg(not(target_arch = "wasm32"))]
use egui::Ui;
use slideglance_canvas::DrawnSlide;
use slideglance_draw::{Link, Run, SlideJump};
use slideglance_l10n::{Args, Message};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_l10n::{Localizer, ScreenText};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_look::widgets::{DialogButton, DialogKind, DialogOutcome, DialogSpec, Label, Tone};
use slideglance_render::boxes::links::{LinkArea, link_areas};

use crate::frameless::{FrameEvent, LinkEvent};
#[cfg(not(target_arch = "wasm32"))]
use crate::hosts::ViewerDialog;
use crate::keys;
#[cfg(not(target_arch = "wasm32"))]
use crate::link_target::{Refusal, confirmed, lexical, unasked};
#[cfg(not(target_arch = "wasm32"))]
use crate::recent::RecentKind;
use crate::web_address::WebAddress;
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

/// What a pressed link asks the viewer for, beyond moving the show or opening a web page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LinkRequest {
    /// A file, the path as the deck states it.
    File { file: String },
    /// Another presentation, at slide `slide` when the link names one.
    Presentation { file: String, slide: Option<u32> },
    /// A program to run, which the viewer does not.
    Program(String),
    /// A macro to run, which the viewer does not.
    Macro(String),
    /// An embedded object's action, which the viewer does not run.
    Verb,
}

/// The dialog a pressed link shows.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LinkDialog {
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
}

/// What a press on a link asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Follow {
    /// A move through the show.
    Jump(SlideJump),
    /// A web page or a mail address, parsed and written out again, opened in the system's
    /// browser.
    Web(WebAddress),
    /// A request the viewer answers with a dialog.
    Ask(LinkRequest),
    /// Nothing: a link whose scheme runs code (`javascript:`) is never followed.
    Refused,
}

/// Opens the checked web address in a new tab. In a browser the tab gets no `window.opener` and
/// no referrer (`noopener,noreferrer`): eframe 0.37.0's own opener is `window.open(url,
/// "_blank")`, which passes neither, so a page a deck names could navigate the page that opened
/// it. Elsewhere the system opens it.
fn open_web(ctx: &Context, address: &WebAddress) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = ctx;
        let opened = web_sys::window().map(|window| {
            window.open_with_url_and_target_and_features(
                address.as_str(),
                "_blank",
                "noopener,noreferrer",
            )
        });
        if let Some(Err(e)) = opened {
            web_sys::console::warn_1(&e);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    ctx.open_url(OpenUrl::new_tab(address.as_str()));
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
                // An address that fails the check is not followed, and is no file either.
                WebAddress::parse_link(url).map_or(Follow::Refused, Follow::Web)
            } else {
                Follow::Ask(LinkRequest::File { file: url.clone() })
            }
        }
        Link::File(file) => Follow::Ask(LinkRequest::File { file: file.clone() }),
        Link::Presentation { path, slide } => Follow::Ask(LinkRequest::Presentation {
            file: path.clone(),
            slide: slide.map(|s| s.get()),
        }),
        Link::Run(Run::Program(program)) => Follow::Ask(LinkRequest::Program(program.clone())),
        Link::Run(Run::Macro(name)) => Follow::Ask(LinkRequest::Macro(name.clone())),
        Link::Run(Run::OleVerb(_)) => Follow::Ask(LinkRequest::Verb),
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

/// `text` with its `%XX` escapes decoded as UTF-8; an escape that is not one is kept as it is.
pub(crate) fn percent_decoded(text: &str) -> String {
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

/// The dialog `request` shows once its target is checked: a file or presentation becomes the
/// question with its resolved path, or the reason it is not opened.
#[cfg(not(target_arch = "wasm32"))]
fn dialog_for(request: LinkRequest, opened: Option<(&Path, RecentKind)>) -> LinkDialog {
    let (link, presentation, slide) = match request {
        LinkRequest::File { file } => (file, false, None),
        LinkRequest::Presentation { file, slide } => (file, true, slide),
        LinkRequest::Program(program) => return LinkDialog::Program(program),
        LinkRequest::Macro(name) => return LinkDialog::Macro(name),
        LinkRequest::Verb => return LinkDialog::Verb,
    };
    match lexical(&link, opened) {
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
#[cfg(not(target_arch = "wasm32"))]
fn refused(refusal: Refusal, link: &str) -> LinkDialog {
    match refusal {
        Refusal::Remote => LinkDialog::Remote,
        Refusal::Kind { name } => LinkDialog::Kind { name },
        Refusal::Missing { looked } => LinkDialog::Missing {
            file: file_name(link),
            looked,
        },
    }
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
        if self.frame.on {
            self.link_to_host(ctx, link);
            return;
        }
        match follow(link) {
            Follow::Jump(jump) => self.jump(jump),
            Follow::Web(address) => open_web(ctx, &address),
            Follow::Ask(request) => self.ask_link(request),
            Follow::Refused => {}
        }
    }

    /// A frameless viewer follows a link to a slide itself and tells the host about every other
    /// one, which the host opens or not; a link that runs code is followed by nobody.
    fn link_to_host(&mut self, ctx: &Context, link: &Link) {
        let event = match follow(link) {
            Follow::Jump(jump) => return self.jump(jump),
            Follow::Refused => return,
            Follow::Web(address) => {
                // With links "open" the embed opens a web address itself, as the framed viewer
                // does; the host is told either way.
                if self.frame.links_open {
                    open_web(ctx, &address);
                }
                LinkEvent {
                    kind: match address.as_str().starts_with("mailto:") {
                        true => "mail",
                        false => "url",
                    },
                    target: address.as_str().to_owned(),
                    slide: None,
                }
            }
            Follow::Ask(request) => match request {
                LinkRequest::File { file } => LinkEvent {
                    kind: "file",
                    target: file,
                    slide: None,
                },
                LinkRequest::Presentation { file, slide } => LinkEvent {
                    kind: "presentation",
                    target: file,
                    slide,
                },
                LinkRequest::Program(target) => LinkEvent {
                    kind: "program",
                    target,
                    slide: None,
                },
                LinkRequest::Macro(target) => LinkEvent {
                    kind: "macro",
                    target,
                    slide: None,
                },
                LinkRequest::Verb => LinkEvent {
                    kind: "verb",
                    target: String::new(),
                    slide: None,
                },
            },
        };
        self.frame.push(FrameEvent::Link(event));
    }

    /// Moves the show as `jump` asks, through the show's playback, which keeps its route.
    pub(crate) fn jump(&mut self, jump: SlideJump) {
        let (Some(session), Some(show)) = (&self.shown, &mut self.show) else {
            return;
        };
        let Some(built) = session.built() else {
            return;
        };
        show.playback.follow(&built.deck, jump, None);
        if let Some(i) = show.playback.slide() {
            self.deck_view.slide = i;
        }
    }

    /// Opens the dialog `request` calls for; in a browser, which opens no file and runs
    /// nothing, the status line says what the link asked for.
    fn ask_link(&mut self, request: LinkRequest) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let dialog = dialog_for(request, self.opened());
            match &dialog {
                // A kind PowerPoint opens without asking: the press is the confirmation.
                LinkDialog::Open {
                    path,
                    presentation: false,
                    ..
                } if unasked(path) => self.open_linked(&dialog),
                _ => self.hosts.dialogs.open(ViewerDialog::Link(dialog)),
            }
        }
        #[cfg(target_arch = "wasm32")]
        self.notify(web_notice(&request));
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

    /// Opens the file the question `dialog` asked about, or the file of a kind opened unasked
    /// whose link was pressed. Only now is the file system asked:
    /// the path is resolved and checked (`crate::link_target::confirmed`); a path that
    /// resolves to another file is asked about again with that file's path, and one that fails a
    /// check says why.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_linked(&mut self, dialog: &LinkDialog) {
        let LinkDialog::Open {
            link,
            path,
            presentation,
            slide,
        } = dialog
        else {
            return;
        };
        let target = match confirmed(path) {
            Ok(target) => target,
            Err(refusal) => {
                self.hosts
                    .dialogs
                    .open(ViewerDialog::Link(refused(refusal, link)));
                return;
            }
        };
        // A path that resolves to another file, or one asked about only because its kind is
        // opened unasked and whose target is of another kind, is asked about with its target.
        if &target != path || (unasked(path) && !unasked(&target)) {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Open {
                    link: link.clone(),
                    path: target,
                    presentation: *presentation,
                    slide: *slide,
                }));
            return;
        }
        let opened = self
            .links
            .host
            .as_ref()
            .is_some_and(|host| host.open(&target).is_ok());
        if !opened {
            self.hosts
                .dialogs
                .open(ViewerDialog::Link(LinkDialog::Missing {
                    file: file_name(link),
                    looked: target,
                }));
        }
    }
}

/// The title, width and buttons of the link dialog `dialog`, its primary button last.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn link_spec(l10n: &Localizer, dialog: &LinkDialog) -> DialogSpec {
    let ok = || vec![DialogButton::primary(l10n.text(keys::VIEWER_LINK_OK))];
    let (title, buttons) = match dialog {
        LinkDialog::Open { presentation, .. } => (
            if *presentation {
                keys::VIEWER_LINK_PRESENTATION_TITLE
            } else {
                keys::VIEWER_LINK_FILE_TITLE
            },
            vec![
                DialogButton::secondary(l10n.text(keys::VIEWER_LINK_CANCEL)),
                DialogButton::primary(l10n.text(keys::VIEWER_LINK_OPEN)),
            ],
        ),
        LinkDialog::Program(_) => (keys::VIEWER_LINK_PROGRAM_TITLE, ok()),
        LinkDialog::Macro(_) => (keys::VIEWER_LINK_MACRO_TITLE, ok()),
        LinkDialog::Verb => (keys::VIEWER_LINK_VERB_TITLE, ok()),
        LinkDialog::Kind { .. } => (keys::VIEWER_LINK_KIND_TITLE, ok()),
        LinkDialog::Remote => (keys::VIEWER_LINK_REMOTE_TITLE, ok()),
        LinkDialog::Missing { .. } => (keys::VIEWER_LINK_MISSING_TITLE, ok()),
    };
    DialogSpec {
        title: l10n.text(title),
        kind: DialogKind::Question,
        buttons,
    }
}

/// One paragraph of a link dialog.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Line {
    /// The app's own text, the secondary hint when `true`.
    Text(ScreenText, bool),
    /// A path the deck's link resolves to, shown as written: it is the deck's, not the app's.
    Path(String),
}

/// Draws what the link dialog `dialog` says.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn link_body_ui(ui: &mut Ui, l10n: &Localizer, dialog: &LinkDialog) {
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
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn link_body(l10n: &Localizer, dialog: &LinkDialog) -> Vec<Line> {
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
                (false, _) => key(keys::VIEWER_LINK_FILE),
                (true, None) => key(keys::VIEWER_LINK_PRESENTATION),
                (true, Some(slide)) => text(Message::new(
                    keys::VIEWER_LINK_PRESENTATION_SLIDE,
                    Args::new().number("number", f64::from(*slide)),
                )),
            };
            vec![
                said,
                Line::Path(path.display().to_string()),
                hint(keys::VIEWER_LINK_OPEN_HINT),
            ]
        }
        LinkDialog::Program(program) => vec![
            named(keys::VIEWER_LINK_PROGRAM, &file_name(program)),
            hint(keys::VIEWER_LINK_PROGRAM_HINT),
        ],
        LinkDialog::Macro(name) => vec![
            named(keys::VIEWER_LINK_MACRO, name),
            hint(keys::VIEWER_LINK_MACRO_HINT),
        ],
        LinkDialog::Verb => vec![
            key(keys::VIEWER_LINK_VERB),
            hint(keys::VIEWER_LINK_VERB_HINT),
        ],
        LinkDialog::Kind { name } => vec![
            named(keys::VIEWER_LINK_KIND, name),
            hint(keys::VIEWER_LINK_KIND_HINT),
        ],
        LinkDialog::Remote => vec![
            key(keys::VIEWER_LINK_REMOTE),
            hint(keys::VIEWER_LINK_REMOTE_HINT),
        ],
        LinkDialog::Missing { file, looked } => vec![
            text(Message::new(
                keys::VIEWER_LINK_MISSING,
                Args::new().text("file", file.as_str()),
            )),
            hint(keys::VIEWER_LINK_MISSING_WHERE),
            Line::Path(looked.display().to_string()),
        ],
    }
}

/// What the status line of a browser says for a link it cannot follow.
#[cfg(target_arch = "wasm32")]
fn web_notice(request: &LinkRequest) -> Message {
    match request {
        LinkRequest::File { file } | LinkRequest::Presentation { file, .. } => Message::new(
            keys::VIEWER_LINK_WEB_FILE,
            Args::new().text("file", file_name(file)),
        ),
        LinkRequest::Program(program) => Message::new(
            keys::VIEWER_LINK_PROGRAM,
            Args::new().text("name", file_name(program)),
        ),
        LinkRequest::Macro(name) => Message::new(
            keys::VIEWER_LINK_MACRO,
            Args::new().text("name", name.as_str()),
        ),
        LinkRequest::Verb => Message::new(keys::VIEWER_LINK_VERB, Args::new()),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::*;

    /// A frameless viewer tells the host every link that is not to a slide, as the address
    /// written out again or the name the deck states, and tells it nothing of a link that runs
    /// code.
    #[test]
    fn a_frameless_viewer_hands_the_host_the_links_it_does_not_follow() {
        let mut viewer = Viewer::default();
        viewer.set_frameless(true);
        let told = |viewer: &mut Viewer, link: Link| {
            viewer.link_to_host(&Context::default(), &link);
            viewer
                .take_events()
                .into_iter()
                .filter_map(|e| match e {
                    FrameEvent::Link(l) => Some((l.kind, l.target, l.slide)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            told(&mut viewer, Link::Url("HTTPS://Example.COM/A".to_owned())),
            vec![("url", "https://example.com/A".to_owned(), None)]
        );
        assert_eq!(
            told(&mut viewer, Link::Url("mailto:a@example.com".to_owned())),
            vec![("mail", "mailto:a@example.com".to_owned(), None)]
        );
        assert_eq!(
            told(&mut viewer, Link::File("budget.xlsx".to_owned())),
            vec![("file", "budget.xlsx".to_owned(), None)]
        );
        assert_eq!(
            told(
                &mut viewer,
                Link::Presentation {
                    path: "other.pptx".to_owned(),
                    slide: NonZeroU32::new(3),
                }
            ),
            vec![("presentation", "other.pptx".to_owned(), Some(3))]
        );
        assert_eq!(
            told(&mut viewer, Link::Run(Run::Macro("Module1.Go".to_owned()))),
            vec![("macro", "Module1.Go".to_owned(), None)]
        );
        assert!(told(&mut viewer, Link::Url("javascript:alert(1)".to_owned())).is_empty());
        assert!(
            told(
                &mut viewer,
                Link::Url("https://a.com@evil.example/".to_owned())
            )
            .is_empty()
        );
    }

    /// The addresses the platform is asked to open when `link` is pressed in a frameless show.
    fn opened(link: &Link, open: bool) -> Vec<String> {
        let mut viewer = Viewer::default();
        viewer.set_frameless(true);
        viewer.set_links_open(open);
        viewer.view = View::Show;
        let ctx = Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            viewer.follow_link(ui.ctx(), link);
        });
        // The textures a pass made are given up, as a window would after drawing them.
        out.textures_delta.clear();
        out.platform_output
            .commands
            .iter()
            .filter_map(|c| match c {
                egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            })
            .collect()
    }

    /// The addresses a deck can name that no mode may open: schemes that run code or read the
    /// disk, the same schemes in other cases or behind white space and line breaks, control and
    /// direction characters, user information, a mail address with more than a subject and a
    /// body, and an address past the length limit.
    fn hostile() -> Vec<String> {
        let mut all: Vec<String> = [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            " javascript:alert(1)",
            "\tjavascript:alert(1)",
            "\njavascript:alert(1)",
            "java\nscript:alert(1)",
            "java\tscript:alert(1)",
            "data:text/html,<script>1</script>",
            "DATA:text/html;base64,AAAA",
            "vbscript:msgbox(1)",
            "blob:https://a.com/3f2a",
            "file:///etc/passwd",
            "FILE:///etc/passwd",
            "about:blank",
            "chrome://settings",
            "ms-msdt:/id",
            "ftp://a.com/x",
            "//a.com/x",
            "https://a.com/\u{0}x",
            "https://a.com/\u{7}",
            "https://a.com/\u{85}x",
            "https://a.com/\u{202e}x",
            "https://a.com/\r\nHost: x",
            "https://a.com/\nx",
            "https://user:pw@a.com/x",
            "https://a.com@evil.example/",
            "https://a.com\\evil.example/",
            "mailto:a@b.com?bcc=x@y.com",
            "mailto:a@b.com?cc=x@y.com",
            "mailto:a@b.com?attach=/etc/passwd",
            "mailto:a@b.com?subject=x&bcc=y@z.com",
            "mailto:a@b.com\nbcc:x@y.com",
        ]
        .map(str::to_owned)
        .into();
        all.push(format!("https://a.com/{}", "a".repeat(3000)));
        all.push(format!("mailto:{}@b.com", "a".repeat(3000)));
        all
    }

    /// A viewer told to leave links to its host opens nothing, whatever a deck names.
    #[test]
    fn with_links_left_to_the_host_no_address_is_opened() {
        for url in hostile().into_iter().chain([
            "https://example.com/a".to_owned(),
            "HTTPS://Example.COM/A".to_owned(),
            "mailto:a@example.com?subject=Hi".to_owned(),
        ]) {
            assert!(opened(&Link::Url(url.clone()), false).is_empty(), "{url:?}");
        }
        for link in [
            Link::File("budget.xlsx".to_owned()),
            Link::Presentation {
                path: "other.pptx".to_owned(),
                slide: None,
            },
            Link::Run(Run::Program("cmd.exe".to_owned())),
            Link::Run(Run::Macro("Module1.Go".to_owned())),
            Link::Run(Run::OleVerb(0)),
        ] {
            assert!(opened(&link, false).is_empty(), "{link:?}");
        }
    }

    /// A viewer told to open links opens a web or mail address only written out again by the one
    /// check (`WebAddress`), and none of the hostile ones; a file, another presentation, a
    /// program, a macro and an object's action are never opened.
    #[test]
    fn with_links_opened_only_a_checked_web_or_mail_address_is_opened() {
        let opens = |url: &str| opened(&Link::Url(url.to_owned()), true);
        assert_eq!(
            opens("HtTpS://Example.COM/A"),
            vec!["https://example.com/A".to_owned()]
        );
        assert_eq!(
            opens("  http://example.com/x  "),
            vec!["http://example.com/x".to_owned()]
        );
        assert_eq!(
            opens("mailto:a@example.com?subject=Q3%20report&body=Hi"),
            vec!["mailto:a@example.com?subject=Q3%20report&body=Hi".to_owned()]
        );
        for url in hostile() {
            assert!(opens(&url).is_empty(), "{url:?}");
        }
        for link in [
            Link::File("budget.xlsx".to_owned()),
            Link::Url("budget.xlsx".to_owned()),
            Link::Presentation {
                path: "other.pptx".to_owned(),
                slide: None,
            },
            Link::Run(Run::Program("cmd.exe".to_owned())),
            Link::Run(Run::Macro("Module1.Go".to_owned())),
            Link::Run(Run::OleVerb(0)),
        ] {
            assert!(opened(&link, true).is_empty(), "{link:?}");
        }
    }

    /// A hyperlink that names a web or mail address is followed only as the address written out
    /// again; one that fails the check is not followed and is not taken for a file.
    #[test]
    fn a_web_link_is_followed_only_as_a_checked_address() {
        let followed = |url: &str| match follow(&Link::Url(url.to_owned())) {
            Follow::Web(a) => a.as_str().to_owned(),
            other => panic!("{url:?} is {other:?}"),
        };
        assert_eq!(followed("HTTPS://Example.COM/A"), "https://example.com/A");
        assert_eq!(
            followed("  https://example.com/x  "),
            "https://example.com/x"
        );
        assert_eq!(followed("https://a.com/x,\"y\""), "https://a.com/x,%22y%22");
        assert_eq!(
            followed("mailto:a@example.com?subject=Hi"),
            "mailto:a@example.com?subject=Hi"
        );
        for url in [
            "javascript:alert(1)",
            "https://user:pw@a.com/x",
            "https://a.com@evil.example/",
            "https://a.com/\u{7}",
            "https://a.com/\r\nHost: x",
            "https://a.com/\tx",
            "https://a.com/\\x",
            "https:///nohost",
            "https:a.com/x",
            "https://a%2ecom/x",
            "http://",
            "mailto:",
            "mailto://a.com/x",
            "mailto:a@b.com\nbcc:x@y.com",
            "mailto:\u{202e}a@b.com",
        ] {
            assert_eq!(
                follow(&Link::Url(url.to_owned())),
                Follow::Refused,
                "{url:?}"
            );
        }
        let long = format!("https://a.com/{}", "a".repeat(3000));
        assert_eq!(follow(&Link::Url(long)), Follow::Refused);
        // `file:` and `data:` are no web scheme: they are never handed to the browser.
        for url in [
            "file:///etc/passwd",
            "data:text/html,<script>1</script>",
            "ms-msdt:/id",
        ] {
            assert!(
                !matches!(follow(&Link::Url(url.to_owned())), Follow::Web(_)),
                "{url}"
            );
        }
    }

    #[test]
    fn a_link_is_followed_by_its_kind() {
        let next = Link::Slide(SlideJump::Next);
        assert_eq!(follow(&next), Follow::Jump(SlideJump::Next));
        let web = |url: &str| Follow::Web(WebAddress::parse_link(url).expect("an address"));
        assert_eq!(
            follow(&Link::Url("https://example.com".to_owned())),
            web("https://example.com")
        );
        assert_eq!(
            follow(&Link::Url("MAILTO:a@example.com".to_owned())),
            web("mailto:a@example.com")
        );
        // A hyperlink to a document on the disk is a file: it is checked and asked about.
        assert_eq!(
            follow(&Link::Url("report.docx".to_owned())),
            Follow::Ask(LinkRequest::File {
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
            Follow::Ask(LinkRequest::Presentation {
                file: "other.pptx".to_owned(),
                slide: Some(2)
            })
        );
        assert_eq!(
            follow(&Link::Run(Run::Program("/bin/sh".to_owned()))),
            Follow::Ask(LinkRequest::Program("/bin/sh".to_owned()))
        );
        assert_eq!(
            follow(&Link::Run(Run::Macro("M".to_owned()))),
            Follow::Ask(LinkRequest::Macro("M".to_owned()))
        );
        assert_eq!(
            follow(&Link::Run(Run::OleVerb(0))),
            Follow::Ask(LinkRequest::Verb)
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
    fn a_file_link_asks_with_its_whole_path_or_says_why_not() {
        let dir = std::env::temp_dir().join(format!("sg-links-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let dir = std::fs::canonicalize(&dir).expect("resolved");
        std::fs::write(dir.join("notes.txt"), "x").expect("written");
        std::fs::write(dir.join("plan.docm"), "x").expect("written");
        let opened = Some((dir.as_path(), RecentKind::Folder));
        let file = |f: &str| LinkRequest::File { file: f.to_owned() };
        assert_eq!(
            dialog_for(file("notes.txt"), opened),
            LinkDialog::Open {
                link: "notes.txt".to_owned(),
                path: dir.join("notes.txt"),
                presentation: false,
                slide: None,
            }
        );
        assert_eq!(
            dialog_for(file("plan.docm"), opened),
            LinkDialog::Kind {
                name: "plan.docm".to_owned()
            }
        );
        assert_eq!(
            dialog_for(file("//server/a.pdf"), opened),
            LinkDialog::Remote
        );
        // A missing file is found missing only once the person confirms: nothing before asks.
        let LinkDialog::Open { path, .. } = dialog_for(file("gone.pdf"), opened) else {
            panic!("a question");
        };
        assert!(matches!(confirmed(&path), Err(Refusal::Missing { .. })));
        std::fs::remove_dir_all(&dir).expect("removed");
    }
}
