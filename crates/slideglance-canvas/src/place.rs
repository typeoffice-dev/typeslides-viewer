//! Where a dragged element would go in the slide's layout, read off the tree the build laid
//! out (`slideglance_layout::Laid`): the container under the pointer, the place among its
//! children or the grid cell an element would take there, and the sibling an arrow key swaps
//! a layout item with.
//!
//! Every answer is the layout's ([`Laid::container_at`], [`Laid::insertion`],
//! [`GridTracks::cell_at`], [`GridTracks::area`]); the canvas only turns slide px into EMU and
//! back. A [`SlideLayout`] belongs to one build of one slide: the caller makes it again from
//! the build that redrew the slide, as the canvas draws the slide again
//! ([`crate::CanvasState::invalidate`]).

use std::collections::{BTreeMap, BTreeSet};

use slideglance_doc::{DeckModel, autofit_placed};
use slideglance_draw::{NodeKey, Point, Rect};
use slideglance_layout::{Arrangement, Axis, Frame, Laid, NodeKind};
use slideglance_registry::kinds::SLIDE;
use slideglance_registry::layout::PartRef;
use slideglance_units::{DEFAULT_DPI, EMU_PER_INCH};
use typecore_doc::Built;
use typecore_registry::layout::{Element, PlanKey};

/// EMU in a slide px.
const EMU_PER_PX: f64 = EMU_PER_INCH as f64 / DEFAULT_DPI as f64;

/// How far outside its container, in screen points, a dragged layout item still goes back
/// into it; past this it is taken out of the layout and placed free (layout-ui.md 「배치에서
/// 빼기」).
pub const LEAVE_REACH: f64 = 12.0;

/// Where a dropped element goes in a layout container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Among the container's in-flow children, at `index` with the dragged elements left
    /// out: before `before`, or at the end.
    Among {
        container: PlanKey,
        index: usize,
        before: Option<PlanKey>,
    },
    /// In the cell `(column, row)` of a grid whose items state their cells, counted from
    /// zero; `occupant` is the item already there, which the dropped element trades cells
    /// with.
    Cell {
        container: PlanKey,
        column: usize,
        row: usize,
        occupant: Option<PlanKey>,
    },
}

/// What a drop at a point would do, with what edit mode draws for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub place: Place,
    /// The container's frame, in slide px.
    pub container: Rect,
    pub mark: Mark,
}

/// The mark drawn where a drop would go, in slide px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// The insertion line between two children.
    Line([Point; 2]),
    /// The cells the element would cover; `taken` when another item is there.
    Cells { area: Rect, taken: bool },
}

/// The laid-out tree of one slide, with its nodes matched to the elements the slide draws.
#[derive(Clone, Debug)]
pub struct SlideLayout {
    /// The slide's key.
    pub slide: String,
    laid: Laid<PlanKey>,
    /// The layout node each drawn element was laid out as: a leaf, or a `Box` written as a
    /// group.
    plans: BTreeMap<NodeKey, PlanKey>,
    elements: BTreeMap<PlanKey, NodeKey>,
    /// The drawn elements whose text the build fits ([`autofit_placed`]).
    refits: BTreeSet<NodeKey>,
}

impl SlideLayout {
    /// The layout of the slide at `index` of `built`; `None` when the build laid out no such
    /// slide.
    #[must_use]
    pub fn of(built: &Built, index: usize) -> Option<Self> {
        let part = PartRef::Slide(index);
        let deck_model = DeckModel::of(built);
        let slide = deck_model.deck.slides.get(index)?.key.clone();
        let info = deck_model.layout.parts.iter().find(|p| p.part == part)?;
        let plan = built.plan.part(built.parts.order(), SLIDE, &slide)?;
        let key_at = |location: &[usize]| {
            let place: Vec<String> = location.iter().map(usize::to_string).collect();
            NodeKey::new(format!("{slide}/{}", place.join(".")).as_str()).ok()
        };
        let mut plans = BTreeMap::new();
        let mut stack = vec![&plan.root];
        while let Some(node) = stack.pop() {
            let location = match &node.kind {
                NodeKind::Leaf(Element { location, .. }) => Some(location),
                NodeKind::Container(children) => {
                    stack.extend(children);
                    plan.groups.get(&node.key)
                }
            };
            if let Some(key) = location.and_then(|l| key_at(l)) {
                plans.insert(key, node.key.clone());
            }
        }
        let elements = plans.iter().map(|(k, p)| (p.clone(), k.clone())).collect();
        let refits = autofit_placed(built, index)
            .iter()
            .filter_map(|l| key_at(l))
            .collect();
        Some(SlideLayout {
            slide,
            laid: info.laid.clone(),
            plans,
            elements,
            refits,
        })
    }

    /// The layout node the drawn element `key` was laid out as.
    #[must_use]
    pub fn plan(&self, key: &NodeKey) -> Option<&PlanKey> {
        self.plans.get(key)
    }

    /// Whether the build fits the text of the drawn element `key` (a `Box` leaf, or a shape
    /// that asks for `autofit`), which a composing overlay then fits again as the build will.
    #[must_use]
    pub fn refits(&self, key: &NodeKey) -> bool {
        self.refits.contains(key)
    }

    /// The drawn element the layout node `plan` stands for.
    #[must_use]
    pub fn element(&self, plan: &PlanKey) -> Option<&NodeKey> {
        self.elements.get(plan)
    }

    /// The container that places the drawn element `key` in its flow; `None` for an element
    /// placed free (a `frame`, or an inset out of the flow) or one the layout does not hold.
    #[must_use]
    pub fn container_of(&self, key: &NodeKey) -> Option<&PlanKey> {
        let node = self.laid.nodes.get(self.plan(key)?)?;
        let parent = node.parent.as_ref()?;
        let arranges = self
            .laid
            .nodes
            .get(parent)
            .is_some_and(|p| p.arrangement != Arrangement::None);
        (node.in_flow && arranges).then_some(parent)
    }

    /// The frame of the layout node `plan`, in slide px.
    #[must_use]
    pub fn frame(&self, plan: &PlanKey) -> Option<Rect> {
        self.laid.frames.get(plan).map(rect)
    }

    /// What a drop at the slide point `at` would do, the dragged layout nodes `dragged` left
    /// out: in the innermost container under the point that arranges children, the slide
    /// root only when it lays out children of its own. `None` where the point is over no
    /// such container.
    #[must_use]
    pub fn drop_at(&self, at: (f64, f64), dragged: &[&PlanKey]) -> Option<Drop> {
        let (x, y) = emu(at);
        let container = self.laid.container_at(x, y, dragged.first().copied());
        let root = container == &self.laid.root;
        if root && !self.arranges_children(container, dragged) {
            return None;
        }
        // A container spanning the slide is under every point across it: there it takes a drop
        // only over the items it lays out.
        let inside =
            |r: Rect| at.0 >= r.x && at.0 <= r.right() && at.1 >= r.y && at.1 <= r.bottom();
        if !self.drop_area(container).is_some_and(inside) {
            return None;
        }
        self.drop_in(container, at, dragged)
    }

    /// The area, in slide px, a drop goes into `container` within: its frame, save along an
    /// axis the container spans the whole slide on (the slide root, a `Box` written with no
    /// position or size, which a column stretches over the slide's height), where a person sees
    /// it only as its items: there the area is the bounds of its in-flow children (the frame
    /// while it has none). A layout item dragged past this area by more than [`LEAVE_REACH`]
    /// is taken out of the layout.
    #[must_use]
    pub fn drop_area(&self, container: &PlanKey) -> Option<Rect> {
        let frame = rect(self.laid.frames.get(container)?);
        let slide = rect(self.laid.frames.get(&self.laid.root)?);
        let node = self.laid.nodes.get(container)?;
        let Some(items) = node
            .children
            .iter()
            .filter(|c| self.laid.nodes.get(*c).is_some_and(|n| n.in_flow))
            .filter_map(|c| self.laid.frames.get(c))
            .map(rect)
            .reduce(Rect::union)
        else {
            return Some(frame);
        };
        let wide = frame.x == slide.x && frame.width == slide.width;
        let tall = frame.y == slide.y && frame.height == slide.height;
        let (x, width) = match wide {
            true => (items.x, items.width),
            false => (frame.x, frame.width),
        };
        let (y, height) = match tall {
            true => (items.y, items.height),
            false => (frame.y, frame.height),
        };
        Some(Rect::new(x, y, width, height))
    }

    /// What a drop at the slide point `at` into `container` would do, the dragged layout nodes
    /// `dragged` left out.
    #[must_use]
    pub fn drop_in(
        &self,
        container: &PlanKey,
        at: (f64, f64),
        dragged: &[&PlanKey],
    ) -> Option<Drop> {
        let node = self.laid.nodes.get(container)?;
        let frame = self.frame(container)?;
        let (x, y) = emu(at);
        match node.arrangement {
            Arrangement::Grid { placed: true, .. } => {
                let tracks = self.laid.grids.get(container)?;
                let (column, row) = tracks.cell_at(x, y)?;
                // The dropped element keeps the cells it spans.
                let (columns, rows) = dragged
                    .first()
                    .and_then(|d| self.laid.frames.get(*d))
                    .and_then(|f| {
                        let (c0, r0) = tracks.cell_at(f.x, f.y)?;
                        let (c1, r1) = tracks.cell_at(f.x + f.cx - 1, f.y + f.cy - 1)?;
                        Some((c1.saturating_sub(c0) + 1, r1.saturating_sub(r0) + 1))
                    })
                    .unwrap_or((1, 1));
                let area = tracks
                    .area(column, row, columns, rows)
                    .or_else(|| tracks.area(column, row, 1, 1))?;
                let occupant = node
                    .children
                    .iter()
                    .filter(|c| !dragged.contains(c))
                    .filter(|c| self.laid.nodes.get(*c).is_some_and(|n| n.in_flow))
                    .find(|c| {
                        self.laid.frames.get(*c).is_some_and(|f| {
                            tracks.cell_at(f.x + f.cx / 2, f.y + f.cy / 2) == Some((column, row))
                        })
                    })
                    .cloned();
                Some(Drop {
                    mark: Mark::Cells {
                        area: rect(&area),
                        taken: occupant.is_some(),
                    },
                    place: Place::Cell {
                        container: container.clone(),
                        column,
                        row,
                        occupant,
                    },
                    container: frame,
                })
            }
            _ => {
                let insertion = self
                    .laid
                    .insertion(container, x, y, dragged.first().copied())?;
                let (a, b) = insertion.line;
                Some(Drop {
                    place: Place::Among {
                        container: insertion.container,
                        index: insertion.index,
                        before: insertion.before,
                    },
                    container: frame,
                    mark: Mark::Line([point(a), point(b)]),
                })
            }
        }
    }

    /// The place an arrow key moves the layout item `key` to: one step along its container's
    /// flow, `forward` with the flow or back against it, given as the place among its
    /// siblings with itself left out. `None` for an element no flow places, a container that
    /// places by cell, an arrow across the flow, and a step past either end.
    #[must_use]
    pub fn step(&self, key: &NodeKey, axis: Axis, forward: bool) -> Option<Place> {
        let plan = self.plan(key)?;
        let container = self.container_of(key)?;
        let node = self.laid.nodes.get(container)?;
        let (along, reverse) = match node.arrangement {
            Arrangement::Flex { axis, reverse, .. } => (axis, reverse),
            Arrangement::Grid {
                fills,
                placed: false,
            } => (fills, false),
            Arrangement::Block => (Axis::Column, false),
            Arrangement::Grid { placed: true, .. } | Arrangement::None => return None,
        };
        if along != axis {
            return None;
        }
        let siblings: Vec<&PlanKey> = node
            .children
            .iter()
            .filter(|c| self.laid.nodes.get(*c).is_some_and(|n| n.in_flow))
            .collect();
        let at = siblings.iter().position(|c| *c == plan)?;
        let others: Vec<&PlanKey> = siblings.into_iter().filter(|c| *c != plan).collect();
        let index = match forward != reverse {
            true if at < others.len() => at + 1,
            false if at > 0 => at - 1,
            _ => return None,
        };
        Some(Place::Among {
            container: container.clone(),
            index,
            before: others.get(index).map(|k| (*k).clone()),
        })
    }

    /// Whether `container` lays out an in-flow child other than the dragged nodes.
    fn arranges_children(&self, container: &PlanKey, dragged: &[&PlanKey]) -> bool {
        self.laid.nodes.get(container).is_some_and(|n| {
            n.arrangement != Arrangement::None
                && n.children.iter().any(|c| {
                    !dragged.contains(&c) && self.laid.nodes.get(c).is_some_and(|n| n.in_flow)
                })
        })
    }
}

/// The slide point `at` in whole EMU.
fn emu(at: (f64, f64)) -> (i64, i64) {
    (
        (at.0 * EMU_PER_PX).round() as i64,
        (at.1 * EMU_PER_PX).round() as i64,
    )
}

fn point((x, y): (i64, i64)) -> Point {
    Point::new(x as f64 / EMU_PER_PX, y as f64 / EMU_PER_PX)
}

fn rect(f: &Frame) -> Rect {
    Rect::new(
        f.x as f64 / EMU_PER_PX,
        f.y as f64 / EMU_PER_PX,
        f.cx as f64 / EMU_PER_PX,
        f.cy as f64 / EMU_PER_PX,
    )
}
