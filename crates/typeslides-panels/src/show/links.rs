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
use typeslides_playback::{At, DrawnParts, Places, SlideTimeline};
use typeslides_render::boxes::edit::{ElementGeometry, HitRule};
use typeslides_render::boxes::links::{LinkAreas, POINTS_TESTED};

use typecore_panels::web_address::WebAddress;

/// The links of the slide shown, where the pointer was over them and the link pressed this frame.
///
/// Bound: the link areas of one drawing, released when the next slide's drawing replaces it;
/// the drawing itself is held weakly, so the canvas's cache still releases it.
#[derive(Clone, Default)]
pub struct Links {
    areas: Option<(Weak<DrawnSlide>, LinkAreas)>,
    pointer: Option<Pointer>,
    pressed: Option<Pressed>,
}

/// A link for a press to follow.
#[derive(Clone, Debug, PartialEq)]
pub struct Pressed {
    pub link: Link,
    /// The element whose link it is, whose sound plays; `None` for a link of words.
    pub on: Option<NodeKey>,
}

/// Where the pointer was in the last frame the show was drawn.
#[derive(Clone, Copy, Debug)]
struct Pointer {
    /// Its place in the window; `None` once it left the slide.
    at: Option<Pos2>,
    /// The slide shown under it, and the area with a link for the pointer it was over there when
    /// it last moved or the slide came on.
    slide: usize,
    over: Option<usize>,
}

/// How far beside a line as it is drawn the line's link answers, in screen points whatever size the
/// slide has on the screen (measured in PowerPoint 16.114 with lines of 1 and 12 pt on pages of two
/// sizes).
const LINK_REACH: f64 = 8.0;

/// The slide a link is looked for on: where its shapes stand, and their outlines.
pub struct Ground<'a> {
    pub places: Places,
    pub elements: &'a [ElementGeometry],
    pub rule: HitRule,
}

/// The links at a place of the slide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// What a press there follows.
    pub press: Option<Pressed>,
    /// The area whose link the pointer coming there follows, with that link.
    hover: Option<(usize, Link)>,
}

impl<'a> Ground<'a> {
    /// The slide drawn as `drawn`, standing at `at` of its `timeline`, on a page `scale` screen
    /// points a slide px.
    pub fn of(drawn: &'a DrawnSlide, timeline: &SlideTimeline, at: &At, scale: f32) -> Self {
        let parts = DrawnParts {
            text: &drawn.rendered.text_ranges,
            graphic: &drawn.rendered.graphic_parts,
        };
        Ground {
            places: timeline.places(parts, at),
            elements: &drawn.rendered.elements,
            rule: HitRule {
                tolerance: match scale > 0.0 {
                    true => LINK_REACH / f64::from(scale),
                    false => 0.0,
                },
                // The inside of an outline is the shape's, whether it paints there or not.
                unfilled_inside: true,
                templates: false,
            },
        }
    }
}

impl fmt::Debug for Links {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Links")
            .field("areas", &self.areas.as_ref().map(|(_, a)| a.areas.len()))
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
            let faces = rendered.faces.as_slice();
            let areas = LinkAreas::of(&rendered.list, faces, &rendered.elements);
            self.areas = Some((Arc::downgrade(drawn), areas.unwrap_or_default()));
        }
        self.areas
            .as_ref()
            .is_some_and(|(_, a)| !a.areas.is_empty())
    }

    /// Of the elements `keys` of the drawing given last ([`Self::on`]), in the order of their
    /// keys, the one drawn last that the slide point `at` of `ground` is on.
    pub fn topmost<'k>(
        &self,
        ground: &Ground<'_>,
        keys: impl Iterator<Item = &'k str>,
        at: (f64, f64),
    ) -> Option<&'k str> {
        let elements = &self.areas.as_ref()?.1.elements;
        let mut way = ground.places.way_from(at);
        let mut left = POINTS_TESTED;
        keys.filter(|key| {
            way.to(key)
                .and_then(|at| {
                    elements.on_element(ground.elements, key, at, &ground.rule, &mut left)
                })
                .unwrap_or(false)
        })
        .max_by_key(|key| elements.place(ground.elements, key))
    }

    /// The links at the slide point `at` of `ground`: of those that answer there the one drawn
    /// last. A press (by a finger where `finger`) on an element with a link for the pointer alone
    /// follows that link where it leaves the show, which only a press may do. A move of the show
    /// for the pointer is not followed by a press of the mouse, as in PowerPoint 16.114 (measured:
    /// the press goes on to the next step), and is by a finger, which has no other way to it.
    /// On words with a link of either kind the links of their shape do not answer: the pointer
    /// coming onto words with a link for a press alone moves nothing, and a press on words with a
    /// link for the pointer alone goes on to the next step (measured there too).
    pub fn at(&self, ground: &Ground<'_>, at: (f64, f64), finger: bool) -> Found {
        let Some((_, areas)) = &self.areas else {
            return Found::default();
        };
        let points = areas.points(at, |key, at| ground.places.back(key, at));
        let (mut press, mut hover) = (None, None);
        let mut answering = areas.answering(ground.elements, &ground.rule, at, &points);
        while (press.is_none() || hover.is_none())
            && let Some((i, area)) = answering.next()
        {
            let first = press.is_none() && hover.is_none();
            press = press.or(area.link.as_ref().map(|link| (i, link)));
            hover = hover.or(area.hover.as_ref().map(|link| (i, link)));
            if first && area.words {
                break;
            }
        }
        let own = match (press, hover) {
            (Some((p, _)), Some((h, _))) => p < h && !areas.is_within(h, p),
            (press, _) => press.is_none(),
        };
        let pressable = |link: &Link| finger || !matches!(follow(link), Follow::Jump(_));
        let pressed = |(i, link): (usize, &Link)| {
            let area = &areas.areas[i];
            let on = area.on.filter(|_| !area.words);
            Pressed {
                link: link.clone(),
                on: on.map(|on| areas.holders[on].key.clone()),
            }
        };
        Found {
            press: match own {
                true => hover.map(pressed).filter(|p| pressable(&p.link)),
                false => press.map(pressed),
            },
            hover: hover.map(|(i, link)| (i, link.clone())),
        }
    }

    /// The pointer stands at `at` of its window (`None` outside the slide), over `found` of the
    /// slide `slide`: the move of the show its coming there asks for.
    ///
    /// The pointer has to come onto the area on the slide it stands on. A link a slide or the
    /// show's start brings under the pointer is not followed until the pointer has left it and
    /// come back, so slides whose links lead to each other come to rest on the first of them, the
    /// pointer at rest or on its way. What an effect brings under the pointer at rest is followed
    /// by the pointer's next move, which finds it there for the first time.
    pub fn pointer_on(&mut self, at: Option<Pos2>, slide: usize, found: &Found) -> Option<Jump> {
        if self.pointer.is_some_and(|p| p.slide == slide && p.at == at) {
            return None;
        }
        let over = found.hover.as_ref().map(|(area, _)| *area);
        let last = self.pointer.replace(Pointer { at, slide, over })?;
        if last.slide != slide || last.over == over {
            return None;
        }
        match follow(&found.hover.as_ref()?.1) {
            Follow::Jump(jump) => Some(jump),
            Follow::Web(_) | Follow::Ask(_) | Follow::Refused => None,
        }
    }

    /// Keeps `link` as pressed this frame.
    pub fn press(&mut self, link: Pressed) {
        self.pressed = Some(link);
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
                Follow::Ask(LinkRequest::File {
                    file: url.as_str().to_owned(),
                })
            }
        }
        Link::File(file) => Follow::Ask(LinkRequest::File {
            file: file.as_str().to_owned(),
        }),
        Link::Document { path, part } => Follow::Ask(LinkRequest::Presentation {
            file: path.as_str().to_owned(),
            slide: part.map(|s| s.get()),
        }),
        Link::Run(Run::Program(program)) => {
            Follow::Ask(LinkRequest::Program(program.as_str().to_owned()))
        }
        Link::Run(Run::Macro(name)) => Follow::Ask(LinkRequest::Macro(name.to_string())),
        Link::Run(Run::OleVerb(_)) => Follow::Ask(LinkRequest::Verb),
    }
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
