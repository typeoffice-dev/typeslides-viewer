//! Which element a press lands on in edit mode, under the rule PowerPoint 16.114 was read to
//! follow (`testing/powerpoint-probes/screen-readings` in slideglance-builder, reading 4):
//!
//! - a shape that paints no fill takes no press in its empty inside, and the press goes to
//!   what is drawn under it ([`HitRule::unfilled_inside`] off);
//! - a shape with words takes a press anywhere in the rectangle its words are set in, which
//!   is the whole box of a text box, fill or no fill (`HitPart::Text`);
//! - a line takes a press within its half width and [`LINE_REACH`] screen points of the path
//!   it strokes: the reading's 3 pt line was hit 8 points out and missed 10 out, and its 1 pt
//!   line hit 6 out and missed 8 out, at 83 screen points an inch;
//! - a master's or a layout's shape drawn on the slide takes no press;
//! - an element locked against selection (`noSelect`), or drawn in a group locked against it,
//!   takes no press, which goes to what is drawn under it (slideglance-editor interactions.md,
//!   「원칙」).
//!
//! A press on a table frame names the cell it lands in (`ElementGeometry::cell_at`).
//!
//! The press is tested against each element's outline as the slide draws it
//! (`slideglance_render::boxes::edit::hits`), the topmost first; which of a group's members
//! or the group itself is selected is edit mode's choice ([`crate::EditState::press`]).

use slideglance_draw::{NodeKey, Point};
use slideglance_render::boxes::ElementBox;
use slideglance_render::boxes::edit::{ElementGeometry, HitRule, PlacedSite, hits};
use typecore_text::editing::Placed;

use crate::drawn::DrawnSlide;
use crate::place::SlideLayout;

/// How far beyond a line's half width a press still lands on it, in screen points.
pub const LINE_REACH: f64 = 7.0;

/// The hit rule at `scale` screen points a slide px.
#[must_use]
pub fn hit_rule(scale: f64) -> HitRule {
    HitRule {
        tolerance: if scale > 0.0 { LINE_REACH / scale } else { 0.0 },
        unfilled_inside: false,
        templates: false,
    }
}

/// The element a press landed on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The element the hit rule picked: a shape, a picture, a connector or a frame, never a
    /// group.
    pub key: NodeKey,
    /// The outermost group it is drawn in; its own key on the slide's own tree.
    pub top: NodeKey,
    /// Whether the press is on one of its drawn characters.
    pub glyph: bool,
    /// The row and the grid column of the table cell the press is in; `None` for an element
    /// that is no table.
    pub cell: Option<(usize, usize)>,
}

/// What edit mode reads of the slide it shows: the boxes its elements are drawn in, each
/// element's edit geometry, each shape's words placed on the slide, and what lies under a
/// point.
pub trait Answers {
    /// Every keyed group's box, in drawing order (`slideglance_render::boxes::element_boxes`).
    fn boxes(&self) -> &[ElementBox];
    /// The edit geometry of the element `key`.
    fn element(&self, key: &NodeKey) -> Option<&ElementGeometry>;
    /// The words of the shape `key`, or of its table cell `cell`, placed on the slide.
    fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>>;
    /// The element the slide point `(x, y)` lands on at `scale` screen points a slide px.
    fn target(&self, x: f64, y: f64, scale: f64) -> Option<Target>;
    /// The topmost element other than `except` the slide point `(x, y)` lands on, with its
    /// connection sites: where a connector's dragged end can attach.
    fn sites_at(
        &self,
        x: f64,
        y: f64,
        scale: f64,
        except: &NodeKey,
    ) -> Option<(NodeKey, Vec<PlacedSite>)>;
    /// The slide's laid-out tree, where drops in a layout are answered; `None` when the caller
    /// gave none, and every drag is then a free move.
    fn layout(&self) -> Option<&SlideLayout> {
        None
    }
}

/// A drawing with the layout of the build it was drawn from.
pub(crate) struct Laid<'a> {
    pub drawn: &'a DrawnSlide,
    pub layout: Option<&'a SlideLayout>,
}

impl Answers for Laid<'_> {
    fn boxes(&self) -> &[ElementBox] {
        Answers::boxes(self.drawn)
    }

    fn element(&self, key: &NodeKey) -> Option<&ElementGeometry> {
        Answers::element(self.drawn, key)
    }

    fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>> {
        Answers::body(self.drawn, key, cell)
    }

    fn target(&self, x: f64, y: f64, scale: f64) -> Option<Target> {
        Answers::target(self.drawn, x, y, scale)
    }

    fn sites_at(
        &self,
        x: f64,
        y: f64,
        scale: f64,
        except: &NodeKey,
    ) -> Option<(NodeKey, Vec<PlacedSite>)> {
        Answers::sites_at(self.drawn, x, y, scale, except)
    }

    fn layout(&self) -> Option<&SlideLayout> {
        self.layout.filter(|l| l.slide == self.drawn.key)
    }
}

impl Answers for DrawnSlide {
    fn boxes(&self) -> &[ElementBox] {
        &self.boxes
    }

    fn element(&self, key: &NodeKey) -> Option<&ElementGeometry> {
        DrawnSlide::element(self, key)
    }

    fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>> {
        DrawnSlide::body(self, key, cell)
    }

    fn target(&self, x: f64, y: f64, scale: f64) -> Option<Target> {
        let elements = self.elements();
        // A member of a group locked against selection is passed over with its group.
        let group_locked = |e: &ElementGeometry| {
            e.top != e.key
                && elements
                    .iter()
                    .find(|g| g.key == e.top)
                    .is_some_and(|g| g.locks.no_select)
        };
        let hit = hits(elements, x, y, &hit_rule(scale))
            .into_iter()
            .find(|h| !h.element.locks.no_select && !group_locked(h.element))?;
        let key = NodeKey::new(hit.element.key.as_str()).ok()?;
        let top = NodeKey::new(hit.element.top.as_str()).ok()?;
        let cell = hit
            .element
            .cell_at(Point::new(x, y))
            .map(|c| (c.row, c.column));
        let glyph = self.on_glyph(&key, cell, x, y);
        Some(Target {
            key,
            top,
            glyph,
            cell,
        })
    }

    fn sites_at(
        &self,
        x: f64,
        y: f64,
        scale: f64,
        except: &NodeKey,
    ) -> Option<(NodeKey, Vec<PlacedSite>)> {
        let hit = hits(self.elements(), x, y, &hit_rule(scale))
            .into_iter()
            .find(|h| h.element.key != except.as_str())?;
        let key = NodeKey::new(hit.element.key.as_str()).ok()?;
        Some((key, hit.element.connection_sites()))
    }
}
