//! Edit mode's state and the intents it hands back: which elements are selected, whose words
//! are being edited, and what a press, a drag or a key asks the owner of the deck to do.
//!
//! The canvas changes nothing of the deck. Every change is an [`Intent`] the caller turns into
//! an edit through the session, and the slide it draws next is the one the session built.
//! Every answer is read off the drawing ([`Answers`]): the element a press lands on by its
//! outline under the hit rule (`typecore_canvas::hit`), the handles from its edit geometry
//! (`typecore_canvas::handle`), the caret, the selection and the composition from the body of its words
//! (`typecore_text::editing`).
//!
//! Two levels of element, as PowerPoint selects them: a press on a member of a group selects
//! the group, and a press on a member of a group already selected (or holding a selected
//! member) selects the member. Tab and ⇧Tab, ⌘A and a drag rectangle take the elements drawn
//! on the slide itself (an [`ElementBox`] whose `top` is its own key), in the order they are
//! drawn, as PowerPoint's Tab walks its stacking order and its rectangle takes whole shapes. A
//! Tab after a press on a member goes on from the group it is drawn in.
//!
//! Words are entered by a press on one of their drawn characters, or by Enter on the one
//! element selected when it draws words, or by typing over it, which writes after its last
//! character (a shape stating no words draws an empty body in edit mode); a press elsewhere in them places the caret, a drag
//! selects, and Escape leaves them with the element selected. A table's words are its cells':
//! a press on a cell's characters, or anywhere in a cell of a table already selected, enters
//! that cell, a press in another cell of the table being edited moves the caret there and
//! reports the cell entered, and Enter on a selected table enters its first cell.
//!
//! Locks are kept (slideglance-editor interactions.md, 「원칙」): an element locked against
//! selection is passed over by Tab, ⌘A and a drag rectangle (and by a press, `typecore_canvas::hit`), one
//! locked against moving stays where it is when the selection is dragged or nudged, and the
//! words of one locked against text editing, or holding content kept as written, are not
//! entered.
//!
//! Where the slide is laid out ([`Answers::layout`]), a drag of a layout item or over a layout
//! container is a drop in the layout (`typecore_canvas::place`): the place among the container's
//! children or the grid cell the layout answers, the item taken out to a free place past
//! [`crate::LEAVE_REACH`] outside its container, and ⌘ held to place free over a container.
//! An arrow key trades a layout item with its neighbour along the flow. Flipping and
//! inserting are started by the caller's commands ([`EditState::flip`],
//! [`EditState::start_insert`]).

use std::collections::{BTreeMap, VecDeque};

use egui::{Event, ImeEvent, Key, Modifiers};
use slideglance_draw::{ImageData, NodeKey, Point, Rect};
use slideglance_layout::Axis;
use typecore_model::element::{ElementKind, Locks};
use typecore_render::boxes::ElementBox;
use typecore_render::boxes::edit::ElementFrame;
use typecore_text::editing::TextSpan;

use typecore_canvas::handle::{End, Handle, Side};
use typecore_canvas::hit::{Answers, Target};
use typecore_canvas::place::Place;

/// The degrees ⌥← and ⌥→ turn an element by.
const TURN_STEP: f64 = 15.0;

/// What ⇧→ and ⇧↑ multiply the width and the height by, and ⇧← and ⇧↓ divide them by: PowerPoint
/// 16.114 grew a shape 120 pt wide to 132 pt about its centre per press, at any zoom and with no
/// speeding up while the key is held.
pub const SCALE_STEP: f64 = 1.1;
use crate::view_lines::Guide;
pub use context::Asked;
pub use drag::{Drag, Dragged};
pub use grid::Grid;

/// How near a drawing guide, in screen points, a press takes it.
pub const GUIDE_REACH: f64 = 4.0;
pub use linked::{LinkKind, LinkedText};
pub use nudge::Nudge;
pub use smart::{OVERHANG as SMART_OVERHANG, REACH as SMART_REACH, SmartLine};
pub use typecore_compose::{Composer, Composition, Ended, Ending, Steps, Trigger, trigger_of};
pub use words::Words;
use words::uncarried;

mod context;
mod drag;
mod grid;
mod linked;
mod nudge;
mod read;
mod smart;
mod words;

/// How near a connection site, in screen points, a dragged connector end attaches to it.
pub const SITE_REACH: f64 = 8.0;

/// What edit mode asks the owner of the deck to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// The elements now selected, in the order they were selected; empty for none.
    Select(Vec<NodeKey>),
    /// Move the drawing guide `index` of [`EditState::guides`] to `at` slide px from the slide's
    /// top (a horizontal guide) or its left.
    MoveGuide { index: usize, at: f64 },
    /// The words now being edited, or none.
    Text(Option<Editing>),
    /// Move the elements by `(dx, dy)` slide px, all in one edit.
    Move {
        keys: Vec<NodeKey>,
        dx: f64,
        dy: f64,
    },
    /// Give the element the frame `frame`, stated in its parent's space as its `a:xfrm` is.
    Resize { key: NodeKey, frame: ElementFrame },
    /// Turn the element to `rotation` degrees clockwise.
    Rotate { key: NodeKey, rotation: f64 },
    /// Turn the elements `by` degrees clockwise, each about its own centre (⌥← and ⌥→).
    Turn { keys: Vec<NodeKey>, by: f64 },
    /// Multiply the width of each element by `x` and its height by `y`, each about its own
    /// centre (⇧ and an arrow key).
    Scale { keys: Vec<NodeKey>, x: f64, y: f64 },
    /// Copy the elements, each copy standing `(dx, dy)` slide px from its source: a move drag
    /// released with ⌥ or ⌃ held.
    Copy {
        keys: Vec<NodeKey>,
        dx: f64,
        dy: f64,
    },
    /// Give the element's geometry these adjust values.
    Adjust {
        key: NodeKey,
        values: BTreeMap<String, f64>,
    },
    /// Move the connector's end `end` to `to`.
    Connect { key: NodeKey, end: End, to: Attach },
    /// Replace the characters `range` of the element's words, or of its table cell `cell`
    /// (row, grid column), with `text`: a `\n` in it starts a paragraph, a `\u{b}` breaks the
    /// line. `steps` is there for text an input method composed, with the texts the
    /// composition showed on its way: the steps of the history the edit is ([`Steps`]). Typed
    /// text and keys have none and follow the rules of a typed run.
    Replace {
        key: NodeKey,
        cell: Option<(usize, usize)>,
        range: TextSpan,
        text: String,
        steps: Option<Steps>,
    },
    /// Mirror the elements, each across its own centre.
    Flip { keys: Vec<NodeKey>, flip: Flip },
    /// Put the elements into a layout container at `to`, in the order the selection holds
    /// them: a drop in a layout, or an arrow key that swaps a layout item with its neighbour.
    Place { keys: Vec<NodeKey>, to: Place },
    /// Take the elements out of their layout and place them free on the slide, each moved by
    /// `(dx, dy)` slide px from where it is drawn.
    Free {
        keys: Vec<NodeKey>,
        dx: f64,
        dy: f64,
    },
    /// Insert what the caller is dragging in ([`EditState::start_insert`]): into a layout
    /// container at `to`, or free with its top left at the slide point `at` where `to` is none.
    Insert { at: (f64, f64), to: Option<Place> },
    /// Draw what the caller armed ([`EditState::start_draw`]) over the box from the slide point
    /// `from` to the slide point `to` (its corners in either order, ⇧ held making it square),
    /// or at `from` in its own default size where `to` is none: a press released where it was.
    Draw {
        from: (f64, f64),
        to: Option<(f64, f64)>,
    },
}

/// How far, in screen points, a press of a draw armed may move and still be a click, which
/// draws in the default size.
pub const DRAW_CLICK: f64 = 3.0;

/// Which way a flip mirrors an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flip {
    /// Left for right, across the vertical line through its centre (`flipH`).
    Horizontal,
    /// Top for bottom, across the horizontal line through its centre (`flipV`).
    Vertical,
}

/// The words being edited: the element's, or those of its table cell `cell` (row, grid
/// column).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editing {
    pub key: NodeKey,
    pub cell: Option<(usize, usize)>,
}

/// Where a connector's dragged end is left.
#[derive(Clone, Debug, PartialEq)]
pub enum Attach {
    /// On the connection site `index` of the element `key`.
    Site { key: NodeKey, index: usize },
    /// Free, at this slide point.
    Point { x: f64, y: f64 },
}

/// Edit mode's state: the elements selected, the words being edited, the drag in progress,
/// and the edits of words asked for whose build has not come back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditState {
    /// The elements selected, in the order they were selected.
    pub selected: Vec<NodeKey>,
    /// The words being edited: always those of one of `selected`.
    pub editing: Option<Words>,
    pub drag: Option<Drag>,
    /// The edits of words asked for and not settled.
    pub unsettled: UnsettledEdits,
    /// How far the next arrow press moves the selection.
    pub nudge: Nudge,
    /// The linked text of the slide shown, which its owner names after each build: the caret
    /// steps over each run as one piece and the overlay marks it.
    pub linked: Vec<LinkedText>,
    /// Whether a draw is armed: the next press starts drawing what the caller inserts
    /// ([`EditState::start_draw`]) instead of selecting.
    pub armed: bool,
    /// What the owner asked of the words outside a pointer or a key ([`EditState::ask`]),
    /// answered at the next draw.
    pub asked: Option<Asked>,
    /// A picture drawn from other pixels than its build's ([`EditState::retouch`]).
    pub retouched: Option<Retouched>,
    /// The elements of the slide shown that stand locked, which its owner names after each
    /// build: text typed over one of them selected writes nothing, as PowerPoint 16.114 writes
    /// nothing typed over a shape it locked (measured).
    pub locked: Vec<NodeKey>,
    /// The grid moves, resizes and arrow presses snap to while the deck's view properties turn
    /// snapping on, which its owner names ([`Grid`]); none while snapping is off.
    pub grid: Option<Grid>,
    /// The drawing guides drawn over the slide, which its owner names: a press on one where no
    /// element is drags it.
    pub guides: Vec<Guide>,
    /// Screen points a slide px, as the slide was last drawn.
    pub scale: f64,
    /// Whether a move is pulled onto the edges and middles of the other elements and of the
    /// slide (「스마트 가이드」), which its owner names.
    pub smart: bool,
    /// The slide's size in slide px, as it was last drawn.
    pub size: (f64, f64),
}

/// A picture drawn from other pixels than its build's while the owner edits its corrections:
/// the element and the pixels each of its pictures is drawn from, scaled to the picture's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Retouched {
    pub key: NodeKey,
    pub image: ImageData,
}

/// Every [`Intent::Replace`] asked for and not settled ([`EditState::settle`]), oldest first.
/// The first is handed out once `sent`; each later one waits until the one before it settles,
/// so its range is a place of the words the owner's build holds by then. The canvas draws them
/// all over the slide until they settle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnsettledEdits {
    queue: VecDeque<Unsettled>,
    /// Whether the oldest of `queue` has been handed out.
    sent: bool,
}

/// The most edits of words that wait for the ones before them to settle: past it a typed
/// letter, a key or a commit asks for nothing and is not drawn. An owner that settles every
/// edit it is handed never has more than the few typed while one is being built.
pub const UNSETTLED_LIMIT: usize = 256;

/// An edit of words asked for and not settled: what [`Intent::Replace`] asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsettled {
    pub key: NodeKey,
    pub cell: Option<(usize, usize)>,
    pub range: TextSpan,
    pub text: String,
    pub steps: Option<Steps>,
}

/// How the owner of the deck answered the oldest [`Intent::Replace`] it was handed
/// ([`EditState::settle`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    /// The edit is made and the build holding it is the one the canvas is now given.
    Built,
    /// The edit was refused: nothing was written.
    Refused,
}

impl EditState {
    /// Draws the pictures of the element `key` from `image` until [`EditState::end_retouch`]:
    /// what the owner shows while a picture's corrections are dragged, and after it lets one
    /// go until the build holds the picture computed. Only the box the element reaches is drawn
    /// again; nothing is asked of the deck's owner.
    pub fn retouch(&mut self, key: NodeKey, image: ImageData) {
        self.retouched = Some(Retouched { key, image });
    }

    /// Draws the element's pictures from the build again; whether a retouch was shown.
    pub fn end_retouch(&mut self) -> bool {
        self.retouched.take().is_some()
    }

    /// Settles the oldest edit of words handed out, as the owner of the deck answered it, and
    /// hands back the next one waiting, if any. The owner calls this once for every
    /// [`Intent::Replace`] it is handed, in the order handed: with [`Settled::Built`] in the
    /// frame whose drawing holds the edit's build (before the canvas is shown, so its words
    /// are not drawn twice), or with [`Settled::Refused`] when it refused the edit. A refused
    /// edit is no longer drawn: the edits typed after it, the caret and the selection go back
    /// to where they stand without it.
    pub fn settle(&mut self, settled: Settled) -> Option<Intent> {
        if self.unsettled.sent
            && let Some(done) = self.unsettled.queue.pop_front()
        {
            self.unsettled.sent = false;
            if settled == Settled::Refused {
                self.refused(&done);
            } else if let Some(words) = &mut self.editing
                && words.bare
                && words.key == done.key
            {
                // The build holds the edit: the shape states its words now.
                words.bare = false;
            }
        }
        self.next_edit()
    }

    /// The oldest edit of words not handed out yet, as the intent that asks for it, once no
    /// edit handed out waits to settle. The canvas hands it out in its output too, so an owner
    /// that settles between frames needs no call of this.
    pub fn next_edit(&mut self) -> Option<Intent> {
        if self.unsettled.sent {
            return None;
        }
        let head = self.unsettled.queue.front()?;
        self.unsettled.sent = true;
        Some(Intent::Replace {
            key: head.key.clone(),
            cell: head.cell,
            range: head.range,
            text: head.text.clone(),
            steps: head.steps.clone(),
        })
    }

    /// Whether every edit of words asked for has settled and nothing is composing: the owner
    /// applies an undo, a redo or an agent's edit only then, after
    /// [`EditState::interrupt`], so it lands after the typed words it follows.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.unsettled.queue.is_empty()
            && self
                .editing
                .as_ref()
                .is_none_or(|w| w.composition.is_none())
    }

    /// The edits of words asked for and not settled, oldest first: what the canvas draws over
    /// the slide's drawing until they settle.
    pub fn unsettled(&self) -> impl Iterator<Item = &Unsettled> {
        self.unsettled.queue.iter()
    }

    /// Ends a composition the owner ends from outside the input method (an undo, a redo, an
    /// agent's edit) the way `trigger` ends it ([`Words::end`]), and hands back the edit to make
    /// before its own, when one can be handed out now.
    pub fn interrupt(&mut self, trigger: Trigger) -> Option<Intent> {
        let ended = self.editing.as_mut().and_then(|w| w.end(trigger));
        self.queued(ended.into_iter().collect()).into_iter().next()
    }

    /// `intents` with each [`Intent::Replace`] taken into the edits waiting to settle, and
    /// handed back in its place only when it is the next to hand out.
    pub(crate) fn queued(&mut self, intents: Vec<Intent>) -> Vec<Intent> {
        let mut out = Vec::with_capacity(intents.len());
        for intent in intents {
            match intent {
                Intent::Replace {
                    key,
                    cell,
                    range,
                    text,
                    steps,
                } => {
                    if self.unsettled.queue.len() >= UNSETTLED_LIMIT {
                        self.dropped(&key, cell, range, &text);
                        continue;
                    }
                    self.unsettled.queue.push_back(Unsettled {
                        key,
                        cell,
                        range,
                        text,
                        steps,
                    });
                    out.extend(self.next_edit());
                }
                other => out.push(other),
            }
        }
        out
    }

    /// An edit past [`UNSETTLED_LIMIT`] that is not taken: the caret the words put after its
    /// text goes back to where it stands without it.
    fn dropped(
        &mut self,
        key: &NodeKey,
        cell: Option<(usize, usize)>,
        range: TextSpan,
        text: &str,
    ) {
        if let Some(words) = self
            .editing
            .as_mut()
            .filter(|w| &w.key == key && w.cell == cell)
        {
            words.undo_edit(range, text);
        }
    }

    /// What the canvas holds of the edits after `done`, a refused edit, put back to where they
    /// stand without it: the waiting edits of the same words, and the caret and selection.
    fn refused(&mut self, done: &Unsettled) {
        let same =
            |key: &NodeKey, cell: Option<(usize, usize)>| key == &done.key && cell == done.cell;
        for edit in self
            .unsettled
            .queue
            .iter_mut()
            .filter(|e| same(&e.key, e.cell))
        {
            edit.range = TextSpan::between(
                uncarried(edit.range.start, done.range, &done.text),
                uncarried(edit.range.end, done.range, &done.text),
            );
        }
        if let Some(words) = self.editing.as_mut().filter(|w| same(&w.key, w.cell)) {
            words.undo_edit(done.range, &done.text);
        }
    }

    /// A press at the slide point `at`, with `modifiers` held. `target` is the element the
    /// press landed on (`Answers::target`) and `handle` the handle of the one element selected
    /// under the point.
    ///
    /// A press inside the words being edited places the caret there (⇧ extends the selection)
    /// and starts selecting; any other press leaves them first. A press on a handle starts
    /// dragging it. A ⇧ or ⌘ press on an element adds it to the selection or takes it out; on
    /// nothing it starts a rectangle that adds to the selection. A plain press on one of an
    /// element's drawn characters selects it and enters its words with the caret there; on a
    /// selected element it starts moving every selected element; on another element it
    /// selects that one alone and starts moving it; on nothing it clears the selection and
    /// starts a rectangle. The element a press takes is the group a member is drawn in, until
    /// that group or one of its members is selected.
    pub fn press(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
        handle: Option<Handle>,
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let out = self.pressed(slide, target, at, handle, modifiers);
        self.queued(out)
    }

    /// [`EditState::press`], every intent handed back as it is asked for.
    fn pressed(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
        handle: Option<Handle>,
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        // A press on a drawing guide, where no element and no handle is, drags the guide.
        if target.is_none()
            && handle.is_none()
            && !self.armed
            && let Some(index) = self.guide_at(at)
        {
            self.drag = Some(Drag::Guide { index, from: at });
            return out;
        }
        // A draw armed takes the press wherever it lands: the words being edited are left and
        // the selection kept until the drawn element replaces it.
        if self.armed {
            if let Some(mut words) = self.editing.take() {
                out.extend(words.end(Trigger::LeaveWords));
                out.push(Intent::Text(None));
            }
            self.drag = Some(Drag::Draw { from: at });
            return out;
        }
        if let Some(words) = &mut self.editing {
            if inside_element(slide, &words.key, at) {
                // Another cell of the table being edited takes the caret.
                let cell = match &target {
                    Some(t) if t.key == words.key && t.cell.is_some() => t.cell,
                    _ => words.cell,
                };
                if let Some(body) = slide.body(&words.key, cell) {
                    // The words are drawn with their composition, so the place hit is a place
                    // of the words once it is committed.
                    let pos = body.hit(point(at));
                    out.extend(words.end(Trigger::Click));
                    if cell == words.cell {
                        // A click inside linked text puts the caret at its nearer edge.
                        let spans = linked::spans_of(&self.linked, &words.key, cell);
                        words.place(linked::out_of(&spans, pos, None), modifiers.shift);
                    } else {
                        *words = Words::at(words.key.clone(), cell, pos);
                        out.push(Intent::Text(Some(words.editing())));
                    }
                    self.drag = Some(Drag::Words);
                }
                return out;
            }
            out.extend(words.end(Trigger::LeaveWords));
            self.editing = None;
            out.push(Intent::Text(None));
        }
        if let ([key], Some(handle)) = (self.selected.as_slice(), handle) {
            let key = key.clone();
            self.drag = Some(match handle {
                Handle::Resize(side) => Drag::Resize {
                    key,
                    side,
                    from: at,
                },
                Handle::Rotate => Drag::Rotate { key, from: at },
                Handle::Adjust(index) => Drag::Adjust {
                    key,
                    index,
                    from: at,
                },
                Handle::End(end) => Drag::End { key, end, from: at },
            });
            return out;
        }
        let toggle = modifiers.shift || modifiers.command;
        let before = self.selected.clone();
        let hit = target.map(|t| self.level(slide.boxes(), t));
        match (hit, toggle) {
            // ⌘ or ⇧ on an element already selected: a drag moves the whole selection with it,
            // and only a release without a move takes it out of the selection (PowerPoint
            // 16.114, A and B selected: a ⌘ or ⇧ drag of A moved both and kept both selected; a
            // ⌘ or ⇧ click on A left B alone selected).
            (Some((key, ..)), true) => match self.selected.contains(&key) {
                true => {
                    self.drag = Some(Drag::Move {
                        keys: movable(slide, &self.selected),
                        from: at,
                        toggled: Some(key),
                    });
                }
                false => {
                    self.selected.push(key);
                    self.drag = Some(Drag::Move {
                        keys: movable(slide, &self.selected),
                        from: at,
                        toggled: None,
                    });
                }
            },
            (None, true) => {
                self.drag = Some(Drag::Marquee {
                    from: at,
                    kept: self.selected.clone(),
                });
            }
            (Some((key, glyph, cell)), false) => {
                // A cell of a table already selected is entered by a press anywhere in it.
                let enters = glyph || (cell.is_some() && self.selected == [key.clone()]);
                match slide
                    .body(&key, cell)
                    .filter(|_| enters && writable(slide, &key))
                {
                    Some(body) => {
                        self.selected = vec![key.clone()];
                        self.editing = Some(Words::at(key, cell, body.hit(point(at))));
                        self.drag = Some(Drag::Words);
                    }
                    None => {
                        if !self.selected.contains(&key) {
                            self.selected = vec![key];
                        }
                        self.drag = Some(Drag::Move {
                            keys: movable(slide, &self.selected),
                            from: at,
                            toggled: None,
                        });
                    }
                }
            }
            (None, false) => {
                self.selected.clear();
                self.drag = Some(Drag::Marquee {
                    from: at,
                    kept: Vec::new(),
                });
            }
        }
        if self.selected != before {
            out.push(Intent::Select(self.selected.clone()));
        }
        if let Some(words) = &self.editing {
            out.push(Intent::Text(Some(words.editing())));
        }
        out
    }

    /// The flip of the selected elements, as the command that mirrors them asks it; `None`
    /// when none may be flipped. PowerPoint 16.114 offers neither flip while every selected
    /// shape is locked against rotation (`noRot`, the one lock that takes flipping away), and
    /// flips them all, the locked ones included, once one selected shape is not. Elements
    /// holding content kept as written are only moved and resized, so they are left out.
    #[must_use]
    pub fn flip(&self, slide: &dyn Answers, flip: Flip) -> Option<Intent> {
        let keys: Vec<NodeKey> = self
            .selected
            .iter()
            .filter(|k| slide.element(k).is_none_or(|e| !e.preserved))
            .cloned()
            .collect();
        let free = keys.iter().any(|k| !locks(slide, k).no_rot);
        free.then_some(Intent::Flip { keys, flip })
    }

    /// Starts dragging in something the caller inserts, such as a shape or a component from a
    /// gallery: until it is released over the slide ([`EditState::release`], handing back
    /// [`Intent::Insert`]) or Escape is pressed, the canvas shows where it would go.
    pub fn start_insert(&mut self) {
        self.drag = Some(Drag::Insert);
    }

    /// Arms a draw of something the caller inserts, such as a shape of the gallery or a text
    /// box: the next press on the slide starts it, a drag sizes it and its release hands back
    /// [`Intent::Draw`]. Escape, or [`EditState::stop_draw`], disarms it.
    pub fn start_draw(&mut self) {
        self.armed = true;
    }

    /// Disarms a draw armed and drops one in progress.
    pub fn stop_draw(&mut self) {
        self.armed = false;
        if matches!(self.drag, Some(Drag::Draw { .. })) {
            self.drag = None;
        }
    }

    /// The element a press on `t` takes, whether the press is on its drawn characters and the
    /// table cell it is in: the outermost group a member is drawn in, unless that group or one
    /// of its members is selected.
    fn level(&self, boxes: &[ElementBox], t: Target) -> (NodeKey, bool, Option<(usize, usize)>) {
        if t.key == t.top {
            return (t.key, t.glyph, t.cell);
        }
        let inside = self
            .selected
            .iter()
            .any(|k| k == &t.top || top_of(boxes, k) == Some(&t.top));
        match inside {
            true => (t.key, t.glyph, t.cell),
            false => (t.top, false, None),
        }
    }

    /// One event while the canvas has the keyboard. `holds_text` answers whether an element
    /// draws words.
    ///
    /// Inside words, Escape leaves them and keeps the element selected; every other event is
    /// the words' ([`Words`]). Outside words: an arrow key nudges the selected elements by one
    /// screen point at the scale the slide is drawn at, further while it is held ([`Nudge`]),
    /// and with the grid on on to the next line from there ([`Grid`]; a
    /// layout item selected alone trades places with its neighbour along the flow instead,
    /// [`crate::SlideLayout::step`]), ⇧ and an arrow key size the selected elements a step about
    /// their centres ([`SCALE_STEP`]), ⌥← and ⌥→ turn them 15 degrees each about its own centre,
    /// Tab and ⇧Tab select the next and the previous element drawn on the slide (wrapping), ⌘A selects every element drawn on the slide, Enter enters the words of the
    /// one element selected with the caret at their end, text typed or composed is written at
    /// that end ([`EditState::entered`]), and Escape clears the selection.
    pub fn event(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Vec<Intent> {
        let out = self.took(event, slide, holds_text);
        self.queued(out)
    }

    /// The words Enter enters, and text typed outside words is written into: those of the one
    /// element selected when it draws words, or is a shape that states none, and they may be
    /// edited, with the caret at their end. A table's words are its cells': its first cell's.
    pub fn entered(
        &self,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Option<Words> {
        let [key] = self.selected.as_slice() else {
            return None;
        };
        // A shape of the slide that records no words states none: its words are the empty
        // body its first letter starts.
        let bare = !holds_text(key)
            && slide
                .element(key)
                .is_some_and(|e| e.kind == ElementKind::Shape && e.own_part);
        if !(holds_text(key) || bare) || !writable(slide, key) {
            return None;
        }
        let cell = slide
            .element(key)
            .and_then(|e| e.cells.first())
            .map(|c| (c.row, c.column));
        let end = slide
            .body(key, cell)
            .map(|b| b.body().end())
            .unwrap_or_default();
        let mut words = Words::at(key.clone(), cell, end);
        words.bare = bare;
        Some(words)
    }

    /// The words text typed or composed outside words is written into: those [`EditState::entered`]
    /// answers, unless the element stands locked ([`EditState::locked`]).
    pub fn typed_into(
        &self,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Option<Words> {
        self.entered(slide, holds_text)
            .filter(|w| !self.locked.contains(&w.key))
    }

    /// [`EditState::event`], every intent handed back as it is asked for.
    fn took(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Vec<Intent> {
        // Text typed, or composed, with one element selected and no words entered goes after
        // that element's words, as PowerPoint 16.114 writes a letter typed over a selected
        // shape, with or without words, a group's member or a placeholder after its last
        // character, and over a table after its first cell's (measured; over a group, a
        // picture, a connector, several elements or a locked shape it writes nothing). The
        // words are entered by the edit itself: the owner is handed the one replace, and a
        // composition asks for nothing until it is committed.
        if self.editing.is_none()
            && starts_words(event)
            && let Some(words) = self.typed_into(slide, &holds_text)
        {
            self.editing = Some(words);
        }
        if let Some(words) = &mut self.editing {
            if let Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } = event
            {
                let mut out: Vec<Intent> = words.end(Trigger::Escape).into_iter().collect();
                self.editing = None;
                out.push(Intent::Text(None));
                return out;
            }
            let body = slide.body(&words.key, words.cell);
            if body.is_none() && !words.bare {
                return Vec::new();
            }
            let spans = linked::spans_of(&self.linked, &words.key, words.cell);
            return words.event(event, body.as_ref(), &spans);
        }
        self.event_outside(event, slide, holds_text)
            .into_iter()
            .collect()
    }

    fn event_outside(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Option<Intent> {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return None;
        };
        let boxes = slide.boxes();
        match key {
            Key::Escape => {
                self.drag = None;
                // Escape disarms a draw before it clears the selection.
                if self.armed {
                    self.armed = false;
                    return None;
                }
                if self.selected.is_empty() {
                    return None;
                }
                self.selected.clear();
                Some(Intent::Select(Vec::new()))
            }
            Key::Tab => {
                let order: Vec<&NodeKey> = top_level(boxes)
                    .filter(|b| b.rect.is_some() && !locks(slide, &b.key).no_select)
                    .map(|b| &b.key)
                    .collect();
                let n = order.len();
                if n == 0 {
                    return None;
                }
                let current = self.selected.last().and_then(|key| {
                    let top = top_of(boxes, key);
                    order.iter().position(|k| Some(*k) == top)
                });
                let next = match (current, modifiers.shift) {
                    (None, false) => 0,
                    (None, true) => n - 1,
                    (Some(i), false) => (i + 1) % n,
                    (Some(i), true) => (i + n - 1) % n,
                };
                self.select(vec![order[next].clone()])
            }
            Key::A if modifiers.command => self.select(
                top_level(boxes)
                    .filter(|b| b.rect.is_some() && !locks(slide, &b.key).no_select)
                    .map(|b| b.key.clone())
                    .collect(),
            ),
            Key::Enter => {
                let words = self.entered(slide, &holds_text)?;
                let editing = words.editing();
                self.editing = Some(words);
                Some(Intent::Text(Some(editing)))
            }
            // ⌥← and ⌥→ turn the selected elements a step, each about its own centre (15 degrees:
            // PowerPoint 16.114 turned two shapes 15 degrees clockwise on ⌥→ and back on ⌥←, and left one locked against rotation
            // where it was).
            Key::ArrowLeft | Key::ArrowRight if modifiers.alt => {
                let keys = turnable(slide, &self.selected);
                if keys.is_empty() {
                    return None;
                }
                let by = if *key == Key::ArrowRight {
                    TURN_STEP
                } else {
                    -TURN_STEP
                };
                Some(Intent::Turn { keys, by })
            }
            // ⇧ and an arrow key size the selected elements a step about their centres; with ⌘,
            // ⌥ or ⌃ held as well the chord is another command's.
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
                if modifiers.shift && !modifiers.command && !modifiers.alt && !modifiers.ctrl =>
            {
                let keys = resizable(slide, &self.selected);
                if keys.is_empty() {
                    return None;
                }
                let (x, y) = match key {
                    Key::ArrowRight => (SCALE_STEP, 1.0),
                    Key::ArrowLeft => (1.0 / SCALE_STEP, 1.0),
                    Key::ArrowUp => (1.0, SCALE_STEP),
                    _ => (1.0, 1.0 / SCALE_STEP),
                };
                Some(Intent::Scale { keys, x, y })
            }
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                let keys = movable(slide, &self.selected);
                if keys.is_empty() {
                    return None;
                }
                let (sx, sy) = match key {
                    Key::ArrowLeft => (-1.0, 0.0),
                    Key::ArrowRight => (1.0, 0.0),
                    Key::ArrowUp => (0.0, -1.0),
                    _ => (0.0, 1.0),
                };
                // A layout item trades places with the sibling before or after it along its
                // container's flow, rather than moving.
                if let ([key], Some(layout)) = (self.selected.as_slice(), slide.layout())
                    && layout.container_of(key).is_some()
                {
                    let axis = if sx != 0.0 { Axis::Row } else { Axis::Column };
                    let to = layout.step(key, axis, sx + sy > 0.0)?;
                    return Some(Intent::Place {
                        keys: vec![key.clone()],
                        to,
                    });
                }
                // Off the grid a press moves one screen point and further while held; on it,
                // the leading edge goes that far and on to the next line.
                let step = self.nudge.step();
                let (dx, dy) = match (self.grid, grid::bounds_of(slide, &keys)) {
                    (Some(g), Some(bounds)) => g.nudged(bounds, sx, sy, step),
                    _ => (sx * step, sy * step),
                };
                Some(Intent::Move { keys, dx, dy })
            }
            _ => None,
        }
    }

    /// The guide within [`GUIDE_REACH`] screen points of the slide point `at`, the nearest.
    fn guide_at(&self, at: (f64, f64)) -> Option<usize> {
        let reach = GUIDE_REACH / self.scale.max(f64::EPSILON);
        self.guides
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let d = match g.horizontal {
                    true => (at.1 - g.at).abs(),
                    false => (at.0 - g.at).abs(),
                };
                (i, d)
            })
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Selects `keys`, handing back the intent when that changes the selection.
    fn select(&mut self, keys: Vec<NodeKey>) -> Option<Intent> {
        if keys == self.selected {
            return None;
        }
        self.selected = keys;
        Some(Intent::Select(self.selected.clone()))
    }
}

/// Whether the slide point `at` lies in the element `key`: inside its box as it is turned on
/// the slide, or inside the box it is drawn in where it has no edit geometry.
fn inside_element(slide: &dyn Answers, key: &NodeKey, at: (f64, f64)) -> bool {
    match slide.element(key) {
        Some(e) => e.to_box(point(at)).is_some_and(|p| {
            p.x >= 0.0 && p.x <= e.frame.width && p.y >= 0.0 && p.y <= e.frame.height
        }),
        None => box_of(slide.boxes(), key).is_some_and(|r| holds(r, at)),
    }
}

/// The locks of the element `key`; none for an element without edit geometry.
pub(crate) fn locks(slide: &dyn Answers, key: &NodeKey) -> Locks {
    slide.element(key).map(|e| e.locks).unwrap_or_default()
}

/// The elements of `keys` a drag or a nudge moves: those not locked against moving.
fn movable(slide: &dyn Answers, keys: &[NodeKey]) -> Vec<NodeKey> {
    keys.iter()
        .filter(|k| !locks(slide, k).no_move)
        .cloned()
        .collect()
}

/// The elements of `keys` a turn takes: those with edit geometry that are not locked against
/// rotation, hold no content kept as written and are no graphic frame (a table, a chart, a
/// SmartArt diagram), which PowerPoint never turns. A connector turns by its own lock.
fn turnable(slide: &dyn Answers, keys: &[NodeKey]) -> Vec<NodeKey> {
    keys.iter()
        .filter(|k| {
            slide
                .element(k)
                .is_some_and(|e| !e.locks.no_rot && !e.preserved && e.kind != ElementKind::Frame)
        })
        .cloned()
        .collect()
}

/// The elements of `keys` a step of size takes: those with edit geometry not locked against
/// resizing.
fn resizable(slide: &dyn Answers, keys: &[NodeKey]) -> Vec<NodeKey> {
    keys.iter()
        .filter(|k| slide.element(k).is_some_and(|e| !e.locks.no_resize))
        .cloned()
        .collect()
}

/// Whether the words of the element `key` may be edited: it is not locked against text
/// editing and holds no content kept as written.
fn writable(slide: &dyn Answers, key: &NodeKey) -> bool {
    slide
        .element(key)
        .is_none_or(|e| !e.locks.no_text_edit && !e.preserved)
}

/// Whether `event` writes into the words of the element selected when none are entered: text
/// typed, or an input method's composition or commit that is not empty.
fn starts_words(event: &Event) -> bool {
    match event {
        Event::Text(text) => !text.is_empty(),
        Event::Ime(ImeEvent::Preedit { text, .. } | ImeEvent::Commit(text)) => !text.is_empty(),
        _ => false,
    }
}

pub(crate) fn point(at: (f64, f64)) -> Point {
    Point::new(at.0, at.1)
}

/// The box of the element `key`.
pub(crate) fn box_of(boxes: &[ElementBox], key: &NodeKey) -> Option<Rect> {
    boxes.iter().find(|b| &b.key == key).and_then(|b| b.rect)
}

/// The outermost group the element `key` is drawn in, its own key on the slide's own tree.
fn top_of<'b>(boxes: &'b [ElementBox], key: &NodeKey) -> Option<&'b NodeKey> {
    boxes.iter().find(|b| &b.key == key).map(|b| &b.top)
}

/// The elements drawn on the slide itself, in drawing order.
pub(crate) fn top_level(boxes: &[ElementBox]) -> impl Iterator<Item = &ElementBox> {
    boxes.iter().filter(|b| b.key == b.top)
}

/// The rectangle with corners `a` and `b`.
pub(crate) fn spanned(a: (f64, f64), b: (f64, f64)) -> Rect {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}

/// Whether `r` lies wholly inside `area`.
pub(crate) fn inside(r: Rect, area: Rect) -> bool {
    r.x >= area.x && r.y >= area.y && r.right() <= area.right() && r.bottom() <= area.bottom()
}

/// Whether `r` holds the point `at`, edges included.
fn holds(r: Rect, at: (f64, f64)) -> bool {
    at.0 >= r.x && at.0 <= r.right() && at.1 >= r.y && at.1 <= r.bottom()
}

#[cfg(test)]
mod tests;
