//! The links of the slide a show shows (viewer.md 「하이퍼링크와 동작」): over a link the pointer is
//! a pointing hand, and a press follows it. A slide jump, a custom show and the last slide viewed
//! move the show through the playback's show plan and the show's route; any other link is the
//! app's ([`super::ShowAnswer::Link`]). The areas a press is tested against are the drawing's
//! own (`slideglance_render::boxes::links`), read once per drawing of the slide shown.

use std::fmt;
use std::sync::{Arc, Weak};

use egui::Context;
#[cfg(not(target_arch = "wasm32"))]
use egui::OpenUrl;

use slideglance_canvas::DrawnSlide;
use slideglance_draw::{Jump, Link, Run};
use slideglance_render::boxes::links::{LinkArea, link_areas};

use typecore_panels::web_address::WebAddress;

/// The links of the slide shown and the link pressed this frame.
///
/// Bound: the link areas of one drawing, released when the next slide's drawing replaces it;
/// the drawing itself is held weakly, so the canvas's cache still releases it.
#[derive(Clone, Default)]
pub struct Links {
    areas: Option<(Weak<DrawnSlide>, Vec<LinkArea>)>,
    pressed: Option<Link>,
}

impl fmt::Debug for Links {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Links")
            .field("areas", &self.areas.as_ref().map(|(_, a)| a.len()))
            .field("pressed", &self.pressed)
            .finish()
    }
}

impl Links {
    /// The link at the slide point `(x, y)` of `drawn`, its areas read again when `drawn` is
    /// not the drawing they were read from.
    pub fn at(&mut self, drawn: &Arc<DrawnSlide>, x: f64, y: f64) -> Option<Link> {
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
    pub fn press(&mut self, link: Link) {
        self.pressed = Some(link);
    }

    /// The link pressed this frame, taken.
    pub fn take_pressed(&mut self) -> Option<Link> {
        self.pressed.take()
    }
}

/// The schemes a link opens in the system's browser.
const WEB_SCHEMES: [&str; 3] = ["http:", "https:", "mailto:"];

/// What a pressed link asks the app for, beyond moving the show or opening a web page.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkRequest {
    /// A file, the path as the deck states it.
    File { file: String },
    /// Another presentation, at slide `slide` when the link names one.
    Presentation { file: String, slide: Option<u32> },
    /// A program to run, which no app runs.
    Program(String),
    /// A macro to run, which no app runs.
    Macro(String),
    /// An embedded object's action, which no app runs.
    Verb,
}

/// What a press on a link asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Follow {
    /// A move through the show.
    Jump(Jump),
    /// A web page or a mail address, parsed and written out again, opened in the system's
    /// browser.
    Web(WebAddress),
    /// A request the app answers with a dialog.
    Ask(LinkRequest),
    /// Nothing: a link whose scheme runs code (`javascript:`) is never followed, and a named
    /// place is no target in a presentation, which holds none.
    Refused,
}

/// Opens the checked web address in a new tab. In a browser the tab gets no `window.opener` and
/// no referrer (`noopener,noreferrer`): eframe 0.37.0's own opener is `window.open(url,
/// "_blank")`, which passes neither, so a page a deck names could navigate the page that opened
/// it. Elsewhere the system opens it.
pub fn open_web(ctx: &Context, address: &WebAddress) {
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
pub fn follow(link: &Link) -> Follow {
    if link.runs_code() {
        return Follow::Refused;
    }
    match link {
        Link::Internal(jump) => Follow::Jump(*jump),
        Link::Anchor(_) => Follow::Refused,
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
        Link::Document { path, part } => Follow::Ask(LinkRequest::Presentation {
            file: path.clone(),
            slide: part.map(|s| s.get()),
        }),
        Link::Run(Run::Program(program)) => Follow::Ask(LinkRequest::Program(program.clone())),
        Link::Run(Run::Macro(name)) => Follow::Ask(LinkRequest::Macro(name.clone())),
        Link::Run(Run::OleVerb(_)) => Follow::Ask(LinkRequest::Verb),
    }
}
