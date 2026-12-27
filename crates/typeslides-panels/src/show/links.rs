//! The links of the slide a show shows (viewer.md 「하이퍼링크와 동작」): over a link the pointer is
//! a pointing hand, a press follows it, and the pointer coming onto a link for the pointer
//! (`a:hlinkHover`, `a:hlinkMouseOver`) follows that one where it moves the show. A slide jump, a
//! custom show and the last slide viewed move the show through the playback's show plan and the
//! show's route; any other link is the app's ([`super::ShowAnswer::Link`]), and only a press
//! follows it: nothing outside the presentation opens because a pointer passed over a slide.
//! The areas are the drawing's own (`typeslides_render::boxes::links`), read once per drawing of
//! the slide shown.

use std::fmt;
use std::ops::Range;
use std::sync::{Arc, Weak};

#[cfg(not(target_arch = "wasm32"))]
use egui::OpenUrl;
use egui::{Context, Pos2};

use typecore_draw::{Jump, Link, NodeKey, Point, Run};
use typeslides_canvas::DrawnSlide;
use typeslides_playback::{At, DrawnParts, Places, SlideTimeline};
use typeslides_render::boxes::edit::{ElementGeometry, HitRule};
use typeslides_render::boxes::links::{LinkArea, link_areas};

use typecore_panels::web_address::WebAddress;

/// The links of the slide shown, where the pointer was over them and the link pressed this frame.
///
/// Bound: the link areas of one drawing and the order of its elements, released when the next
/// slide's drawing replaces it; the drawing itself is held weakly, so the canvas's cache still
/// releases it.
#[derive(Clone, Default)]
pub struct Links {
    areas: Option<(Weak<DrawnSlide>, Areas)>,
    pointer: Option<Pointer>,
    pressed: Option<Pressed>,
}

/// The link areas of a drawing with where each finds its elements: read once a drawing, so that a
/// move of the pointer looks at each area's own elements and not at every element for each area.
#[derive(Clone, Default)]
struct Areas {
    links: Vec<(LinkArea, Parts)>,
    by_key: ByKey,
}

/// The elements recorded of a drawing in the order of their keys, those of one key in drawing
/// order.
#[derive(Clone, Default)]
struct ByKey(Vec<usize>);

/// Where in [`ByKey`] the elements of one key stand: the element itself and those drawn in it.
#[derive(Clone, Default)]
struct Parts {
    own: Range<usize>,
    inside: Range<usize>,
}

impl Areas {
    fn of(drawn: &DrawnSlide) -> Self {
        let rendered = &drawn.rendered;
        let areas = link_areas(&rendered.list, rendered.faces.as_slice()).unwrap_or_default();
        let by_key = ByKey::of(&rendered.elements);
        let links = areas
            .into_iter()
            .map(|area| {
                let key = area.within.last().filter(|_| !area.words);
                let parts = key.map(|key| by_key.parts(&rendered.elements, key.as_str()));
                (area, parts.unwrap_or_default())
            })
            .collect();
        Areas { links, by_key }
    }
}

impl ByKey {
    fn of(elements: &[ElementGeometry]) -> Self {
        let mut order: Vec<usize> = (0..elements.len()).collect();
        order.sort_by(|a, b| elements[*a].key.cmp(&elements[*b].key));
        ByKey(order)
    }

    /// The element `key` and those drawn in it, whose keys go on from its own after a dot.
    fn parts(&self, elements: &[ElementGeometry], key: &str) -> Parts {
        let named = |i: &usize| elements.get(*i).map_or("", |e| e.key.as_str());
        let run = |from: &dyn Fn(&str) -> bool, of: &dyn Fn(&str) -> bool| {
            let start = self.0.partition_point(|i| from(named(i)));
            start..start + self.0[start..].partition_point(|i| of(named(i)))
        };
        let within = format!("{key}.");
        Parts {
            own: run(&|k| k < key, &|k| k == key),
            inside: run(&|k| k < within.as_str(), &|k| k.starts_with(&within)),
        }
    }

    /// Whether the page point `(x, y)` is on one of `parts` under `rule`; `None` when there are
    /// none (`typeslides_render::boxes::links::on_element`, which searches all elements for them).
    fn on(
        &self,
        parts: &Parts,
        elements: &[ElementGeometry],
        (x, y): (f64, f64),
        rule: &HitRule,
    ) -> Option<bool> {
        let mut found = self.0[parts.own.clone()]
            .iter()
            .chain(&self.0[parts.inside.clone()])
            .filter_map(|i| elements.get(*i))
            .peekable();
        found.peek()?;
        Some(found.any(|e| e.hit(Point::new(x, y), rule).is_some()))
    }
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
            .field("areas", &self.areas.as_ref().map(|(_, a)| a.links.len()))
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
            self.areas = Some((Arc::downgrade(drawn), Areas::of(drawn)));
        }
        self.areas
            .as_ref()
            .is_some_and(|(_, a)| !a.links.is_empty())
    }

    /// Of the elements `keys` the one drawn last that the slide point `at` of `ground` is on, the
    /// drawing of `ground` being the one [`Self::on`] read last.
    pub fn topmost<'k>(
        &self,
        ground: &Ground<'_>,
        keys: impl Iterator<Item = &'k str>,
        at: (f64, f64),
    ) -> Option<&'k str> {
        let by_key = &self.areas.as_ref()?.1.by_key;
        keys.filter_map(|key| {
            // The groups an element is drawn in are named by the start of its key.
            let within: Vec<NodeKey> = key
                .match_indices('.')
                .map(|(i, _)| &key[..i])
                .chain([key])
                .filter_map(|k| NodeKey::new(k).ok())
                .collect();
            let at = ground.places.at_rest(&within, at)?;
            let parts = by_key.parts(ground.elements, key);
            by_key
                .on(&parts, ground.elements, at, &ground.rule)?
                .then(|| (by_key.0[parts.own].first().copied(), key))
        })
        .max_by_key(|(drawn, _)| *drawn)
        .map(|(_, key)| key)
    }

    /// The areas that answer at the slide point `at` of `ground`, in drawing order with their
    /// places among the drawing's: words over their box, an element on itself, one the drawing
    /// has no geometry of over its box ([`LinkArea::answers`]).
    fn answering<'l>(
        &'l self,
        ground: &'l Ground<'_>,
        at: (f64, f64),
    ) -> impl Iterator<Item = (usize, &'l LinkArea)> {
        self.areas
            .iter()
            .flat_map(|(_, areas)| {
                let links = areas.links.iter().enumerate();
                links.map(move |(i, (area, parts))| (i, area, parts, &areas.by_key))
            })
            .filter(move |(_, area, parts, by_key)| {
                ground.places.at_rest(&area.within, at).is_some_and(|at| {
                    by_key
                        .on(parts, ground.elements, at, &ground.rule)
                        .unwrap_or_else(|| area.holds(at.0, at.1))
                })
            })
            .map(|(i, area, ..)| (i, area))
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
        let mut on: Vec<(usize, &LinkArea)> = self.answering(ground, at).collect();
        if on.last().is_some_and(|(_, a)| a.words) {
            on.drain(..on.len() - 1);
        }
        let last = |wanted: fn(&LinkArea) -> bool| on.iter().rev().find(|(_, a)| wanted(a));
        let press = last(|a| a.link.is_some());
        let hover = last(|a| a.hover.is_some());
        let own = match (press, hover) {
            (Some((p, pressed)), Some((h, hovered))) => {
                p < h && !hovered.within.starts_with(&pressed.within)
            }
            (press, _) => press.is_none(),
        };
        let pressable = |link: &Link| finger || !matches!(follow(link), Follow::Jump(_));
        let pressed = |area: &LinkArea, link: &Option<Link>| {
            Some(Pressed {
                link: link.clone()?,
                on: area.within.last().filter(|_| !area.words).cloned(),
            })
        };
        Found {
            press: match own {
                true => hover
                    .and_then(|(_, a)| pressed(a, &a.hover))
                    .filter(|p| pressable(&p.link)),
                false => press.and_then(|(_, a)| pressed(a, &a.link)),
            },
            hover: hover.and_then(|(i, a)| Some((*i, a.hover.clone()?))),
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
