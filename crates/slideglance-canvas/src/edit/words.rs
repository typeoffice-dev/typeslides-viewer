//! The words of the element being edited: where the caret is, what is selected and what an
//! input method is composing, and the edits a key, typed text or a composition asks for.
//!
//! Every place, move and range is answered by the body `slideglance-text` laid out
//! (`slideglance_text::editing::Placed`, read through `SlideText::body`): a press picks a place
//! with `hit`, an arrow key moves by the unit and the heading the body's writing gives it
//! (`Writing::arrow`), Backspace and Delete take the grapheme `move_caret` steps over. Edit
//! mode counts places only to put the caret after the text it asked to write, so the caret
//! stands there when the slide comes back built.

use std::ops::Range;

use egui::{Event, ImeEvent, Key, Modifiers};
use slideglance_draw::NodeKey;
use slideglance_text::editing::{
    Arrow, ArrowModifier, Cursor, Heading, Placed, TextPos, TextSpan, Unit,
};

use super::{Editing, Intent};

/// What an input method is composing: the text it asks to show in place of the selection, and
/// the clause being converted (character offsets into `text`). The words themselves are not
/// changed: the composition is an overlay until it is committed.
#[derive(Clone, Debug, PartialEq)]
pub struct Composition {
    pub text: String,
    pub active: Option<Range<usize>>,
}

/// Whether a composition that something other than the input method ends is kept or dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The composing text is written as one replace.
    Commit,
    /// The composing text is dropped; nothing is written.
    Cancel,
}

/// What ends a composition without the input method's own `Commit` or empty `Preedit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Undo,
    Redo,
    AgentEdit,
    OutsideEdit,
    Click,
    SelectionChange,
    LeaveWords,
    Caret,
    Enter,
    Escape,
    FocusLost,
    InputSource,
}

impl Trigger {
    /// Every trigger, so a test can walk the table.
    pub const ALL: [Trigger; 12] = [
        Trigger::Undo,
        Trigger::Redo,
        Trigger::AgentEdit,
        Trigger::OutsideEdit,
        Trigger::Click,
        Trigger::SelectionChange,
        Trigger::LeaveWords,
        Trigger::Caret,
        Trigger::Enter,
        Trigger::Escape,
        Trigger::FocusLost,
        Trigger::InputSource,
    ];

    /// What the trigger does to the composing text. This is the one place that decides it:
    /// composing letters are never lost unless PowerPoint's measured behaviour for the trigger
    /// is to drop them.
    #[must_use]
    pub const fn ending(self) -> Ending {
        match self {
            Trigger::Undo
            | Trigger::Redo
            | Trigger::AgentEdit
            | Trigger::OutsideEdit
            | Trigger::Click
            | Trigger::SelectionChange
            | Trigger::LeaveWords
            | Trigger::Caret
            | Trigger::Enter
            | Trigger::Escape
            | Trigger::FocusLost
            | Trigger::InputSource => Ending::Commit,
        }
    }
}

/// The words being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    /// The element whose words they are.
    pub key: NodeKey,
    /// The table cell (row, grid column) whose words they are; `None` for a shape's body.
    pub cell: Option<(usize, usize)>,
    /// The caret, with the place along the line it keeps while moving between lines.
    pub cursor: Cursor,
    /// The other end of the selection; the caret's place for none.
    pub anchor: TextPos,
    pub composition: Option<Composition>,
    /// The text the canvas itself committed when it ended the last composition: the input
    /// method's own `Commit` of the same text that follows is dropped, once.
    committed: Option<String>,
    /// The input method's composition has to be interrupted in the next frame's output.
    interrupt: bool,
}

impl Words {
    /// The words of `key`, or of its table cell `cell`, with the caret at `pos` and nothing
    /// selected.
    #[must_use]
    pub fn at(key: NodeKey, cell: Option<(usize, usize)>, pos: TextPos) -> Self {
        Words {
            key,
            cell,
            cursor: Cursor::from(pos),
            anchor: pos,
            composition: None,
            committed: None,
            interrupt: false,
        }
    }

    /// Which words these are, as `Intent::Text` reports them.
    #[must_use]
    pub fn editing(&self) -> Editing {
        Editing {
            key: self.key.clone(),
            cell: self.cell,
        }
    }

    /// What is selected; empty for none.
    #[must_use]
    pub fn selection(&self) -> TextSpan {
        TextSpan::between(self.anchor, self.cursor.pos)
    }

    /// Puts the caret at `pos`, keeping the selection's other end when `extend`.
    pub(crate) fn place(&mut self, pos: TextPos, extend: bool) {
        self.cursor = Cursor::from(pos);
        if !extend {
            self.anchor = pos;
        }
    }

    /// Selects the whole body.
    fn select_all(&mut self, body: &Placed<'_>) {
        self.anchor = body.body().start();
        self.cursor = Cursor::from(body.body().end());
    }

    /// One event while the words have the keyboard: the edits it asks for, in order. Arrow
    /// keys, Home and End move the caret (⇧ extends the selection, ⌥ moves by words, ⌘ to an
    /// edge); ⌘A selects every word; typed or pasted text, Enter (a new paragraph), ⇧Enter (a
    /// line break), Tab, Backspace and Delete replace what is selected. An input method's
    /// composition is an overlay: it asks for no edit until it is committed, and a key that
    /// reaches the words while it stands ends it first ([`Trigger::ending`]).
    pub(crate) fn event(&mut self, event: &Event, body: &Placed<'_>) -> Vec<Intent> {
        let mut out = Vec::new();
        if self.composition.is_some()
            && let Some(trigger) = trigger_of(event)
        {
            out.extend(self.end(trigger));
        }
        out.extend(match event {
            Event::Text(text) | Event::Paste(text) if !text.is_empty() => {
                Some(self.replace(self.selection(), text))
            }
            Event::Ime(ime) => self.compose(ime, body),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => self.key(*key, *modifiers, body),
            _ => None,
        });
        out
    }

    /// Ends the composition the way `trigger` ends it: the composing text is written as one
    /// replace of the selection (the intent returned) or dropped, and the input method's own
    /// composition is interrupted in the next frame's output either way. Nothing without a
    /// composition.
    pub fn end(&mut self, trigger: Trigger) -> Option<Intent> {
        let composition = self.composition.take()?;
        self.interrupt = true;
        match trigger.ending() {
            Ending::Cancel => None,
            Ending::Commit => {
                self.committed = Some(composition.text.clone());
                Some(self.replace(self.selection(), &composition.text))
            }
        }
    }

    /// [`Words::end`] for a press or a drag that puts the caret at `pos`, a place of the words
    /// as they stand: returns the edit and where `pos` stands once it is made.
    pub(crate) fn end_before(
        &mut self,
        trigger: Trigger,
        pos: TextPos,
    ) -> (Option<Intent>, TextPos) {
        let intent = self.end(trigger);
        let pos = match &intent {
            Some(Intent::Replace { range, text, .. }) => carried(pos, *range, text),
            _ => pos,
        };
        (intent, pos)
    }

    /// Ends a composition the host or the canvas ends from outside the input method (an
    /// undo, a redo, an agent's edit): [`Words::end`].
    pub fn interrupt(&mut self, trigger: Trigger) -> Option<Intent> {
        self.end(trigger)
    }

    /// Whether the input method's composition has to be interrupted, once.
    pub(crate) fn take_interrupt(&mut self) -> bool {
        std::mem::take(&mut self.interrupt)
    }

    fn key(&mut self, key: Key, modifiers: Modifiers, body: &Placed<'_>) -> Option<Intent> {
        let arrow = match key {
            Key::ArrowLeft => Some(Arrow::Left),
            Key::ArrowRight => Some(Arrow::Right),
            Key::ArrowUp => Some(Arrow::Up),
            Key::ArrowDown => Some(Arrow::Down),
            _ => None,
        };
        if let Some(arrow) = arrow {
            let modifier = if modifiers.command {
                ArrowModifier::Edge
            } else if modifiers.alt {
                ArrowModifier::Word
            } else {
                ArrowModifier::None
            };
            let (unit, heading) = body.writing().arrow(arrow, modifier);
            self.step(unit, heading, modifiers.shift, body);
            return None;
        }
        match key {
            Key::Home => self.step(Unit::LineStart, Heading::Backward, modifiers.shift, body),
            Key::End => self.step(Unit::LineEnd, Heading::Forward, modifiers.shift, body),
            Key::A if modifiers.command => self.select_all(body),
            Key::Enter if modifiers.shift => return Some(self.replace(self.selection(), "\u{b}")),
            Key::Enter => return Some(self.replace(self.selection(), "\n")),
            Key::Tab => return Some(self.replace(self.selection(), "\t")),
            Key::Backspace | Key::Delete => {
                let mut range = self.selection();
                if range.is_empty() {
                    let heading = match key {
                        Key::Backspace => Heading::Backward,
                        _ => Heading::Forward,
                    };
                    let next =
                        body.move_caret(Cursor::from(self.cursor.pos), Unit::Grapheme, heading);
                    range = TextSpan::between(self.cursor.pos, next.pos);
                }
                if range.is_empty() {
                    return None;
                }
                return Some(self.replace(range, ""));
            }
            _ => {}
        }
        None
    }

    /// Moves the caret by `unit` toward `heading`. Without ⇧, a selection collapses to its
    /// edge on the heading's side instead of moving by a grapheme.
    fn step(&mut self, unit: Unit, heading: Heading, extend: bool, body: &Placed<'_>) {
        let selected = self.selection();
        if !extend && !selected.is_empty() && unit == Unit::Grapheme {
            let edge = match heading {
                Heading::Backward | Heading::Left => selected.start,
                Heading::Forward | Heading::Right => selected.end,
            };
            self.place(edge, false);
            return;
        }
        self.cursor = body.move_caret(self.cursor, unit, heading);
        if !extend {
            self.anchor = self.cursor.pos;
        }
    }

    /// An input method's event. A `Preedit` changes what is composing and writes nothing; the
    /// empty one drops it (a composition committed arrives as the empty one followed by the
    /// `Commit`, and the commit replaces the selection, which composing never moved). A
    /// `Commit` is the one edit.
    fn compose(&mut self, ime: &ImeEvent, body: &Placed<'_>) -> Option<Intent> {
        match ime {
            ImeEvent::Preedit {
                text,
                active_range_chars,
            } => {
                self.committed = None;
                self.composition = (!text.is_empty()).then(|| Composition {
                    text: text.clone(),
                    active: active_range_chars.clone(),
                });
                None
            }
            ImeEvent::Commit(text) => {
                // An empty commit (a composition reset by the page) carries nothing and is not
                // the duplicate of a commit the canvas made.
                if text.is_empty() {
                    return None;
                }
                self.composition = None;
                if self.committed.take().as_deref() == Some(text.as_str()) {
                    return None;
                }
                Some(self.replace(self.selection(), text))
            }
            ImeEvent::DeleteSurrounding {
                before_chars,
                after_chars,
            } => {
                let range = body.surrounding(self.cursor.pos, *before_chars, *after_chars);
                (!range.is_empty()).then(|| self.replace(range, ""))
            }
            _ => None,
        }
    }

    /// The edit replacing `range` with `text`, the caret put after the text and nothing left
    /// selected.
    fn replace(&mut self, range: TextSpan, text: &str) -> Intent {
        let after = after(range.start, text);
        self.place(after, false);
        Intent::Replace {
            key: self.key.clone(),
            cell: self.cell,
            range,
            text: text.to_owned(),
        }
    }
}

/// The place after `text` written at `start`: each `\n` starts a paragraph.
fn after(start: TextPos, text: &str) -> TextPos {
    match text.rsplit_once('\n') {
        None => TextPos::new(start.paragraph, start.offset + text.chars().count()),
        Some((before, last)) => TextPos::new(
            start.paragraph + before.matches('\n').count() + 1,
            last.chars().count(),
        ),
    }
}

/// What a key or text event ends a standing composition as, when it reaches the words.
fn trigger_of(event: &Event) -> Option<Trigger> {
    match event {
        Event::Text(_) | Event::Paste(_) => Some(Trigger::Caret),
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => Some(match key {
            Key::Enter => Trigger::Enter,
            Key::A if modifiers.command => Trigger::SelectionChange,
            _ => Trigger::Caret,
        }),
        _ => None,
    }
}

/// Where the place `pos` of a body stands after `text` replaces `range`.
fn carried(pos: TextPos, range: TextSpan, text: &str) -> TextPos {
    if pos < range.end {
        return pos;
    }
    let end = after(range.start, text);
    if pos.paragraph == range.end.paragraph {
        TextPos::new(end.paragraph, end.offset + pos.offset - range.end.offset)
    } else {
        let added = end.paragraph - range.end.paragraph.min(end.paragraph);
        TextPos::new(
            pos.paragraph + added - (range.end.paragraph - range.start.paragraph),
            pos.offset,
        )
    }
}
