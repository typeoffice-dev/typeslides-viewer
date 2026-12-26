//! The links of the slide a show shows (viewer.md 「하이퍼링크와 동작」): over a link the pointer is
//! a pointing hand, a press follows it, and the pointer coming onto a link for the pointer
//! (`a:hlinkHover`, `a:hlinkMouseOver`) follows that one where it moves the show. A slide jump, a
//! custom show and the last slide viewed move the show through the playback's show plan and the
//! show's route; any other link is the app's ([`super::ShowAnswer::Link`]), and only a press
//! follows it: nothing outside the presentation opens because a pointer passed over a slide.
//! The areas are the drawing's own (`typeslides_render::boxes::links`), read once per drawing of
//! the slide shown.

use std::fmt;
use std::sync::{Arc, Weak};

#[cfg(not(target_arch = "wasm32"))]
use egui::OpenUrl;
use egui::{Context, Pos2};

use typecore_draw::{Jump, Link, NodeKey, Run};
use typeslides_canvas::DrawnSlide;
use typeslides_playback::Places;
use typeslides_render::boxes::links::{LinkArea, link_areas};

use typecore_panels::web_address::WebAddress;

/// The links of the slide shown, where the pointer was over them and the link pressed this frame.
///
/// Bound: the link areas of one drawing, released when the next slide's drawing replaces it;
/// the drawing itself is held weakly, so the canvas's cache still releases it.
#[derive(Clone, Default)]
pub struct Links {
    areas: Option<(Weak<DrawnSlide>, Vec<LinkArea>)>,
    pointer: Option<Pointer>,
    pressed: Option<Pressed>,
}

/// A link pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Pressed {
    pub link: Link,
    /// The element under the press, whose link's sound plays.
    pub on: Option<NodeKey>,
}

/// Where the pointer was in the last frame the show was drawn.
#[derive(Clone, Copy, Debug)]
struct Pointer {
    /// Its place in the window; `None` once it left the slide.
    at: Option<Pos2>,
    /// The slide shown under it, and the area with a link for the pointer it was over there.
    slide: usize,
    over: Option<usize>,
}

/// The links at a place of the slide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// What a press there follows.
    pub press: Option<Link>,
    /// The area whose link the pointer coming there follows, with that link.
    hover: Option<(usize, Link)>,
}

impl fmt::Debug for Links {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Links")
            .field("areas", &self.areas.as_ref().map(|(_, a)| a.len()))
            .field("pointer", &self.pointer)
            .field("pressed", &self.pressed)
            .finish()
    }
}

impl Links {
    /// Whether `drawn` draws a link, its areas read again when it is not the drawing they were
    /// read from.
    pub fn on(&mut self, drawn: &Arc<DrawnSlide>) -> bool {
        let same = self
            .areas
            .as_ref()
            .is_some_and(|(held, _)| Weak::ptr_eq(held, &Arc::downgrade(drawn)));
        if !same {
            let rendered = &drawn.rendered;
            let areas = link_areas(&rendered.list, rendered.faces.as_slice()).unwrap_or_default();
            self.areas = Some((Arc::downgrade(drawn), areas));
        }
        self.areas.as_ref().is_some_and(|(_, a)| !a.is_empty())
    }

    /// The links at the slide point `at`, where `places` says the slide's shapes stand. Of the
    /// areas that hold it the one drawn last answers. A press on one with a link for the pointer
    /// alone follows that link, unless the element it is drawn in has one for a press: a finger
    /// has no other way to it, and an address is opened by a press alone.
    pub fn at(&self, places: &Places, at: (f64, f64)) -> Found {
        let areas = self.areas.as_ref().map_or(&[][..], |(_, a)| a);
        let holds = |a: &LinkArea| {
            places
                .at_rest(&a.within, at)
                .is_some_and(|(x, y)| a.holds(x, y))
        };
        let last = |wanted: fn(&LinkArea) -> bool| {
            areas
                .iter()
                .enumerate()
                .rev()
                .find(|(_, a)| wanted(a) && holds(a))
        };
        let press = last(|a| a.link.is_some());
        let hover = last(|a| a.hover.is_some());
        let own = match (press, hover) {
            (Some((p, pressed)), Some((h, hovered))) => {
                p < h && !hovered.within.starts_with(&pressed.within)
            }
            (press, _) => press.is_none(),
        };
        Found {
            press: match own {
                true => hover.and_then(|(_, a)| a.hover.clone()),
                false => press.and_then(|(_, a)| a.link.clone()),
            },
            hover: hover.and_then(|(i, a)| Some((i, a.hover.clone()?))),
        }
    }

    /// The pointer stands at `at` of its window (`None` outside the slide), over `found` of the
    /// slide `slide`: the move of the show its coming there asks for.
    ///
    /// The pointer has to come onto the area from beside it on the same slide. One that a slide,
    /// an effect or the show's start brings under the pointer is not followed until the pointer
    /// has left it and come back, so slides whose links lead to each other come to rest on the
    /// first of them, the pointer at rest or on its way.
    pub fn pointer_on(&mut self, at: Option<Pos2>, slide: usize, found: &Found) -> Option<Jump> {
        let over = found.hover.as_ref().map(|(area, _)| *area);
        let last = self.pointer.replace(Pointer { at, slide, over })?;
        let moved = at.is_some() && last.at != at;
        if !moved || last.slide != slide || last.over == over {
            return None;
        }
        match follow(&found.hover.as_ref()?.1) {
            Follow::Jump(jump) => Some(jump),
            Follow::Web(_) | Follow::Ask(_) | Follow::Refused => None,
        }
    }

    /// Keeps `link` as pressed on the element `on` this frame.
    pub fn press(&mut self, link: Link, on: Option<NodeKey>) {
        self.pressed = Some(Pressed { link, on });
    }

    /// The link pressed this frame, taken.
    pub fn take_pressed(&mut self) -> Option<Pressed> {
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
