//! A drag in edit mode: what it does, what it would leave where the pointer is, and the edit
//! it hands back on release. A drag adds the pointer's movement to the answers read off the
//! drawing (`typecore_canvas::handle`) and the slide's layout (`typecore_canvas::place`), and draws and builds
//! nothing until it is released.

use std::slice;

use egui::Modifiers;
use slideglance_draw::{Affine, NodeKey, Point, Rect};
use typecore_render::boxes::edit::{ElementFrame, ElementGeometry, OutlinePart};

use super::grid::{bounds_of, snaps_frame};
use super::smart::{SmartLine, aligned};
use super::{
    Attach, DRAW_CLICK, EditState, End, Intent, SITE_REACH, Side, box_of, inside, linked, locks,
    point, spanned, top_level,
};
use typecore_canvas::drag_tip::DragTip;
use typecore_canvas::handle::{adjusted, end_point, reframed, resized, rotated};
use typecore_canvas::hit::Answers;
use typecore_canvas::place::{Drop, LEAVE_REACH};

/// What a drag in progress does. Every place is a slide point, where the press was.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    /// Moves the elements. `toggled` is the element a ⌘ or ⇧ press found already selected:
    /// the drag moves it with the others, and a release where the press was takes it out of
    /// the selection.
    Move {
        keys: Vec<NodeKey>,
        from: (f64, f64),
        toggled: Option<NodeKey>,
    },
    /// Resizes the element by a side or a corner of its box.
    Resize {
        key: NodeKey,
        side: Side,
        from: (f64, f64),
    },
    /// Turns the element by its rotation handle.
    Rotate { key: NodeKey, from: (f64, f64) },
    /// Drags the element's adjust handle `index`.
    Adjust {
        key: NodeKey,
        index: usize,
        from: (f64, f64),
    },
    /// Drags the connector's end `end`.
    End {
        key: NodeKey,
        end: End,
        from: (f64, f64),
    },
    /// Draws a rectangle; on release the elements drawn on the slide that lie wholly inside
    /// it are selected, after `kept` (the selection a ⇧ or ⌘ press kept).
    Marquee {
        from: (f64, f64),
        kept: Vec<NodeKey>,
    },
    /// Selects words from the caret's place at the press to the pointer.
    Words,
    /// Carries in something the caller inserts ([`EditState::start_insert`]).
    Insert,
    /// Draws something the caller armed ([`EditState::start_draw`]) from the press.
    Draw { from: (f64, f64) },
    /// Moves the drawing guide `index` of [`EditState::guides`].
    Guide { index: usize, from: (f64, f64) },
}

/// What a drag in progress would leave at the slide point the pointer is at.
#[derive(Clone, Debug, PartialEq)]
pub enum Dragged {
    /// Each element a move, a resize or a turn would change, with the map from where it is
    /// drawn on the slide to where it would be drawn.
    Maps(Vec<(NodeKey, Affine)>),
    /// Where the element's adjust handle `index` would stand, its value held in its range,
    /// and the outline its geometry draws with the values it would set
    /// (`ElementGeometry::outline_with`).
    Adjust {
        key: NodeKey,
        index: usize,
        at: Point,
        outline: Vec<OutlinePart>,
    },
    /// The connector's end left alone, where the dragged end would stand (on a connection
    /// site when one is near), and the connection sites of the element under the pointer.
    End {
        key: NodeKey,
        fixed: Point,
        to: Point,
        sites: Vec<Point>,
    },
    /// The rectangle being drawn.
    Marquee(Rect),
    /// The box an armed draw would draw over.
    Draw(Rect),
    /// A drop in a layout container: the elements carried, each with the map from where it is
    /// drawn to under the pointer (none for something being inserted), and where the drop
    /// would put them.
    Place {
        maps: Vec<(NodeKey, Affine)>,
        drop: Box<Drop>,
    },
}

/// Where a move of layout items or free elements would leave them.
enum Moved {
    /// Free on the slide, as they are.
    Plain,
    /// In a layout container.
    Into(Box<Drop>),
    /// Out of their layout, free on the slide.
    Out,
}

impl EditState {
    /// While words are being selected by a drag, puts the caret at the place under the slide
    /// point `at`, the nearer edge of linked text it falls inside.
    pub fn drag_words(&mut self, slide: &dyn Answers, at: (f64, f64)) {
        if self.drag != Some(Drag::Words) {
            return;
        }
        if let Some(words) = &mut self.editing
            && let Some(body) = slide.body(&words.key, words.cell)
        {
            let spans = linked::spans_of(&self.linked, &words.key, words.cell);
            words.place(linked::out_of(&spans, body.hit(point(at)), None), true);
        }
    }

    /// What the drag in progress would leave at the slide point `at`, the slide shown at
    /// `scale` screen points a slide px; `snap` (⇧) turns by whole steps of 15 degrees.
    #[must_use]
    pub fn dragged(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        snap: bool,
    ) -> Option<Dragged> {
        let modifiers = Modifiers {
            shift: snap,
            ..Modifiers::NONE
        };
        self.dragged_with(slide, at, scale, modifiers)
    }

    /// [`EditState::dragged`] with the modifiers held: ⇧ turns by whole steps of 15 degrees,
    /// and ⌘ places what is moved or inserted free over a layout container.
    #[must_use]
    pub fn dragged_with(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        modifiers: Modifiers,
    ) -> Option<Dragged> {
        let snap = modifiers.shift;
        match self.drag.as_ref()? {
            Drag::Move { keys, from, .. } => {
                let into = moved(slide, keys, at, scale, modifiers.command);
                let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                let (dx, dy) = match into {
                    Moved::Into(_) => (dx, dy),
                    Moved::Plain | Moved::Out => {
                        self.on_grid(slide, keys, *from, (dx, dy), modifiers)
                    }
                };
                let by = Affine::translate(dx, dy);
                let maps = keys
                    .iter()
                    .filter(|k| slide.element(k).is_some() || box_of(slide.boxes(), k).is_some())
                    .map(|k| (k.clone(), by))
                    .collect();
                Some(match into {
                    Moved::Into(drop) => Dragged::Place { maps, drop },
                    Moved::Plain | Moved::Out => Dragged::Maps(maps),
                })
            }
            Drag::Insert => {
                let drop = (!modifiers.command)
                    .then(|| slide.layout()?.drop_at(at, &[]))
                    .flatten()?;
                Some(Dragged::Place {
                    maps: Vec::new(),
                    drop: Box::new(drop),
                })
            }
            Drag::Resize { key, side, from } => {
                let e = slide.element(key)?;
                let frame = self.resized_on_grid(e, *side, *from, at)?;
                Some(Dragged::Maps(vec![(key.clone(), reframed(e, &frame)?)]))
            }
            Drag::Rotate { key, from } => {
                let e = slide.element(key)?;
                let frame = ElementFrame {
                    rotation: rotated(e, point(*from), point(at), snap)?,
                    ..e.frame
                };
                Some(Dragged::Maps(vec![(key.clone(), reframed(e, &frame)?)]))
            }
            Drag::Adjust { key, index, .. } => {
                let e = slide.element(key)?;
                let (at, values) = adjusted(e, *index, point(at))?;
                Some(Dragged::Adjust {
                    key: key.clone(),
                    index: *index,
                    at,
                    outline: e.outline_with(&values),
                })
            }
            Drag::End { key, end, .. } => {
                let e = slide.element(key)?;
                let fixed = end_point(
                    e,
                    match end {
                        End::Start => End::End,
                        End::End => End::Start,
                    },
                );
                let (to, _, sites) = attach(slide, key, at, scale);
                Some(Dragged::End {
                    key: key.clone(),
                    fixed,
                    to,
                    sites,
                })
            }
            Drag::Marquee { from, .. } => Some(Dragged::Marquee(spanned(*from, at))),
            Drag::Draw { from } => Some(Dragged::Draw(spanned(
                *from,
                drawn_corner(*from, at, modifiers.shift),
            ))),
            Drag::Words | Drag::Guide { .. } => None,
        }
    }

    /// The pointer was released at the slide point `at`: a drag that went anywhere is handed
    /// back as its edit, and a rectangle selects what lies wholly inside it.
    pub fn release(
        &mut self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        snap: bool,
    ) -> Option<Intent> {
        let modifiers = Modifiers {
            shift: snap,
            ..Modifiers::NONE
        };
        self.release_with(slide, at, scale, modifiers)
    }

    /// [`EditState::release`] with the modifiers held, as [`EditState::dragged_with`] reads
    /// them. A move of layout items or over a layout container is handed back as a drop in
    /// the layout ([`Intent::Place`]) or out of it ([`Intent::Free`]); a move of free elements
    /// with ⌥ or ⌃ held, as a copy ([`Intent::Copy`]); something inserted, as
    /// [`Intent::Insert`].
    pub fn release_with(
        &mut self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        modifiers: Modifiers,
    ) -> Option<Intent> {
        let snap = modifiers.shift;
        match self.drag.take()? {
            Drag::Move {
                keys,
                from,
                toggled,
            } => {
                let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                if dx == 0.0 && dy == 0.0 {
                    let key = toggled?;
                    self.selected.retain(|k| *k != key);
                    return Some(Intent::Select(self.selected.clone()));
                }
                if keys.is_empty() {
                    return None;
                }
                let copy = copies(modifiers);
                let into = moved(slide, &keys, at, scale, modifiers.command);
                let (dx, dy) = match into {
                    Moved::Into(_) => (dx, dy),
                    Moved::Plain | Moved::Out => {
                        self.on_grid(slide, &keys, from, (dx, dy), modifiers)
                    }
                };
                if !matches!(into, Moved::Into(_)) && dx == 0.0 && dy == 0.0 {
                    return None;
                }
                Some(match into {
                    Moved::Plain if copy => Intent::Copy { keys, dx, dy },
                    Moved::Plain => Intent::Move { keys, dx, dy },
                    Moved::Into(drop) => Intent::Place {
                        keys,
                        to: drop.place,
                    },
                    Moved::Out => Intent::Free { keys, dx, dy },
                })
            }
            Drag::Insert => {
                let to = (!modifiers.command)
                    .then(|| slide.layout()?.drop_at(at, &[]))
                    .flatten()
                    .map(|d| d.place);
                Some(Intent::Insert { at, to })
            }
            Drag::Resize { key, side, from } => {
                let e = slide.element(&key)?;
                let frame = self.resized_on_grid(e, side, from, at)?;
                (frame != e.frame).then_some(Intent::Resize { key, frame })
            }
            Drag::Rotate { key, from } => {
                let e = slide.element(&key)?;
                let rotation = rotated(e, point(from), point(at), snap)?;
                (rotation != e.frame.rotation).then_some(Intent::Rotate { key, rotation })
            }
            Drag::Adjust { key, index, from } => {
                if at == from {
                    return None;
                }
                let (_, values) = adjusted(slide.element(&key)?, index, point(at))?;
                Some(Intent::Adjust { key, values })
            }
            Drag::End { key, end, from } => {
                if at == from {
                    return None;
                }
                let to = match attach(slide, &key, at, scale) {
                    (_, Some((owner, index)), _) => Attach::Site { key: owner, index },
                    (p, None, _) => Attach::Point { x: p.x, y: p.y },
                };
                Some(Intent::Connect { key, end, to })
            }
            Drag::Marquee { from, kept } => {
                let area = spanned(from, at);
                if area.width == 0.0 && area.height == 0.0 {
                    return None;
                }
                let mut selected = kept;
                for b in top_level(slide.boxes()).filter(|b| !locks(slide, &b.key).no_select) {
                    // An element is inside by its turned box, as PowerPoint's rectangle takes
                    // shapes; one without edit geometry by the box it is drawn in.
                    let rect = match slide.element(&b.key) {
                        Some(e) => Rect::covering(e.corners()),
                        None => b.rect,
                    };
                    if let Some(r) = rect
                        && inside(r, area)
                        && !selected.contains(&b.key)
                    {
                        selected.push(b.key.clone());
                    }
                }
                if selected == self.selected {
                    return None;
                }
                self.selected = selected;
                Some(Intent::Select(self.selected.clone()))
            }
            Drag::Words => None,
            Drag::Guide { index, from } => {
                let guide = self.guides.get(index)?;
                let (at, was) = match guide.horizontal {
                    true => (at.1, from.1),
                    false => (at.0, from.0),
                };
                (at != was).then_some(Intent::MoveGuide { index, at })
            }
            Drag::Draw { from } => {
                self.armed = false;
                let far = libm::hypot(at.0 - from.0, at.1 - from.1) * scale;
                Some(Intent::Draw {
                    from,
                    to: (far >= DRAW_CLICK).then(|| drawn_corner(from, at, modifiers.shift)),
                })
            }
        }
    }
}

impl EditState {
    /// The distance a move of `by` turns into on the grid: the top-left corner of the element
    /// the press took, pressed at `from`, on the nearest grid point, the others carried as far
    /// (PowerPoint 16.114 put the pressed shape on the grid and the other shape selected off it,
    /// measured). A copy (⌥ or ⌃) lands where the pointer put it, as PowerPoint 16.114 put the
    /// copy off the grid with snapping on (measured).
    fn on_grid(
        &self,
        slide: &dyn Answers,
        keys: &[NodeKey],
        from: (f64, f64),
        by: (f64, f64),
        modifiers: Modifiers,
    ) -> (f64, f64) {
        let (pulled, _) = self.pulled(slide, keys, by);
        let Some(g) = self.grid.filter(|_| !copies(modifiers)) else {
            return (pulled.0.unwrap_or(by.0), pulled.1.unwrap_or(by.1));
        };
        let pressed = keys
            .iter()
            .filter_map(|k| bounds_of(slide, slice::from_ref(k)))
            .find(|b| {
                from.0 >= b.x && from.0 <= b.right() && from.1 >= b.y && from.1 <= b.bottom()
            });
        let snapped = pressed
            .or_else(|| bounds_of(slide, keys))
            .map_or(by, |b| g.moved(b, by));
        (pulled.0.unwrap_or(snapped.0), pulled.1.unwrap_or(snapped.1))
    }

    /// The smart guides' pull on a move of `keys` by `by`: on each axis the distance moved
    /// when an edge or the middle of the moved box comes within reach of another's, and the
    /// lines drawn. Nothing while smart guides are off.
    fn pulled(
        &self,
        slide: &dyn Answers,
        keys: &[NodeKey],
        by: (f64, f64),
    ) -> ((Option<f64>, Option<f64>), Vec<SmartLine>) {
        let moving = bounds_of(slide, keys).filter(|_| self.smart);
        let Some(b) = moving else {
            return ((None, None), Vec::new());
        };
        let others: Vec<Rect> = top_level(slide.boxes())
            .filter(|o| !keys.contains(&o.key))
            .filter_map(|o| bounds_of(slide, slice::from_ref(&o.key)))
            .collect();
        let at = Rect::new(b.x + by.0, b.y + by.1, b.width, b.height);
        let ((dx, dy), lines) = aligned(at, &others, self.size, self.scale);
        // An axis a line is drawn on is held by the guide, the grid left to the other.
        let x = lines.iter().any(|l| !l.horizontal).then_some(by.0 + dx);
        let y = lines.iter().any(|l| l.horizontal).then_some(by.1 + dy);
        ((x, y), lines)
    }

    /// The tip the drag in progress shows with the pointer at the slide point `at`: the pressed
    /// element's place for a move (the first moved when the press was on none), the frame's
    /// size for a resize, the angle for a turn; none for any other drag.
    #[must_use]
    pub fn drag_tip(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        modifiers: Modifiers,
    ) -> Option<DragTip> {
        match self.drag.as_ref()? {
            Drag::Move { keys, from, .. } => {
                let by = (at.0 - from.0, at.1 - from.1);
                let by = self.on_grid(slide, keys, *from, by, modifiers);
                let pressed = keys.iter().find(|k| {
                    bounds_of(slide, slice::from_ref(*k)).is_some_and(|b| {
                        from.0 >= b.x
                            && from.0 <= b.right()
                            && from.1 >= b.y
                            && from.1 <= b.bottom()
                    })
                });
                let frame = pressed
                    .and_then(|k| slide.element(k))
                    .or_else(|| keys.iter().find_map(|k| slide.element(k)))?
                    .frame;
                Some(DragTip::Position {
                    left: frame.x + by.0,
                    top: frame.y + by.1,
                })
            }
            Drag::Resize { key, side, from } => {
                let e = slide.element(key)?;
                let frame = self.resized_on_grid(e, *side, *from, at)?;
                Some(DragTip::Size {
                    width: frame.width,
                    height: frame.height,
                })
            }
            Drag::Rotate { key, from } => {
                let e = slide.element(key)?;
                Some(DragTip::Angle(rotated(
                    e,
                    point(*from),
                    point(at),
                    modifiers.shift,
                )?))
            }
            _ => None,
        }
    }

    /// The smart guides drawn while the move in progress is dragged to the slide point `at`;
    /// none for any other drag, a copy, or while smart guides are off.
    #[must_use]
    pub fn smart_lines(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        modifiers: Modifiers,
    ) -> Vec<SmartLine> {
        match self.drag.as_ref() {
            Some(Drag::Move { keys, from, .. }) => {
                let by = (at.0 - from.0, at.1 - from.1);
                let by = self.on_grid(slide, keys, *from, by, modifiers);
                let Some(b) = bounds_of(slide, keys).filter(|_| self.smart) else {
                    return Vec::new();
                };
                let others: Vec<Rect> = top_level(slide.boxes())
                    .filter(|o| !keys.contains(&o.key))
                    .filter_map(|o| bounds_of(slide, slice::from_ref(&o.key)))
                    .collect();
                let landed = Rect::new(b.x + by.0, b.y + by.1, b.width, b.height);
                // The box landed on its nearest stops already, so nothing pulls it further.
                let (_, lines) = aligned(landed, &others, self.size, self.scale);
                lines
            }
            _ => Vec::new(),
        }
    }

    /// The frame a drag of `e`'s handle `side` from `from` to `at` leaves, its dragged edges on
    /// the grid when the frame stands unturned in the slide's own space and keeps no
    /// proportions (an element in a group, a turned one or a corner that keeps its aspect
    /// takes the pointer as it is).
    fn resized_on_grid(
        &self,
        e: &ElementGeometry,
        side: Side,
        from: (f64, f64),
        at: (f64, f64),
    ) -> Option<ElementFrame> {
        let frame = resized(e, side, point(from), point(at))?;
        let kept = e.locks.no_change_aspect && side.is_corner();
        match self.grid {
            Some(g) if !kept && snaps_frame(&e.to_slide, frame.rotation) => {
                let r = g.resized(side, Rect::new(frame.x, frame.y, frame.width, frame.height));
                Some(ElementFrame {
                    x: r.x,
                    y: r.y,
                    width: r.width.max(0.0),
                    height: r.height.max(0.0),
                    ..frame
                })
            }
            _ => Some(frame),
        }
    }
}

/// Whether a drag with `modifiers` held copies what it moves: ⌥, or ⌃ where it is not the
/// command key (PowerPoint 16.114 left the source and put a copy at the drop with either held,
/// and moved with ⌘ held).
fn copies(modifiers: Modifiers) -> bool {
    modifiers.alt || (modifiers.ctrl && !modifiers.command)
}

/// The corner opposite `from` a draw dragged to `at` gives: `at` itself, or with `square` (⇧)
/// the corner of the square on the longer side, towards `at`.
fn drawn_corner(from: (f64, f64), at: (f64, f64), square: bool) -> (f64, f64) {
    if !square {
        return at;
    }
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    let side = dx.abs().max(dy.abs());
    (from.0 + side.copysign(dx), from.1 + side.copysign(dy))
}

/// Where moving the elements `keys` to the slide point `at` would leave them, the slide shown
/// at `scale` screen points a slide px; `free` (⌘) keeps them off any layout container. A
/// layout container under the point takes them; failing that, a layout item goes back into
/// its own container within [`LEAVE_REACH`] of the area a drop goes into it within
/// ([`crate::SlideLayout::drop_area`]: the items of a container over the whole slide) and is taken
/// out past it, and a free element stays free.
fn moved(slide: &dyn Answers, keys: &[NodeKey], at: (f64, f64), scale: f64, free: bool) -> Moved {
    let Some(layout) = slide.layout() else {
        return Moved::Plain;
    };
    let item = keys.iter().find_map(|k| Some((k, layout.container_of(k)?)));
    if free {
        return match item {
            Some(_) => Moved::Out,
            None => Moved::Plain,
        };
    }
    let dragged: Vec<&_> = keys.iter().filter_map(|k| layout.plan(k)).collect();
    if let Some(drop) = layout.drop_at(at, &dragged) {
        return Moved::Into(Box::new(drop));
    }
    let Some((_, container)) = item else {
        return Moved::Plain;
    };
    let reach = if scale > 0.0 {
        LEAVE_REACH / scale
    } else {
        0.0
    };
    let near = layout.drop_area(container).is_some_and(|r| {
        at.0 >= r.x - reach
            && at.0 <= r.right() + reach
            && at.1 >= r.y - reach
            && at.1 <= r.bottom() + reach
    });
    match near
        .then(|| layout.drop_in(container, at, &dragged))
        .flatten()
    {
        Some(drop) => Moved::Into(Box::new(drop)),
        None => Moved::Out,
    }
}

/// Where a connector's end dragged to the slide point `at` would stand: on the nearest
/// connection site within [`SITE_REACH`] of the element under the point, or at the point;
/// the site it attaches to, and every site of that element.
fn attach(
    slide: &dyn Answers,
    key: &NodeKey,
    at: (f64, f64),
    scale: f64,
) -> (Point, Option<(NodeKey, usize)>, Vec<Point>) {
    let p = point(at);
    let Some((owner, sites)) = slide.sites_at(at.0, at.1, scale, key) else {
        return (p, None, Vec::new());
    };
    let reach = if scale > 0.0 { SITE_REACH / scale } else { 0.0 };
    let near = sites
        .iter()
        .map(|s| (s, libm::hypot(s.at.x - p.x, s.at.y - p.y)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let points = sites.iter().map(|s| s.at).collect();
    match near {
        Some((s, _)) => (s.at, Some((owner, s.index)), points),
        None => (p, None, points),
    }
}
