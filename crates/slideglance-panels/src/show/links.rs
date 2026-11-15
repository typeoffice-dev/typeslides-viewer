//! The links of the slide a show shows (viewer.md 「하이퍼링크와 동작」): over a link the pointer is
//! a pointing hand, and a press follows it. A slide jump, a custom show and the last slide viewed
//! move the show through the playback's show plan and the show's route; any other link is the
//! app's ([`super::ShowAnswer::Link`]). The areas a press is tested against are the drawing's
//! own (`slideglance_render::boxes::links`), read once per drawing of the slide shown.

use std::fmt;
use std::sync::{Arc, Weak};

use slideglance_canvas::DrawnSlide;
use slideglance_draw::Link;
use slideglance_render::boxes::links::{LinkArea, link_areas};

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
